use std::{collections::HashMap, ops::Range, time::Duration};

use geometry::{Point, Size, Vector};
use gesture::{
    ArenaDecision, ClickConfig, ClickRecognizer, DragConfig, DragRecognizer, GestureArena,
    GestureOutput, LongPressConfig, LongPressRecognizer, PinchRecognizer, Recognizer, Vote,
};
use input::{
    AxisSource, Key, KeyboardEvent, Modifiers, NamedKey, PointerButton, PointerEvent, PointerId,
    PointerType, RelativeMotionEvent, TextInputEvent, TouchpadGesture, WheelDelta, WheelEvent,
};
use layouting::Overflow;
use smallvec::SmallVec;

use crate::{
    NodeId,
    event::{ClickEvent, DragEvent, Event, FocusEvent, LongPressEvent, PinchEvent, ScrollEvent},
    handler::{Dispatchable, ListenerKind},
    node::ElementNode,
    style_prop::StyleProp,
    ui::Ui,
};

/// A wheel notch scrolls this power of the viewport's extent, so it covers a useful share of a
/// small view and still not a whole page of a large one.
const WHEEL_STEP_EXPONENT: f32 = 2.0 / 3.0;

/// Which recognizer of a node an arena member is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum RecognizerSlot {
    Click,
    ContextClick,
    LongPress,
    Drag,
    Pinch,
}

impl RecognizerSlot {
    fn is_click(self) -> bool {
        matches!(self, Self::Click | Self::ContextClick)
    }
}

pub(crate) type GestureMember = (NodeId, RecognizerSlot);

/// Recognizers of one node; they persist across presses so click counts accumulate.
#[derive(Default)]
pub(crate) struct NodeRecognizers {
    click: Option<ClickRecognizer>,
    context_click: Option<ClickRecognizer>,
    long_press: Option<LongPressRecognizer>,
    drag: Option<DragRecognizer>,
    pinch: Option<PinchRecognizer>,
}

impl NodeRecognizers {
    fn get(&mut self, slot: RecognizerSlot) -> Option<&mut dyn Recognizer> {
        match slot {
            RecognizerSlot::Click => self
                .click
                .as_mut()
                .map(|recognizer| recognizer as &mut dyn Recognizer),
            RecognizerSlot::ContextClick => self
                .context_click
                .as_mut()
                .map(|recognizer| recognizer as &mut dyn Recognizer),
            RecognizerSlot::LongPress => self
                .long_press
                .as_mut()
                .map(|recognizer| recognizer as &mut dyn Recognizer),
            RecognizerSlot::Drag => self
                .drag
                .as_mut()
                .map(|recognizer| recognizer as &mut dyn Recognizer),
            RecognizerSlot::Pinch => self
                .pinch
                .as_mut()
                .map(|recognizer| recognizer as &mut dyn Recognizer),
        }
    }
}

/// Recognizes every press and release of `button`, however long it is held and however far it
/// travels. A long press or a drag claims the press before its release, and
/// [`Ui::is_released_on_target`] says where the release still clicks.
fn click_recognizer(button: PointerButton) -> ClickRecognizer {
    ClickRecognizer::new(ClickConfig {
        button,
        slop: f32::INFINITY,
        max_press_duration: Duration::MAX,
        ..ClickConfig::default()
    })
}

/// One pointer's press, from its first button down until that button is released.
pub(crate) struct PointerTrack {
    latest: PointerEvent,
    button: Option<PointerButton>,
    members: SmallVec<[GestureMember; 4]>,
    /// The innermost node the press may click.
    click_target: Option<NodeId>,
    /// The clickable node shown as pressed.
    pressed: Option<NodeId>,
}

/// Turns the UI's time into the time base of pointer events, which count from a different moment:
/// the latest press happened when the UI first polled after it.
#[derive(Default)]
pub(crate) struct PressClock {
    pressed: Duration,
    first_polled: Option<Duration>,
}

impl PressClock {
    fn event_time(&mut self, now: Duration) -> Duration {
        let first_polled = *self.first_polled.get_or_insert(now);
        self.pressed + now.saturating_sub(first_polled)
    }
}

/// Where `delta` scrolls `element` to, clamped to its content.
fn scrolled_offset(element: &ElementNode, delta: Vector) -> Vector {
    let geometry = element.geometry;
    let max = Vector::new(
        (geometry.content_size.width - geometry.rect.size.width).max(0.0),
        (geometry.content_size.height - geometry.rect.size.height).max(0.0),
    );
    let current = element.style.visual.content_offset;
    Vector::new(
        (current.x + delta.x).clamp(0.0, max.x),
        (current.y + delta.y).clamp(0.0, max.y),
    )
}

