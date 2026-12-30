use std::{any::Any, collections::BTreeSet, time::Duration};

use geometry::{Rect, Size};
use gesture::FocusManager;
use graphics::TextSystem;
use input::{Keybind, Modifiers, NamedKey};
use layouting::LayoutEngine;
use motion::MotionPolicy;
use semantics::{ActionKind, SemanticDiff, SemanticId, SemanticTree, UiAction};
use windowing::{CursorIcon, Material, MaterialShape, SurfaceState, WindowEvent};

use crate::{
    Cx, NodeId, View,
    app_icon_events::AppIconEvent,
    color_scheme::ColorScheme,
    counters::UiCounters,
    dispatch::Dispatcher,
    drop_target::DropHover,
    handler::{Dispatchable, ListenerKind},
    layout::LayoutState,
    render_op::{NodeKey, RenderOp, UiFrame},
    semantics_build,
    style::BodyEdge,
    tasks::{TaskExecutor, TaskId},
    text_cache::TextCache,
};

const LAYOUT_PASSES: usize = 3;

/// Why an agent or test action could not be performed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    /// The id names no node in the current tree.
    #[error("CUI0103: no node with semantic id {0}")]
    UnknownNode(u64),
    /// The node does not support the action.
    #[error("CUI0104: {action} is not supported by {role} {path}")]
    Unsupported {
        /// Action name.
        action: &'static str,
        /// Node role.
        role: String,
        /// Component path.
        path: String,
    },
    /// The node holds a secret.
    #[error("CUI0105: {0} is secure; agents may not type into it")]
    Secure(String),
    /// The node is disabled.
    #[error("CUI0106: {0} is disabled")]
    Disabled(String),
}

/// The UI-thread half of a CrownUI app: builds the view, routes input, runs reactive updates,
/// lays out, and produces render ops and the semantic tree. Generic code (layout engines, text
/// systems) is passed in per call, so the UI itself stays non-generic.
pub struct Ui {
    pub(crate) cx: Cx,
    pub(crate) dispatcher: Dispatcher,
    pub(crate) momentum: crate::momentum::Momentum,
    pub(crate) drop_hover: DropHover,
    pub(crate) focus_manager: FocusManager<NodeId>,
    pub(crate) focused: Option<NodeId>,
    /// What to focus when the window regains focus, and whether it shows a focus ring.
    focus_on_return: Option<(NodeId, bool)>,
    /// The next layout scrolls the focused node into view.
    pub(crate) reveals_focus: bool,
    pub(crate) semantics_dirty: bool,
    /// The semantic tree has been built at least once, so moved nodes can patch it in place.
    semantics_built: bool,
    /// The focus manager's Tab order is stale.
    pub(crate) focusables_dirty: bool,
    pub(crate) layout_needed: bool,
    viewport: Size,
    /// The viewport changed since the last frame, so the frames it moves land without animating.
    viewport_resized: bool,
    semantics: SemanticTree,
    /// Semantic nodes that changed, appeared or went away since the diff was last taken.
    changed_semantics: BTreeSet<SemanticId>,
    removed_for_render: Vec<(NodeKey, Option<(crate::style::Visual, motion::Transaction)>)>,
    sent_cursor: Option<CursorIcon>,
    sent_material: Option<(Option<Material>, Vec<MaterialShape>)>,
    sent_input_region: Option<Vec<Rect>>,
    sent_keyboard: Option<windowing::KeyboardInteractivity>,
    /// The motion policy the last frame was made under.
    sent_motion: MotionPolicy,
    emulate_materials: bool,
    composited_materials: bool,
    material_edge: BodyEdge,
    rtl: bool,
    now: Duration,
    pub(crate) counters: UiCounters,
}

impl Ui {
    /// Builds `root` into a fresh tree.
    pub fn new(root: impl View) -> Self {
        let mut cx = Cx::new();
        let node = root.build(&mut cx);
        cx.tree.set_root(node);
        cx.fill_viewport(node);
        cx.apply_pending();
        cx.assign_semantic_ids();
        Self {
            cx,
            momentum: crate::momentum::Momentum::default(),
            dispatcher: Dispatcher::default(),
            drop_hover: DropHover::default(),
            focus_manager: FocusManager::default(),
            focused: None,
            focus_on_return: None,
            reveals_focus: false,
            semantics_dirty: true,
            semantics_built: false,
            focusables_dirty: true,
            layout_needed: true,
            viewport: Size::ZERO,
            viewport_resized: false,
            semantics: SemanticTree::new(),
            changed_semantics: BTreeSet::new(),
            removed_for_render: Vec::new(),
            sent_cursor: None,
            sent_material: None,
            sent_input_region: None,
            sent_keyboard: None,
            sent_motion: MotionPolicy::default(),
            emulate_materials: false,
            composited_materials: false,
            material_edge: BodyEdge::Antialiased,
            rtl: false,
            now: Duration::ZERO,
            counters: UiCounters::default(),
        }
    }