/// The shortest scroll along one axis that shows as much of `target` in `view` as fits.
fn distance_into_view(target: Range<f32>, view: Range<f32>) -> f32 {
    let (from_start, from_end) = (target.start - view.start, target.end - view.end);
    if from_start * from_end <= 0.0 {
        0.0
    } else if from_start.abs() < from_end.abs() {
        from_start
    } else {
        from_end
    }
}

/// Input routing state owned by [`Ui`].
#[derive(Default)]
pub(crate) struct Dispatcher {
    pub(crate) recognizers: HashMap<NodeId, NodeRecognizers>,
    pub(crate) arena: GestureArena<GestureMember>,
    pub(crate) pointers: HashMap<PointerId, PointerTrack>,
    press_clock: PressClock,
    pub(crate) hovered: Vec<NodeId>,
    /// The finger that hovers, unless a mouse or a pen moved after it.
    hovering_finger: Option<PointerId>,
    pub(crate) last_pointer: Point,
    /// Where the mouse or the pen is. A finger does not move it.
    mouse: Point,
    /// The user scrolled with the pointer since it was last tested.
    scrolled_under_pointer: bool,
    pub(crate) modifiers: Modifiers,
    /// The scroll container the fingers on the touchpad are moving.
    finger_scrolls: Option<NodeId>,
}

impl Ui {
    /// The nodes under `point`, deepest first, counting the work.
    pub(crate) fn hit_test(&mut self, point: Point) -> Vec<NodeId> {
        self.counters.hit_tests += 1;
        let tree = &self.cx.tree;
        let mut path = tree.hit_test_counted(point, &mut self.counters.hit_visits);
        tree.stop_at_modal(&mut path);
        path
    }

    fn ensure_recognizers(&mut self, node: NodeId) {
        let Some(element) = self.cx.tree.get(node) else {
            return;
        };
        let wants = |kind: ListenerKind| element.listens_to(kind);
        let click = wants(ListenerKind::Click) || wants(ListenerKind::DoubleClick);
        let context = wants(ListenerKind::ContextMenu);
        let long_press = wants(ListenerKind::LongPress);
        let drag = wants(ListenerKind::DragStart)
            || wants(ListenerKind::Drag)
            || wants(ListenerKind::DragEnd);
        let pinch = wants(ListenerKind::Pinch);
        if !(click || context || long_press || drag || pinch) {
            return;
        }
        let entry = self.dispatcher.recognizers.entry(node).or_default();
        if click && entry.click.is_none() {
            entry.click = Some(click_recognizer(PointerButton::Primary));
        }
        if context && entry.context_click.is_none() {
            entry.context_click = Some(click_recognizer(PointerButton::Secondary));
        }
        if long_press && entry.long_press.is_none() {
            entry.long_press = Some(LongPressRecognizer::new(LongPressConfig::default()));
        }
        if drag && entry.drag.is_none() {
            entry.drag = Some(DragRecognizer::new(DragConfig::default()));
        }
        if pinch && entry.pinch.is_none() {
            entry.pinch = Some(PinchRecognizer::default());
        }
    }

    fn with_recognizer<R>(
        &mut self,
        member: GestureMember,
        act: impl FnOnce(&mut dyn Recognizer) -> R,
    ) -> Option<R> {
        self.dispatcher
            .recognizers
            .get_mut(&member.0)
            .and_then(|recognizers| recognizers.get(member.1))
            .map(act)
    }

    fn apply_decisions(
        &mut self,
        decisions: impl IntoIterator<Item = ArenaDecision<GestureMember>>,
    ) {
        for decision in decisions {
            match decision {
                ArenaDecision::Won(member) => {
                    let mut outputs = Vec::new();
                    self.with_recognizer(member, |recognizer| {
                        recognizer.accepted();
                        recognizer.drain_outputs(&mut outputs);
                    });
                    self.deliver_outputs(member, outputs);
                }
                ArenaDecision::Lost(member) => {
                    self.with_recognizer(member, |recognizer| recognizer.rejected());
                }
            }
        }
    }

    fn vote(&mut self, pointer: PointerId, member: GestureMember, vote: Vote) {
        if vote == Vote::Pending {
            return;
        }
        let decisions = self.dispatcher.arena.resolve(pointer, member, vote);
        self.apply_decisions(decisions);
    }

    fn drain_winners(&mut self, pointer: PointerId) {
        let members: SmallVec<[GestureMember; 4]> = self
            .dispatcher
            .pointers
            .get(&pointer)
            .map(|track| track.members.clone())
            .unwrap_or_default();
        for member in members {
            let mut outputs = Vec::new();
            self.with_recognizer(member, |recognizer| recognizer.drain_outputs(&mut outputs));
            if !outputs.is_empty() {
                self.deliver_outputs(member, outputs);
            }
        }
    }

    fn origin_of(&self, node: NodeId) -> Option<Point> {
        let element = self.cx.tree.get(node)?;
        Some(element.geometry.window_rect.origin)
    }

    fn deliver_outputs(&mut self, (node, slot): GestureMember, outputs: Vec<GestureOutput>) {
        let origin = self.origin_of(node).unwrap_or(Point::ZERO);
        let last_pointer = self.dispatcher.last_pointer;
        let local = |position: Point| Point::new(position.x - origin.x, position.y - origin.y);
        for output in outputs {
            let output = match output {
                GestureOutput::Cancel if slot == RecognizerSlot::Drag => GestureOutput::DragEnd {
                    position: last_pointer,
                    velocity: Vector::ZERO,
                },
                output => output,
            };
            let mut dispatchable = match output {
                GestureOutput::Click { position, count } => {
                    let click = ClickEvent {
                        position: local(position),
                        count: u32::from(count),
                        modifiers: self.dispatcher.modifiers,
                    };
                    if slot == RecognizerSlot::ContextClick {
                        Dispatchable::Click(ListenerKind::ContextMenu, Event::new(click, false))
                    } else {
                        if count == 2 {
                            let mut double = Dispatchable::Click(
                                ListenerKind::DoubleClick,
                                Event::new(click, false),
                            );
                            self.bubble(node, &mut double);
                        }
                        Dispatchable::Click(ListenerKind::Click, Event::new(click, false))
                    }
                }
                GestureOutput::LongPress { position } => Dispatchable::LongPress(Event::new(
                    LongPressEvent {
                        position: local(position),
                    },
                    false,
                )),
                GestureOutput::DragStart { position } => Dispatchable::Drag(
                    ListenerKind::DragStart,
                    Event::new(
                        DragEvent {
                            position: local(position),
                            delta: Vector::ZERO,
                            total: Vector::ZERO,
                            velocity: Vector::ZERO,
                        },
                        false,
                    ),
                ),
                GestureOutput::Drag {
                    position,
                    delta,
                    total,
                } => Dispatchable::Drag(
                    ListenerKind::Drag,
                    Event::new(
                        DragEvent {
                            position: local(position),
                            delta,
                            total,
                            velocity: Vector::ZERO,
                        },
                        false,
                    ),
                ),
                GestureOutput::DragEnd { position, velocity } => Dispatchable::Drag(
                    ListenerKind::DragEnd,
                    Event::new(
                        DragEvent {
                            position: local(position),
                            delta: Vector::ZERO,
                            total: Vector::ZERO,
                            velocity,
                        },
                        false,
                    ),
                ),
                GestureOutput::Pinch {
                    scale, rotation, ..
                } => Dispatchable::Pinch(Event::new(PinchEvent { scale, rotation }, false)),
                GestureOutput::PinchStart
                | GestureOutput::PinchEnd { .. }
                | GestureOutput::Cancel => continue,
            };
            if self
                .cx
                .tree
                .get(node)
                .is_some_and(|element| element.disabled)
            {
                continue;
            }
            self.bubble(node, &mut dispatchable);
        }
    }

    /// Delivers `event` to `target` and its ancestors, up to the modal around it, until a handler
    /// stops propagation.
    pub(crate) fn bubble(&mut self, target: NodeId, event: &mut Dispatchable) {
        let path = self.cx.tree.event_path(target);
        self.dispatch_along(&path, event);
    }

    pub(crate) fn dispatch_along(&mut self, path: &[NodeId], event: &mut Dispatchable) {
        let kind = event.kind();
        for node in path {
            let has_listener = self
                .cx
                .tree
                .get(*node)
                .is_some_and(|element| element.listens_to(kind));
            if has_listener {
                let mut listeners = self
                    .cx
                    .tree
                    .get_mut(*node)
                    .map(|element| std::mem::take(&mut element.listeners))
                    .unwrap_or_default();
                for listener in listeners
                    .iter_mut()
                    .filter(|listener| listener.kind() == kind)
                {
                    event.invoke(listener, &mut self.cx);
                }
                if let Some(element) = self.cx.tree.get_mut(*node) {
                    listeners.append(&mut element.listeners);
                    element.listeners = listeners;
                }
            }
            if event.is_propagation_stopped() {
                break;
            }
        }
        self.cx.apply_pending();
        self.apply_focus_request();
        for (node, mut deferred) in std::mem::take(&mut self.cx.deferred) {
            self.bubble(node, &mut deferred);
        }
    }

    fn set_interaction(
        &mut self,
        node: NodeId,
        change: impl FnOnce(&mut crate::node::InteractionState),
    ) {
        let Some(element) = self.cx.tree.get_mut(node) else {
            return;
        };
        let before = element.interaction;
        change(&mut element.interaction);
        let has_variants = !element.variants.is_empty();
        if before != element.interaction && has_variants {
            self.cx.refresh_visual(node);
        }
    }

    /// Whether `event` is about another button than the one that started the pointer's press.
    fn is_chorded(&self, event: &PointerEvent) -> bool {
        self.dispatcher
            .pointers
            .get(&event.pointer_id)
            .is_some_and(|track| event.button.is_some() && track.button != event.button)
    }