    /// The context, e.g. to change signals from outside the tree.
    pub fn cx(&mut self) -> &mut Cx {
        &mut self.cx
    }

    /// How much work happened since the last call (see [`UiCounters`]).
    pub fn take_counters(&mut self) -> UiCounters {
        self.counters.layout_visits += std::mem::take(&mut self.cx.tree.scroll_visits);
        std::mem::take(&mut self.counters)
    }

    /// Installs the executor that runs `cx.spawn` futures.
    pub fn set_task_executor(&mut self, executor: Box<dyn TaskExecutor>) {
        self.cx.tasks.set_executor(executor);
    }

    /// Delivers a finished task's output.
    pub fn complete_task(&mut self, id: TaskId, output: Box<dyn Any + Send>) {
        self.cx.complete_task(id, output);
        self.cx.apply_pending();
    }

    /// Forgets a task whose future panicked: its `on_done` is dropped, not called.
    pub fn discard_task(&mut self, id: TaskId) {
        self.cx.tasks.discard(id);
    }

    /// Every visible `.material(..)` node and its material, for inspection and captures.
    pub fn materials(&self) -> Vec<(crate::NodeKey, windowing::Material)> {
        self.cx.tree.node_materials()
    }

    /// Draws `.material(..)` nodes with in-app backdrop blur when the platform cannot.
    pub fn set_emulate_materials(&mut self, emulate: bool) {
        if self.emulate_materials != emulate {
            self.emulate_materials = emulate;
            self.mark_materials_dirty();
        }
    }

    /// Paints the body under a `.material(..)` hard-edged while the platform composites it
    /// with its glass and cuts both with the material's one edge
    /// (`Capabilities::composited_materials`), which it does for a window of one blurring shape.
    pub fn set_composited_materials(&mut self, composited: bool) {
        if self.composited_materials != composited {
            self.composited_materials = composited;
            self.mark_materials_dirty();
        }
    }

    fn mark_materials_dirty(&mut self) {
        for node in self.cx.tree.material_nodes.clone() {
            if let Some(element) = self.cx.tree.get_mut(node) {
                element.dirty.visual = true;
            }
            self.cx.tree.mark_render(node);
        }
    }

    /// How this frame paints bodies under a material: hard-edged only while the platform cuts
    /// them, which it does for the window's one shape, and only while it blurs.
    fn material_edge(&self, material: Option<&Material>, shapes: &[MaterialShape]) -> BodyEdge {
        let cut_by_platform = self.composited_materials
            && !self.emulate_materials
            && shapes.len() == 1
            && material.is_some_and(Material::blurs);
        if cut_by_platform {
            BodyEdge::Hard
        } else {
            BodyEdge::Antialiased
        }
    }

    /// Lays everything out right to left (mirrored rows, RTL text) when `rtl` is true.
    pub fn set_right_to_left(&mut self, rtl: bool) {
        if self.rtl == rtl {
            return;
        }
        self.rtl = rtl;
        let ids: Vec<NodeId> = self.cx.tree.iter().map(|(id, _)| id).collect();
        for id in ids {
            if let Some(element) = self.cx.tree.get_mut(id) {
                element.dirty.style = true;
                element.dirty.measure = true;
                element.dirty.frame = true;
            }
            self.cx.tree.mark_layout(id);
            self.cx.tree.mark_render(id);
        }
        self.layout_needed = true;
    }

    /// Switches light/dark appearance.
    pub fn set_color_scheme(&mut self, scheme: ColorScheme) {
        let signal = self.cx.color_scheme;
        signal.set(&mut self.cx, scheme);
        self.cx.apply_pending();
    }

    /// Changes how much motion the window plays (see [`Cx::motion_policy`]).
    pub fn set_motion_policy(&mut self, policy: MotionPolicy) {
        if self.motion_policy() != policy {
            let signal = self.cx.motion_policy;
            signal.set(&mut self.cx, policy);
            self.cx.apply_pending();
        }
    }

    fn motion_policy(&self) -> MotionPolicy {
        self.cx
            .motion_policy
            .with_untracked(&self.cx, |policy| *policy)
    }

    /// The window's content size in logical pixels.
    pub fn viewport(&self) -> Size {
        self.viewport
    }

    /// Sets the window's content size.
    pub fn set_viewport(&mut self, size: Size) {
        if size != self.viewport {
            self.viewport = size;
            self.viewport_resized = true;
            self.layout_needed = true;
            self.mark_semantics_dirty();
            let signal = self.cx.window_size;
            signal.set(&mut self.cx, size);
            self.cx.apply_pending();
        }
    }

    /// The semantic tree and the Tab order must be rebuilt before anyone reads them.
    pub(crate) fn mark_semantics_dirty(&mut self) {
        self.semantics_dirty = true;
        self.focusables_dirty = true;
    }