    /// Shows `node` as released unless another pointer still presses it.
    fn release_pressed(&mut self, node: Option<NodeId>) {
        let held = |track: &PointerTrack| track.pressed == node;
        if let Some(node) = node
            && !self.dispatcher.pointers.values().any(held)
        {
            self.set_interaction(node, |state| state.pressed = false);
        }
    }

    /// The pointer left the window. A press it still holds is over: its release goes elsewhere,
    /// as when the compositor starts moving the window.
    pub(crate) fn pointer_leave(&mut self, pointer: &PointerEvent) {
        if self.dispatcher.pointers.contains_key(&pointer.pointer_id) {
            self.pointer_cancel(pointer);
        }
        self.dispatcher.hovering_finger = None;
        for node in std::mem::take(&mut self.dispatcher.hovered) {
            self.set_interaction(node, |state| state.hovered = false);
            let mut event =
                Dispatchable::Pointer(ListenerKind::PointerLeave, Event::new(*pointer, false));
            self.dispatch_along(&[node], &mut event);
        }
    }

    /// A finger is nowhere once its contact is over, so what it hovered is left. The other
    /// pointers are still there and keep their hover.
    fn end_finger_hover(&mut self, event: &PointerEvent) {
        if self.dispatcher.hovering_finger == Some(event.pointer_id) {
            self.pointer_leave(&PointerEvent {
                button: None,
                ..*event
            });
        }
    }

    /// Hovers what a wheel, a swipe or its fling moved under the resting pointer. A scroll that
    /// follows the keyboard hovers nothing: lists that select the hovered row would jump to it.
    pub(crate) fn refresh_hover(&mut self) {
        let scrolled = std::mem::take(&mut self.dispatcher.scrolled_under_pointer);
        if !scrolled || self.dispatcher.hovered.is_empty() {
            return;
        }
        let position = self.dispatcher.mouse;
        let pointer = PointerEvent {
            modifiers: self.dispatcher.modifiers,
            ..PointerEvent::mouse(position)
        };
        self.update_hover(position, &pointer);
    }

    fn follow_pointer(&mut self, event: &PointerEvent) {
        self.dispatcher.last_pointer = event.position;
        if event.pointer_type != PointerType::Touch {
            self.dispatcher.mouse = event.position;
        }
    }

    pub(crate) fn update_hover(&mut self, position: Point, pointer: &PointerEvent) {
        self.follow_pointer(pointer);
        self.dispatcher.hovering_finger =
            (pointer.pointer_type == PointerType::Touch).then_some(pointer.pointer_id);
        let path = self.hit_test(position);
        let previous = std::mem::take(&mut self.dispatcher.hovered);
        for node in previous.iter().filter(|node| !path.contains(node)) {
            self.set_interaction(*node, |state| state.hovered = false);
            let mut event =
                Dispatchable::Pointer(ListenerKind::PointerLeave, Event::new(*pointer, false));
            self.dispatch_along(&[*node], &mut event);
        }
        for node in path.iter().filter(|node| !previous.contains(node)) {
            self.set_interaction(*node, |state| state.hovered = true);
            let mut event =
                Dispatchable::Pointer(ListenerKind::PointerEnter, Event::new(*pointer, false));
            self.dispatch_along(&[*node], &mut event);
        }
        self.dispatcher.hovered = path;
    }

    pub(crate) fn pointer_down(&mut self, event: &PointerEvent) {
        self.momentum.cancel();
        self.dispatcher.press_clock = PressClock {
            pressed: event.timestamp,
            first_polled: None,
        };
        self.follow_pointer(event);
        self.dispatcher.modifiers = event.modifiers;
        let path = self.hit_test(event.position);
        let pointer = event.pointer_id;
        if self.is_chorded(event) {
            let mut dom_event =
                Dispatchable::Pointer(ListenerKind::PointerDown, Event::new(*event, false));
            self.dispatch_along(&path, &mut dom_event);
            return;
        }
        if self.dispatcher.pointers.contains_key(&pointer) {
            self.pointer_cancel(event);
        }
        let mut members: SmallVec<[GestureMember; 4]> = SmallVec::new();
        let mut votes = Vec::new();
        for node in &path {
            if self
                .cx
                .tree
                .get(*node)
                .is_some_and(|element| element.disabled)
            {
                continue;
            }
            self.ensure_recognizers(*node);
            for slot in [
                RecognizerSlot::Click,
                RecognizerSlot::ContextClick,
                RecognizerSlot::LongPress,
                RecognizerSlot::Drag,
            ] {
                let member = (*node, slot);
                let joined = self.with_recognizer(member, |recognizer| {
                    recognizer
                        .allows_pointer(event)
                        .then(|| recognizer.pointer_down(event))
                });
                if let Some(Some(vote)) = joined {
                    self.dispatcher.arena.add(pointer, member);
                    members.push(member);
                    votes.push((member, vote));
                }
            }
        }
        let closed = self.dispatcher.arena.close(pointer);
        let click_target = members
            .iter()
            .find(|(_, slot)| slot.is_click())
            .map(|(node, _)| *node);
        let track = PointerTrack {
            latest: *event,
            button: event.button,
            members,
            click_target,
            pressed: None,
        };
        self.dispatcher.pointers.insert(pointer, track);
        for (member, vote) in votes {
            self.vote(pointer, member, vote);
        }
        self.apply_decisions(closed);
        let pressed = path.iter().copied().find(|node| {
            self.cx
                .tree
                .get(*node)
                .is_some_and(|element| element.listens_to(ListenerKind::Click) && !element.disabled)
        });
        if let Some(node) = pressed {
            self.set_interaction(node, |state| state.pressed = true);
            if let Some(track) = self.dispatcher.pointers.get_mut(&pointer) {
                track.pressed = Some(node);
            }
        }
        let mut dom_event =
            Dispatchable::Pointer(ListenerKind::PointerDown, Event::new(*event, false));
        self.dispatch_along(&path, &mut dom_event);
        if !dom_event.is_default_prevented() {
            let target = path.iter().copied().find(|node| {
                self.cx
                    .tree
                    .get(*node)
                    .is_some_and(crate::node::ElementNode::is_focusable)
            });
            match target {
                Some(node) => self.set_focus(Some(node), false),
                None => self.set_focus(None, false),
            }
        }
    }

    /// Cancels active gestures before a host suspends input delivery.
    pub fn cancel_pointers(&mut self) {
        self.momentum.cancel();
        let active: Vec<_> = self
            .dispatcher
            .pointers
            .values()
            .map(|track| track.latest)
            .collect();
        for event in active {
            self.pointer_cancel(&event);
        }
    }

    pub(crate) fn pointer_move(&mut self, event: &PointerEvent) {
        if let Some(track) = self.dispatcher.pointers.get_mut(&event.pointer_id) {
            track.latest = *event;
        }
        self.dispatcher.modifiers = event.modifiers;
        self.update_hover(event.position, event);
        let pointer = event.pointer_id;
        let members = self
            .dispatcher
            .pointers
            .get(&pointer)
            .map(|track| track.members.clone())
            .unwrap_or_default();
        for member in members {
            if let Some(vote) =
                self.with_recognizer(member, |recognizer| recognizer.pointer_move(event))
            {
                self.vote(pointer, member, vote);
            }
        }
        self.drain_winners(pointer);
        let path = self.dispatcher.hovered.clone();
        let mut dom_event =
            Dispatchable::Pointer(ListenerKind::PointerMove, Event::new(*event, false));
        self.dispatch_along(&path, &mut dom_event);
    }

    pub(crate) fn relative_motion(&mut self, event: &RelativeMotionEvent) {
        // The hovered path can be stale when layout moves the target under a stationary
        // pointer; relative motion is exactly the case where no absolute move refreshes it.
        let path = self.hit_test(self.dispatcher.mouse);
        let mut dom_event = Dispatchable::RelativeMotion(Event::new(*event, false));
        self.dispatch_along(&path, &mut dom_event);
    }

    pub(crate) fn pointer_up(&mut self, event: &PointerEvent) {
        self.dispatcher.modifiers = event.modifiers;
        if !self.is_chorded(event) {
            self.release_pointer(event);
        }
        let path = self.hit_test(event.position);
        let mut dom_event =
            Dispatchable::Pointer(ListenerKind::PointerUp, Event::new(*event, false));
        self.dispatch_along(&path, &mut dom_event);
        self.end_finger_hover(event);
    }

    fn is_released_on_target(&mut self, event: &PointerEvent) -> bool {
        let track = self.dispatcher.pointers.get(&event.pointer_id);
        let Some(node) = track.and_then(|track| track.click_target) else {
            return false;
        };
        self.hit_test(event.position).contains(&node)
    }

    /// Settles the pointer's gestures now that the button that started them is up.
    fn release_pointer(&mut self, event: &PointerEvent) {
        let pointer = event.pointer_id;
        let mut members = self
            .dispatcher
            .pointers
            .get(&pointer)
            .map(|track| track.members.clone())
            .unwrap_or_default();
        // A long press can be due before a frame noticed it, and then it wins over the clicks.
        members.sort_by_key(|(_, slot)| slot.is_click());
        let on_target = self.is_released_on_target(event);
        for member in members {
            let vote = self.with_recognizer(member, |recognizer| {
                if member.1.is_click() && !on_target {
                    recognizer.pointer_cancel();
                    return Vote::Reject;
                }
                recognizer.pointer_up(event)
            });
            if let Some(vote) = vote {
                self.vote(pointer, member, vote);
            }
        }
        let swept = self.dispatcher.arena.sweep(pointer);
        self.apply_decisions(swept);
        self.drain_winners(pointer);
        let released = self.dispatcher.arena.release(pointer);
        self.apply_decisions(released);
        let track = self.dispatcher.pointers.remove(&pointer);
        self.release_pressed(track.and_then(|track| track.pressed));
    }