    /// Routes a window event into the tree.
    pub fn handle_event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::PointerDown(pointer) => self.pointer_down(pointer),
            WindowEvent::PointerUp(pointer) => self.pointer_up(pointer),
            WindowEvent::PointerMove(pointer) | WindowEvent::PointerEnter(pointer) => {
                self.pointer_move(pointer)
            }
            WindowEvent::RelativeMotion(motion) => self.relative_motion(motion),
            WindowEvent::PointerLeave(pointer) => self.pointer_leave(pointer),
            WindowEvent::PointerCancel(pointer) => self.pointer_cancel(pointer),
            WindowEvent::Wheel(wheel) => self.wheel(wheel, false),
            WindowEvent::KeyDown(key) => self.key_down(key, false),
            WindowEvent::KeyUp(key) => self.key_up(key, false),
            WindowEvent::TextInput(text) => self.text_input(text, false),
            // An empty commit would delete the selected text.
            WindowEvent::ClipboardText(pasted) if pasted.is_empty() => {}
            WindowEvent::ClipboardText(pasted) => {
                self.text_input(&input::TextInputEvent::Commit(pasted.clone()), false)
            }
            WindowEvent::ClipboardRead { request, data } => {
                self.cx.answer_clipboard_read(*request, data.clone());
            }
            WindowEvent::ModifiersChanged(modifiers) => self.dispatcher.modifiers = *modifiers,
            WindowEvent::TouchpadGesture(gesture) => self.touchpad(gesture),
            WindowEvent::DragEnter(offer) => self.drag_enter(offer),
            WindowEvent::DragOver(position) => self.drag_over(*position),
            WindowEvent::DragLeave => self.drag_leave(),
            WindowEvent::Drop(dropped) => self.drop_data(dropped),
            WindowEvent::DragEnded(outcome) => {
                if let Some(on_end) = self.cx.drag_end.take() {
                    on_end(&mut self.cx, *outcome);
                    self.cx.apply_pending();
                }
            }
            WindowEvent::LaunchApp(app_id) => {
                self.cx.notify_app_icons(AppIconEvent::Launch(app_id))
            }
            WindowEvent::AppWindows(windows) => {
                self.cx.notify_app_icons(AppIconEvent::Windows(windows))
            }
            WindowEvent::AppIconLifted { app_id, lifted } => self
                .cx
                .notify_app_icons(AppIconEvent::Lifted(app_id, *lifted)),
            WindowEvent::Focused(false) => self.window_focus_lost(),
            WindowEvent::Focused(true) => self.window_focus_gained(),
            WindowEvent::CloseRequested => self.cx.ask_to_close(),
            WindowEvent::Visibility { .. }
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged(_)
            | WindowEvent::RedrawRequested => {}
        }
    }

    fn window_focus_lost(&mut self) {
        let Some(node) = self.focused else {
            return;
        };
        let by_keyboard = self
            .cx
            .tree
            .get(node)
            .is_some_and(|element| element.interaction.focus_visible);
        self.focus_on_return = Some((node, by_keyboard));
        self.set_focus(None, false);
    }

    /// Focuses what had focus when the window lost it, as `document.activeElement` survives
    /// switching windows, unless something else took focus since.
    fn window_focus_gained(&mut self) {
        let Some((node, by_keyboard)) = self.focus_on_return.take() else {
            return;
        };
        let focusable = self
            .cx
            .tree
            .get(node)
            .is_some_and(crate::node::ElementNode::is_focusable);
        if self.focused.is_none() && focusable {
            self.set_focus(Some(node), by_keyboard);
        }
    }

    /// Advances time-based work (long presses, task cancellation) and applies pending updates.
    pub fn update(&mut self, now: Duration) {
        self.now = now;
        self.poll_recognizers(now);
        let mut tasks = std::mem::take(&mut self.cx.tasks);
        tasks.cancel_dead(|scope| self.cx.is_scope_alive(scope));
        self.cx.tasks = tasks;
        self.cx.apply_pending();
    }

    /// Tells components what the platform supports (see [`Cx::platform_capabilities`]).
    pub fn set_platform_capabilities(&mut self, capabilities: windowing::Capabilities) {
        let signal = self.cx.capabilities;
        if signal.with_untracked(&self.cx, |current| *current != capabilities) {
            signal.set(&mut self.cx, capabilities);
            self.cx.apply_pending();
        }
    }

    /// Sets the size of the window's output (see [`Cx::output_size`]).
    pub fn set_output_size(&mut self, size: Option<Size>) {
        let signal = self.cx.output_size;
        if signal.with_untracked(&self.cx, |current| *current != size) {
            signal.set(&mut self.cx, size);
            self.cx.apply_pending();
        }
    }

    /// Sets the window's scale factor (see [`Cx::scale_factor`]).
    pub fn set_scale_factor(&mut self, scale: f32) {
        let signal = self.cx.scale_factor;
        if signal.with_untracked(&self.cx, |current| *current != scale) {
            signal.set(&mut self.cx, scale);
            self.cx.apply_pending();
            for node in self.cx.tree.material_nodes.clone() {
                self.cx.tree.mark_layout(node);
            }
            self.layout_needed = true;
        }
    }

    /// The drag a handler started with [`Cx::start_drag`], for the platform to begin. Pointers
    /// held for it are cancelled: the platform owns the pointer until the drag ends.
    pub fn take_drag_request(&mut self) -> Option<windowing::DragSource> {
        let source = self.cx.drag_request.take()?;
        let held: Vec<input::PointerId> = self.dispatcher.pointers.keys().copied().collect();
        for pointer_id in held {
            let mut pointer = input::PointerEvent::mouse(self.dispatcher.last_pointer);
            pointer.pointer_id = pointer_id;
            self.pointer_cancel(&pointer);
        }
        Some(source)
    }

    /// Whether the window should close now: it was asked to and no `on_close_requested`
    /// listener prevented it, or the app called [`Cx::close_window`]. Reading it resets it.
    pub fn take_close_request(&mut self) -> bool {
        self.cx.take_close_approval()
    }

    /// Window operations handlers asked for since the last call (see
    /// [`Cx::begin_window_move`]), for the platform.
    pub fn take_window_requests(&mut self) -> Vec<crate::WindowRequest> {
        std::mem::take(&mut self.cx.window_requests)
    }

    /// App icon changes since the last call (see [`Cx::set_app_icon`]), for the platform.
    pub fn take_app_icon_requests(&mut self) -> Vec<crate::AppIconRequest> {
        self.cx.app_icons.take_requests()
    }

    /// Whether a component asked for the next animation frame (see
    /// [`Cx::request_animation_frame`]). Callbacks that wait for a delay do not count: see
    /// [`Self::next_delayed_frame`].
    pub fn wants_animation_frame(&self) -> bool {
        !self.cx.animation_frames.is_empty() || self.momentum.is_flinging()
    }

    /// Runs the queued animation-frame callbacks for the frame at `now`.
    pub fn run_animation_frames(&mut self, now: Duration) {
        self.cx.run_animation_frames(now);
        self.step_fling(now);
    }

    /// When to call [`Self::run_delayed_frames`] next: the end of the shortest delay a callback
    /// waits for (see [`Cx::request_animation_frame_after`]), or zero, at once, while one has not
    /// started. `None` when nothing waits.
    pub fn next_delayed_frame(&self) -> Option<Duration> {
        self.cx.next_delayed_frame()
    }

    /// Runs the callbacks whose delay is over at `now`, and starts the delays asked for since the
    /// last call.
    pub fn run_delayed_frames(&mut self, now: Duration) {
        self.cx.run_delayed_frames(now);
    }

    /// Whether the app asked to keep the system from idling (see [`Cx::set_idle_inhibited`]).
    pub fn idle_inhibit_request(&self) -> bool {
        self.cx.idle_inhibited
    }

    /// The layer-surface height the app last asked for (see [`Cx::set_layer_height`]).
    pub fn layer_height_request(&self) -> Option<windowing::LayerExtent> {
        self.cx.layer_height
    }

    /// The exclusive zone the app last asked for (see [`Cx::set_layer_exclusive_zone`]).
    pub fn layer_exclusive_zone_request(&self) -> Option<i32> {
        self.cx.layer_exclusive_zone
    }

    /// Restores live image data before sending any pending edits to a new renderer.
    pub fn restore_images(&mut self, images: impl Iterator<Item = crate::ImageUpload>) {
        self.cx.image_uploads.splice(..0, images);
    }

    /// Rebuilds the display list after the host replaces a window surface.
    /// Keeps the mounted tree, focus, selection and application signals.
    pub fn reset_presentation(&mut self) {
        self.sent_material = None;
        self.sent_cursor = None;
        self.sent_input_region = None;
        self.sent_keyboard = None;
        self.removed_for_render.clear();
        self.layout_needed = true;
        let nodes: Vec<_> = self.cx.tree.iter().map(|(id, _)| id).collect();
        for id in nodes {
            if let Some(node) = self.cx.tree.get_mut(id) {
                node.sent = Default::default();
                if let crate::NodeContent::Canvas(canvas) = &node.content {
                    let size = canvas.size;
                    // The previous frame took the draw list. Ask the painter to record it again.
                    size.update(&mut self.cx, |_| {});
                }
            }
            self.cx.tree.mark_render(id);
        }
        self.cx.apply_pending();
    }

    /// Whether anything waits to be laid out or rendered.
    pub fn needs_frame(&self) -> bool {
        self.layout_needed
            || self.cx.has_pending()
            || self.cx.focus_request.is_some()
            || self.reveals_focus
            || self.cx.keyboard_interactivity != self.sent_keyboard
            || self.motion_policy() != self.sent_motion
            || self.cx.tree.has_dirty()
    }

    /// Lays out the tree with `layout` and `text`. Content that reacts to its own laid-out size
    /// (a lazy list mounting the rows that fit) is laid out again within the same frame.
    pub fn layout<L: LayoutEngine, T: TextSystem>(
        &mut self,
        layout: &mut LayoutState<L>,
        text: &mut TextCache<T>,
    ) {
        let scrolled = std::mem::take(&mut self.cx.tree.observed_outside_layout);
        if !scrolled.is_empty() {
            self.update_observed_rects(&scrolled);
            self.cx.apply_pending();
        }
        for _ in 0..LAYOUT_PASSES {
            if !self.layout_needed && !self.cx.tree.has_layout_work() {
                break;
            }
            self.layout_pass(layout, text);
        }
        self.apply_focus_request();
        if std::mem::take(&mut self.reveals_focus) {
            self.reveal_focused();
        }
        let scrolled = std::mem::take(&mut self.cx.tree.moved_outside_layout);
        if !scrolled.is_empty() {
            self.focusables_dirty = true;
            self.patch_semantic_bounds(&scrolled);
        }
        self.refresh_hover();
    }

    fn layout_pass<L: LayoutEngine, T: TextSystem>(
        &mut self,
        layout: &mut LayoutState<L>,
        text: &mut TextCache<T>,
    ) {
        let removed = self.cx.tree.take_removed();
        let removed_ids: Vec<NodeId> = removed.iter().map(|gone| gone.id).collect();
        self.forget_nodes(&removed_ids);
        self.removed_for_render.extend(
            removed
                .iter()
                .filter(|gone| gone.rendered && !gone.inside_exit)
                .map(|gone| {
                    let exit = gone.exit.map(|(visual, curve)| {
                        (
                            visual,
                            motion::Transaction::new(
                                curve.unwrap_or(motion::Curve::Spring(motion::Spring::smooth())),
                            ),
                        )
                    });
                    (NodeKey::of(gone.id), exit)
                }),
        );
        let scale = self
            .cx
            .scale_factor
            .with_untracked(&self.cx, |scale| *scale);
        let outcome = self
            .cx
            .tree
            .layout(layout, text, self.viewport, &removed, self.rtl, scale);
        self.counters.layout_passes += 1;
        self.counters.layout_visits += outcome.visited;
        for (signal, size) in outcome.canvas_sizes {
            if signal.with_untracked(&self.cx, |current| *current != size) {
                signal.set(&mut self.cx, size);
            }
        }
        self.update_observed_rects(&outcome.moved);
        self.cx.apply_pending();
        self.apply_focus_request();
        if !removed.is_empty() {
            self.mark_semantics_dirty();
        }
        if outcome.frames_changed {
            self.focusables_dirty = true;
            self.patch_semantic_bounds(&outcome.moved);
        }
        self.layout_needed = self.cx.tree.has_layout_work();
    }

    fn update_observed_rects(&mut self, moved: &[NodeId]) {
        for &node in moved {
            let observed = self.cx.tree.get(node).and_then(|element| {
                element
                    .rect_signal
                    .map(|signal| (signal, element.geometry.window_rect))
            });
            if let Some((signal, rect)) = observed {
                signal.set(&mut self.cx, rect);
            }
        }
    }

    /// Moves the semantic nodes of `moved` elements without rebuilding the tree.
    fn patch_semantic_bounds(&mut self, moved: &[NodeId]) {
        if !self.semantics_built || self.semantics_dirty {
            return;
        }
        let viewport = Rect::new(geometry::Point::ZERO, self.viewport);
        for id in moved {
            let Some(element) = self.cx.tree.get(*id) else {
                continue;
            };
            let bounds = element.geometry.window_rect;
            let offscreen = viewport.intersection(bounds).is_none();
            if self
                .semantics
                .update_bounds(element.semantic_id, bounds, offscreen)
                .is_some()
            {
                self.changed_semantics.insert(element.semantic_id);
            }
        }
    }

    /// Where this window's [`crate::ImageStream`] frames arrive, for the thread that renders it.
    pub fn streamed_frames(&self) -> crossbeam_channel::Receiver<crate::StreamedFrame> {
        self.cx.streams.receiver()
    }

    /// Takes every render change since the last frame.
    pub fn take_frame(&mut self) -> UiFrame {
        let policy = self.motion_policy();
        let mut ops = Vec::new();
        let previous_policy = std::mem::replace(&mut self.sent_motion, policy);
        if previous_policy.allows_motion() && !policy.allows_motion() {
            ops.push(RenderOp::FinishAnimations);
        } else if policy.allows_motion() && !previous_policy.allows_motion() {
            self.cx.tree.restart_repeating();
        }
        ops.extend(self.removed_for_render.drain(..).map(|(key, exit)| {
            let exit =
                exit.and_then(|(visual, transaction)| Some((visual, transaction.under(policy)?)));
            RenderOp::Remove(key, exit)
        }));
        let explicit = self.cx.frame_transaction.take().or(self.cx.transaction);
        if std::mem::take(&mut self.cx.semantics_changed) {
            self.mark_semantics_dirty();
        }
        self.assign_new_semantic_ids();
        let (material, shapes) = self.cx.tree.material_shapes();
        let material_edge = self.material_edge(material.as_ref(), &shapes);
        if self.material_edge != material_edge {
            self.material_edge = material_edge;
            self.mark_materials_dirty();
        }
        self.counters.op_visits += self.cx.tree.collect_render_ops(
            explicit,
            policy,
            std::mem::take(&mut self.viewport_resized),
            self.emulate_materials,
            material_edge,
            &mut ops,
        );
        self.counters.ops += ops.len() as u32;
        if !ops.is_empty() {
            self.mark_semantics_dirty();
        }
        let mut surface =
            (self.sent_material.as_ref() != Some(&(material, shapes.clone()))).then(|| {
                self.sent_material = Some((material, shapes.clone()));
                SurfaceState {
                    material: Some(material.unwrap_or_default()),
                    material_shapes: Some(shapes),
                    ..SurfaceState::default()
                }
            });
        let input_region = self.cx.tree.input_region();
        if input_region != self.sent_input_region {
            let everywhere = Rect::new(
                geometry::Point::ZERO,
                geometry::Size::new(f32::from(i16::MAX), f32::from(i16::MAX)),
            );
            surface
                .get_or_insert_with(SurfaceState::default)
                .input_region = Some(input_region.clone().unwrap_or_else(|| vec![everywhere]));
            self.sent_input_region = input_region;
        }
        if self.cx.keyboard_interactivity != self.sent_keyboard {
            surface.get_or_insert_with(SurfaceState::default).keyboard =
                self.cx.keyboard_interactivity;
            self.sent_keyboard = self.cx.keyboard_interactivity;
        }
        let cursor = self
            .dispatcher
            .hovered
            .first()
            .and_then(|node| {
                self.cx.tree.ancestors(*node).find_map(|ancestor| {
                    self.cx
                        .tree
                        .get(ancestor)
                        .and_then(|element| element.style.cursor)
                })
            })
            .unwrap_or_default();
        let cursor = (self.sent_cursor != Some(cursor)).then(|| {
            self.sent_cursor = Some(cursor);
            cursor
        });
        let images = std::mem::take(&mut self.cx.image_uploads);
        let image_releases = std::mem::take(&mut self.cx.image_releases);
        UiFrame {
            ops,
            surface,
            cursor,
            images,
            image_releases,
        }
    }

    /// Gives ids to what was mounted or moved since the last frame. A new element has the id of
    /// the window until then, so a tree built before this would hold the window inside itself.
    fn assign_new_semantic_ids(&mut self) {
        let reparented: Vec<NodeId> = self
            .cx
            .tree
            .queues
            .render
            .iter()
            .copied()
            .filter(|id| {
                self.cx
                    .tree
                    .get(*id)
                    .is_some_and(|element| element.dirty.children)
            })
            .collect();
        for node in reparented {
            self.cx.assign_semantic_ids_below(node);
        }
    }

    fn refresh_semantics(&mut self) {
        self.assign_new_semantic_ids();
        self.semantics_dirty = false;
        self.semantics_built = true;
        self.counters.semantics_rebuilds += 1;
        let viewport = Rect::new(geometry::Point::ZERO, self.viewport);
        let diff =
            semantics_build::rebuild(&self.cx.tree, &mut self.semantics, self.focused, viewport);
        let updated = diff.updated.iter().map(|node| node.id);
        self.changed_semantics.extend(updated.chain(diff.removed));
    }

    /// Rebuilds the focus manager's Tab order when nodes moved, appeared or went away.
    pub(crate) fn ensure_focusables(&mut self) {
        if !self.focusables_dirty {
            return;
        }
        self.focusables_dirty = false;
        let mut ordered: Vec<(NodeId, Rect)> = Vec::new();
        let mut unvisited: Vec<NodeId> = self.cx.tree.keyboard_root().into_iter().collect();
        while let Some(id) = unvisited.pop() {
            let Some(element) = self.cx.tree.get(id).filter(|element| element.is_shown()) else {
                continue;
            };
            if element.is_focusable() {
                ordered.push((id, element.geometry.window_rect));
            }
            unvisited.extend(element.children.iter().rev().copied());
        }
        ordered.sort_by(|(_, a), (_, b)| {
            a.min_y()
                .total_cmp(&b.min_y())
                .then(a.min_x().total_cmp(&b.min_x()))
        });
        self.focus_manager.set_focusables(&ordered);
    }

    /// The current semantic tree.
    pub fn semantic_tree(&mut self) -> &SemanticTree {
        if self.semantics_dirty {
            self.refresh_semantics();
        }
        &self.semantics
    }

    /// The semantic changes since the last call, for accessibility adapters.
    pub fn take_semantic_diff(&mut self) -> Option<SemanticDiff> {
        if self.semantics_dirty {
            self.refresh_semantics();
        }
        if self.changed_semantics.is_empty() {
            return None;
        }
        let mut diff = SemanticDiff {
            root: self.semantics.root(),
            revision: self.semantics.revision(),
            ..SemanticDiff::default()
        };
        for id in std::mem::take(&mut self.changed_semantics) {
            match self.semantics.get(id) {
                Some(node) => diff.updated.push(node.clone()),
                None => diff.removed.push(id),
            }
        }
        Some(diff)
    }

    /// The focused element's semantic id.
    pub fn focused_semantic_id(&self) -> Option<SemanticId> {
        self.focused
            .and_then(|node| self.cx.tree.get(node))
            .map(|element| element.semantic_id)
    }

    fn element_of(&mut self, id: SemanticId) -> Result<NodeId, ActionError> {
        if self.semantics_dirty {
            self.refresh_semantics();
        }
        let tree = &self.cx.tree;
        if self.semantics.root() == Some(id) {
            tree.root()
        } else {
            tree.iter()
                .find(|(_, element)| element.semantic_id == id)
                .map(|(node, _)| node)
        }
        .ok_or(ActionError::UnknownNode(id.0))
    }

    /// Uses a control the way assistive technology asks for it: steps a slider, or opens and
    /// closes what a combo box or menu button discloses. A step leaves keyboard focus where it is
    /// and is heard by the control alone. A control behind an open modal counts as disabled.
    pub fn perform_capability(
        &mut self,
        id: SemanticId,
        capability: ActionKind,
    ) -> Result<(), ActionError> {
        let node = self.element_of(id)?;
        let path = self.cx.tree.path(node);
        let supported = self
            .semantics
            .get(id)
            .is_some_and(|semantic| semantic.supports(capability));
        let element = self
            .cx
            .tree
            .get(node)
            .ok_or(ActionError::UnknownNode(id.0))?;
        if element.disabled || !self.cx.tree.takes_keys(node) {
            return Err(ActionError::Disabled(path));
        }
        match capability {
            ActionKind::Increment if supported => self.press_on(node, NamedKey::ArrowUp),
            ActionKind::Decrement if supported => self.press_on(node, NamedKey::ArrowDown),
            ActionKind::Expand | ActionKind::Collapse
                if supported && element.expanded == Some(capability == ActionKind::Collapse) =>
            {
                return self.perform(id, &UiAction::Click);
            }
            _ => {
                return Err(ActionError::Unsupported {
                    action: capability.name(),
                    role: element.role.to_string(),
                    path,
                });
            }
        }
        self.mark_semantics_dirty();
        Ok(())
    }

    /// Scrolls the containers around a semantic node as little as needed to show it. A node behind
    /// an open modal is refused, as it is for a pointer or a key.
    pub fn scroll_into_view(&mut self, id: SemanticId) -> Result<(), ActionError> {
        let node = self.element_of(id)?;
        if !self.cx.tree.takes_keys(node) {
            return Err(ActionError::Disabled(self.cx.tree.path(node)));
        }
        self.reveal(node);
        self.mark_semantics_dirty();
        Ok(())
    }

    /// Performs a test, agent or accessibility action on a semantic node. The window node has no
    /// element of its own, so an action on it goes to the root view.
    pub fn perform(&mut self, id: SemanticId, action: &UiAction) -> Result<(), ActionError> {
        let node = self.element_of(id)?;
        let path = self.cx.tree.path(node);
        let element = self
            .cx
            .tree
            .get(node)
            .ok_or(ActionError::UnknownNode(id.0))?;
        if element.disabled {
            return Err(ActionError::Disabled(path));
        }
        let secure = element.semantics.secure;
        let center = element.geometry.window_rect.center();
        match action {
            UiAction::Click => {
                self.set_focus_if_focusable(node);
                self.click(node, true);
            }
            UiAction::DoubleClick => {
                self.click(node, true);
                let mut event = crate::handler::Dispatchable::Click(
                    crate::handler::ListenerKind::DoubleClick,
                    crate::event::Event::new(
                        crate::event::ClickEvent {
                            position: center,
                            count: 2,
                            modifiers: self.dispatcher.modifiers,
                        },
                        true,
                    ),
                );
                self.bubble(node, &mut event);
            }
            UiAction::Hover => {
                let pointer = input::PointerEvent::mouse(center);
                self.update_hover(center, &pointer);
            }
            UiAction::Focus => self.focus_and_reveal(Some(node)),
            UiAction::TypeText { text } => {
                if secure {
                    return Err(ActionError::Secure(path));
                }
                self.focus_and_reveal(Some(node));
                self.text_input(&input::TextInputEvent::Commit(text.clone()), true);
            }
            UiAction::PressKey { keybind } => self.press(*keybind),
            UiAction::Scroll { delta } => {
                let path = self.cx.tree.event_path(node);
                self.scroll_nearest(&path, *delta, true);
            }
            UiAction::Drag { to } => {
                let start = input::PointerEvent::mouse(center);
                let mut moved = start;
                moved.position = *to;
                moved.timestamp = start.timestamp + Duration::from_millis(100);
                let mut down = start;
                down.button = Some(input::PointerButton::Primary);
                self.pointer_down(&down);
                self.pointer_move(&moved);
                let mut up = moved;
                up.button = Some(input::PointerButton::Primary);
                self.pointer_up(&up);
            }
        }
        self.mark_semantics_dirty();
        Ok(())
    }

    fn set_focus_if_focusable(&mut self, node: NodeId) {
        if self
            .cx
            .tree
            .get(node)
            .is_some_and(crate::node::ElementNode::is_focusable)
        {
            self.set_focus(Some(node), false);
        }
    }

    /// Presses and releases a key on `node` alone, without giving it keyboard focus. The key does
    /// not bubble: the user aimed at this control, and an ancestor would take it for navigation.
    fn press_on(&mut self, node: NodeId, key: NamedKey) {
        let event = input::KeyboardEvent {
            key: input::Key::Named(key),
            code: input::PhysicalKey(0),
            text: None,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        for kind in [ListenerKind::KeyDown, ListenerKind::KeyUp] {
            let mut stroke = Dispatchable::Key(kind, crate::event::Event::new(event.clone(), true));
            self.dispatch_along(&[node], &mut stroke);
        }
    }

    fn press(&mut self, keybind: Keybind) {
        let event = input::KeyboardEvent {
            key: keybind.key,
            code: input::PhysicalKey(0),
            text: match keybind.key {
                input::Key::Character(character) if keybind.modifiers == Modifiers::NONE => {
                    Some(character.to_string())
                }
                _ => None,
            },
            repeat: false,
            modifiers: keybind.modifiers,
        };
        self.key_down(&event, true);
        self.key_up(&event, true);
    }

    /// Introspection of the reactive graph and tree, for devtools.
    pub fn inspect_signals(&self) -> inspect::SignalGraphSnapshot {
        inspect::SignalGraphSnapshot {
            signals: self.cx.signal_count(),
            observers: self.cx.observer_count(),
            scopes: self.cx.scope_count(),
            components: Vec::new(),
        }
    }

    /// Introspection of the laid-out tree, for devtools.
    pub fn inspect_layout(&self) -> inspect::LayoutSnapshot {
        let mut nodes = Vec::new();
        let Some(root) = self.cx.tree.root() else {
            return inspect::LayoutSnapshot { nodes };
        };
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            let Some(element) = self.cx.tree.get(id) else {
                continue;
            };
            let rect = element.geometry.window_rect;
            nodes.push(inspect::LayoutNodeInfo {
                path: self.cx.tree.path(id),
                rect: [
                    rect.min_x(),
                    rect.min_y(),
                    rect.size.width,
                    rect.size.height,
                ],
                style: crate::util::style_summary::summarize(&element.style),
                key: crate::NodeKey::of(id).0,
            });
            stack.extend(element.children.iter().rev().copied());
        }
        inspect::LayoutSnapshot { nodes }
    }

    /// Tools registered by mounted components with `cx.register_tool`.
    pub fn tools(&mut self) -> Vec<crate::tools::ToolInfo> {
        self.cx.live_tools()
    }

    /// Whether the tool list changed since the last call.
    pub fn tools_changed(&mut self) -> bool {
        self.cx.take_tools_changed()
    }

    /// Calls an app tool with JSON arguments; returns JSON text.
    pub fn call_tool(&mut self, name: &str, arguments: &str) -> Result<String, String> {
        let result = self.cx.call_tool(name, arguments);
        self.mark_semantics_dirty();
        result
    }

    /// Clipboard operations requested by handlers since the last call.
    pub fn take_clipboard_requests(&mut self) -> Vec<crate::cx::ClipboardRequest> {
        std::mem::take(&mut self.cx.clipboard_requests)
    }

    /// Where an input method should place its candidate window, when a text field has focus,
    /// and whether the field is secure.
    pub fn text_input_request(&self) -> Option<(Rect, bool)> {
        let element = self.cx.tree.get(self.focused?)?;
        matches!(
            element.role,
            semantics::Role::TextField | semantics::Role::SearchField
        )
        .then_some((element.geometry.window_rect, element.semantics.secure))
    }

    /// Number of mounted elements.
    pub fn node_count(&self) -> usize {
        self.cx.tree.len()
    }

    /// Pending tasks spawned with `cx.spawn`.
    pub fn pending_tasks(&self) -> usize {
        self.cx.tasks.pending_count()
    }
}