    pub(crate) fn pointer_cancel(&mut self, event: &PointerEvent) {
        let pointer = event.pointer_id;
        if let Some(track) = self.dispatcher.pointers.remove(&pointer) {
            for member in track.members {
                let mut outputs = Vec::new();
                self.with_recognizer(member, |recognizer| {
                    recognizer.pointer_cancel();
                    recognizer.drain_outputs(&mut outputs);
                });
                self.deliver_outputs(member, outputs);
            }
            self.release_pressed(track.pressed);
        }
        let released = self.dispatcher.arena.release(pointer);
        self.apply_decisions(released);
        let path = self.hit_test(event.position);
        let mut dom_event =
            Dispatchable::Pointer(ListenerKind::PointerCancel, Event::new(*event, false));
        self.dispatch_along(&path, &mut dom_event);
        self.end_finger_hover(event);
    }

    /// Fires the long presses that are due at `now`; whether a held pointer may still become one,
    /// so the caller polls again soon.
    pub fn poll_long_press(&mut self, now: Duration) -> bool {
        let waiting = self
            .dispatcher
            .pointers
            .values()
            .flat_map(|track| &track.members)
            .any(|(_, slot)| *slot == RecognizerSlot::LongPress);
        if waiting {
            self.poll_recognizers(now);
        }
        waiting
    }

    pub(crate) fn poll_recognizers(&mut self, now: Duration) {
        if self.dispatcher.pointers.is_empty() {
            return;
        }
        let now = self.dispatcher.press_clock.event_time(now);
        let active: Vec<(PointerId, GestureMember)> = self
            .dispatcher
            .pointers
            .iter()
            .flat_map(|(pointer, track)| {
                track.members.iter().map(move |member| (*pointer, *member))
            })
            .collect();
        for (pointer, member) in active {
            if let Some(vote) = self.with_recognizer(member, |recognizer| recognizer.poll(now)) {
                self.vote(pointer, member, vote);
            }
            self.drain_winners(pointer);
        }
    }

    pub(crate) fn touchpad(&mut self, gesture: &TouchpadGesture) {
        let path = self.hit_test(self.dispatcher.mouse);
        for node in path {
            self.ensure_recognizers(node);
            let member = (node, RecognizerSlot::Pinch);
            if let Some(vote) =
                self.with_recognizer(member, |recognizer| recognizer.touchpad(gesture))
                && vote == Vote::Accept
            {
                let mut outputs = Vec::new();
                self.with_recognizer(member, |recognizer| {
                    recognizer.accepted();
                    recognizer.drain_outputs(&mut outputs);
                });
                self.deliver_outputs(member, outputs);
                return;
            }
        }
    }

    pub(crate) fn wheel(&mut self, event: &WheelEvent, synthetic: bool) {
        let path = self.hit_test(event.position);
        let mut dom_event = Dispatchable::Wheel(Event::new(*event, synthetic));
        self.dispatch_along(&path, &mut dom_event);
        if dom_event.is_default_prevented() {
            return;
        }
        if event.source == AxisSource::Finger {
            self.momentum.stop_fling();
        } else {
            self.momentum.cancel();
        }
        let container = self.wheel_target(&path, event);
        let delta = match (event.delta, container) {
            (WheelDelta::Pixels(pixels), _) => pixels,
            (WheelDelta::Lines(lines), Some(node)) => {
                let viewport = self
                    .cx
                    .tree
                    .get(node)
                    .map_or(Size::ZERO, |element| element.geometry.rect.size);
                Vector::new(
                    lines.x * viewport.width.max(0.0).powf(WHEEL_STEP_EXPONENT),
                    lines.y * viewport.height.max(0.0).powf(WHEEL_STEP_EXPONENT),
                )
            }
            (WheelDelta::Lines(_), None) => return,
        };
        let Some(node) = container else {
            return;
        };
        if event.source == AxisSource::Finger {
            if event.stop {
                self.momentum.release(node, event.timestamp);
                return;
            }
            self.momentum.track(event.timestamp, delta);
        }
        self.dispatcher.scrolled_under_pointer |= self.scroll_container_by(node, delta, synthetic);
    }

    /// Moves a fling on by the frame at `now`.
    pub(crate) fn step_fling(&mut self, now: Duration) {
        let Some((node, delta)) = self.momentum.step(now) else {
            return;
        };
        if self.scroll_container_by(node, delta, false) {
            self.dispatcher.scrolled_under_pointer = true;
        } else {
            self.momentum.stop_fling();
        }
    }

    fn scroll_container(&self, path: &[NodeId]) -> Option<NodeId> {
        path.iter().copied().find(|node| {
            self.cx
                .tree
                .get(*node)
                .is_some_and(|element| element.style.layout.overflow == Overflow::Scroll)
        })
    }

    /// The innermost scroll container of `path` that `event` can still move along its larger axis,
    /// so a list that fits or reached its end lets the page around it scroll, and the little
    /// sideways motion in a downward swipe does not catch on a horizontal strip. Fingers keep the
    /// container they moved first until they lift.
    fn wheel_target(&mut self, path: &[NodeId], event: &WheelEvent) -> Option<NodeId> {
        let by_finger = event.source == AxisSource::Finger;
        let held = self
            .dispatcher
            .finger_scrolls
            .take()
            .filter(|node| by_finger && path.contains(node));
        let (WheelDelta::Pixels(delta) | WheelDelta::Lines(delta)) = event.delta;
        let direction = if delta.x.abs() > delta.y.abs() {
            Vector::new(delta.x, 0.0)
        } else {
            Vector::new(0.0, delta.y)
        };
        let movable = held.or_else(|| {
            path.iter().copied().find(|node| {
                self.cx.tree.get(*node).is_some_and(|element| {
                    element.style.layout.overflow == Overflow::Scroll
                        && scrolled_offset(element, direction)
                            != element.style.visual.content_offset
                })
            })
        });
        if by_finger && !event.stop {
            self.dispatcher.finger_scrolls = movable;
        }
        movable.or_else(|| self.scroll_container(path))
    }

    pub(crate) fn scroll_nearest(&mut self, path: &[NodeId], delta: Vector, synthetic: bool) {
        if let Some(node) = self.scroll_container(path) {
            self.scroll_container_by(node, delta, synthetic);
        }
    }

    /// Scrolls `node` by `delta`, clamped to its content; whether it moved.
    fn scroll_container_by(&mut self, node: NodeId, delta: Vector, synthetic: bool) -> bool {
        let Some(element) = self.cx.tree.get(node) else {
            return false;
        };
        let next = scrolled_offset(element, delta);
        if next == element.style.visual.content_offset {
            return false;
        }
        self.cx.apply_style(node, &StyleProp::ContentOffset(next));
        let mut scroll = Dispatchable::Scroll(Event::new(ScrollEvent { offset: next }, synthetic));
        self.bubble(node, &mut scroll);
        true
    }

    /// Who hears a key press: the focused node and its ancestors up to the modal around it, or
    /// the node that owns the keyboard. What was hidden or disabled while it had focus is skipped.
    fn key_path(&self) -> Vec<NodeId> {
        let Some(focused) = self.focused else {
            return self.cx.tree.keyboard_root().into_iter().collect();
        };
        let ancestors: Vec<NodeId> = self.cx.tree.ancestors(focused).collect();
        let is = |node: &NodeId, state: fn(&ElementNode) -> bool| {
            self.cx.tree.get(*node).is_some_and(state)
        };
        let outermost_hidden = ancestors
            .iter()
            .rposition(|node| is(node, |element| !element.is_shown()));
        let first = match outermost_hidden {
            Some(index) => index + 1,
            None => usize::from(is(&focused, |element| element.disabled)),
        };
        ancestors
            .get(first)
            .map(|node| self.cx.tree.event_path(*node))
            .unwrap_or_default()
    }

    /// The focused node, unless it was hidden or disabled since.
    fn typing_target(&self) -> Option<NodeId> {
        self.focused
            .filter(|focused| self.key_path().first() == Some(focused))
    }

    pub(crate) fn key_down(&mut self, event: &KeyboardEvent, synthetic: bool) {
        if !synthetic {
            self.dispatcher.modifiers = event.modifiers;
        }
        if let Some(node) = self.cx.tree.shortcut_target(event) {
            self.click(node, synthetic);
            return;
        }
        let path = self.key_path();
        let mut dom_event =
            Dispatchable::Key(ListenerKind::KeyDown, Event::new(event.clone(), synthetic));
        self.dispatch_along(&path, &mut dom_event);
        if dom_event.is_default_prevented() {
            return;
        }
        let activates = matches!(event.key, Key::Named(NamedKey::Enter | NamedKey::Space))
            && event.modifiers.is_empty();
        if activates
            && let Some(node) = self.typing_target()
            && self
                .cx
                .tree
                .get(node)
                .is_some_and(|element| element.listens_to(ListenerKind::Click))
        {
            self.click(node, synthetic);
            return;
        }
        self.ensure_focusables();
        if let Some(change) = self.focus_manager.handle_key(event) {
            let target = self.focus_manager.focused();
            let _ = change;
            self.focus_and_reveal(target);
        }
    }

    pub(crate) fn key_up(&mut self, event: &KeyboardEvent, synthetic: bool) {
        if !synthetic {
            self.dispatcher.modifiers = event.modifiers;
        }
        let path = self.key_path();
        let mut dom_event =
            Dispatchable::Key(ListenerKind::KeyUp, Event::new(event.clone(), synthetic));
        self.dispatch_along(&path, &mut dom_event);
    }

    pub(crate) fn text_input(&mut self, event: &TextInputEvent, synthetic: bool) {
        let Some(node) = self.typing_target() else {
            return;
        };
        let mut dom_event = Dispatchable::TextInput(Event::new(event.clone(), synthetic));
        self.bubble(node, &mut dom_event);
    }

    /// Clicks `node` as a keyboard activation, an agent or assistive technology would.
    pub(crate) fn click(&mut self, node: NodeId, synthetic: bool) {
        if self
            .cx
            .tree
            .get(node)
            .is_none_or(|element| element.disabled)
        {
            return;
        }
        let center = self
            .cx
            .tree
            .get(node)
            .map(|element| {
                let size = element.geometry.rect.size;
                Point::new(size.width / 2.0, size.height / 2.0)
            })
            .unwrap_or(Point::ZERO);
        let mut event = Dispatchable::Click(
            ListenerKind::Click,
            Event::new(
                ClickEvent {
                    position: center,
                    count: 1,
                    modifiers: self.dispatcher.modifiers,
                },
                synthetic,
            ),
        );
        self.bubble(node, &mut event);
    }

    pub(crate) fn set_focus(&mut self, target: Option<NodeId>, by_keyboard: bool) {
        if target == self.focused {
            if let Some(node) = target {
                self.set_interaction(node, |state| state.focus_visible = by_keyboard);
            }
            return;
        }
        if let Some(previous) = self.focused.take() {
            self.set_interaction(previous, |state| {
                state.focused = false;
                state.focus_visible = false;
            });
            let mut blur = Dispatchable::Focus(
                ListenerKind::Blur,
                Event::new(
                    FocusEvent {
                        visible: by_keyboard,
                    },
                    false,
                ),
            );
            self.dispatch_along(&[previous], &mut blur);
        }
        self.focused = target;
        match target {
            Some(node) => {
                self.ensure_focusables();
                self.focus_manager.focus(node);
                self.set_interaction(node, |state| {
                    state.focused = true;
                    state.focus_visible = by_keyboard;
                });
                let mut focus = Dispatchable::Focus(
                    ListenerKind::Focus,
                    Event::new(
                        FocusEvent {
                            visible: by_keyboard,
                        },
                        false,
                    ),
                );
                self.dispatch_along(&[node], &mut focus);
            }
            None => {
                self.focus_manager.blur();
            }
        }
        self.mark_semantics_dirty();
    }

    /// Moves keyboard focus to `target` and has the next layout scroll it into view: a node that
    /// was just mounted has no place yet.
    pub(crate) fn focus_and_reveal(&mut self, target: Option<NodeId>) {
        self.set_focus(target, true);
        self.reveals_focus = true;
    }

    pub(crate) fn reveal_focused(&mut self) {
        if let Some(focused) = self.focused {
            self.reveal(focused);
        }
    }

    /// Scrolls every container around `node`, up to the modal around it, as little as needed to
    /// show it.
    pub(crate) fn reveal(&mut self, node: NodeId) {
        let path = self.cx.tree.event_path(node);
        for ancestor in path.into_iter().skip(1) {
            let (Some(target), Some(container)) =
                (self.cx.tree.get(node), self.cx.tree.get(ancestor))
            else {
                return;
            };
            if container.style.layout.overflow != Overflow::Scroll {
                continue;
            }
            let (shown, view) = (target.geometry.window_rect, container.geometry.window_rect);
            let delta = Vector::new(
                distance_into_view(shown.min_x()..shown.max_x(), view.min_x()..view.max_x()),
                distance_into_view(shown.min_y()..shown.max_y(), view.min_y()..view.max_y()),
            );
            self.scroll_container_by(ancestor, delta, false);
        }
    }

    pub(crate) fn apply_focus_request(&mut self) {
        let requested = self.cx.focus_request.take();
        if let Some(request) = requested.filter(|asked| self.cx.tree.get(asked.node).is_some()) {
            self.focusables_dirty = true;
            self.set_focus(Some(request.node), true);
            self.reveals_focus = request.scrolls;
        }
    }

    pub(crate) fn forget_nodes(&mut self, removed: &[NodeId]) {
        self.forget_drop_nodes(removed);
        for node in removed {
            self.dispatcher.recognizers.remove(node);
            self.dispatcher.hovered.retain(|hovered| hovered != node);
            if self.focused == Some(*node) {
                self.focused = None;
                let _ = self.focus_manager.blur();
            }
        }
        self.close_modals(removed);
    }
}
