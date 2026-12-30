use geometry::Size;
use reactive::Signal;
use semantics::Role;
use view::{Cx, Element, Kind, Listener, NodeId, Semantic, Styled, bind, component, show};

use super::{
    handles::{OpenedBy, SelectHandles},
    keyboard::handle_key,
    metrics::*,
    options::SelectPresentation,
    panel::select_panel,
    skin::build_skin,
};
use crate::{
    stack::vstack,
    util::{
        anchored_popup::{AnchoredPopup, instant},
        interaction::Interaction,
    },
};

/// The kind behind [`select`](super::select).
pub struct SelectKind {
    options: Signal<Vec<String>>,
    selected: Signal<Option<usize>>,
    pub(super) placeholder: String,
    pub(super) start_open: bool,
    pub(super) presentation: SelectPresentation,
}

impl Kind for SelectKind {
    const NAME: &'static str = "kit_select";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let disabled = cx.observe_disabled(node);
        let interaction = Interaction::track(cx, node);
        let popup = AnchoredPopup::new(cx, node, Size::new(TRIGGER_WIDTH, TRIGGER_HEIGHT));
        let style = crate::kit::use_control_style(cx);
        style.bind_type(cx, node);
        style.bind_height(cx, node, |metrics| metrics.field_height);
        let handles = SelectHandles {
            style,
            row_height: cx.memo(move |runtime| ROW_HEIGHT.max(style.metrics(runtime).touch_target)),
            popup,
            options: self.options,
            placeholder: cx.signal(self.placeholder),
            selected: self.selected,
            highlighted: cx.signal(None),
            typed: cx.signal(String::new()),
            root: node,
        };
        let anchor = cx.observe_rect(node);
        let window = cx.window_size();
        let mut previous_extent = None;
        cx.effect(move |runtime| {
            if !popup.is_open(runtime) {
                previous_extent = None;
                return;
            }
            let viewport = window.get(runtime);
            let anchor = anchor.get(runtime);
            let sheet = match self.presentation {
                SelectPresentation::Automatic => {
                    viewport.width < 600.0 && style.metrics(runtime).touch_target > 0.0
                }
                SelectPresentation::Anchored => false,
                SelectPresentation::Sheet => true,
            };
            let height = panel_height(
                handles.option_count(runtime),
                handles.row_height.get(runtime),
            );
            popup.reposition(runtime, anchor, viewport, height, sheet);
            let extent = (
                anchor.size,
                popup.rows_height(runtime),
                handles.row_height.get(runtime),
                sheet,
            );
            if previous_extent.replace(extent) == Some(extent) {
                return;
            }
            runtime.untrack(|runtime| {
                if let Some(row) = handles
                    .highlighted
                    .get(runtime)
                    .or_else(|| handles.selected.get(runtime))
                {
                    handles.show_row(runtime, row);
                }
            });
        });
        cx.set_role(node, Role::ComboBox);
        cx.bind_expanded(node, move |runtime| popup.is_open(runtime));
        cx.bind_value(node, move |runtime| {
            let selected = handles.selected.get(runtime);
            handles
                .options
                .with(runtime, |options| {
                    selected.and_then(|index| options.get(index).cloned())
                })
                .unwrap_or_default()
        });
        cx.effect(move |runtime| {
            handles.options.with(runtime, |_| ());
            handles.close(runtime);
        });
        cx.add_listener(
            node,
            Listener::Click(Box::new(move |cx, event| {
                let opened_by = if event.is_synthetic() {
                    OpenedBy::Keyboard
                } else {
                    OpenedBy::Pointer
                };
                if !disabled.get(cx) {
                    handles.toggle(cx, opened_by);
                }
            })),
        );
        cx.add_listener(
            node,
            Listener::Blur(Box::new(move |cx, _| handles.close(cx))),
        );
        cx.add_listener(
            node,
            Listener::KeyDown(Box::new(move |cx, event| {
                if !disabled.get(cx) {
                    handle_key(cx, event, handles);
                }
            })),
        );

        let skin = build_skin(cx, node, handles, interaction);
        let overlay = cx.build(
            show(
                popup.open_signal(),
                move || component(move |cx| popup.appear(cx, select_panel(handles))),
                || vstack(()),
            )
            .absolute()
            .top_layer()
            .left(bind(move |runtime| popup.left(runtime)))
            .top(bind(move |runtime| popup.top(runtime)))
            .transition(instant()),
        );
        cx.adopt_children(node, vec![skin, overlay]);
        if self.start_open {
            handles.toggle(cx, OpenedBy::Pointer);
        }
    }
}

pub(super) fn select_element(
    options: Signal<Vec<String>>,
    selected: Signal<Option<usize>>,
) -> Element<SelectKind> {
    Element::new(SelectKind {
        options,
        selected,
        placeholder: String::new(),
        start_open: false,
        presentation: SelectPresentation::Automatic,
    })
    .relative()
    .self_start()
    .w(TRIGGER_WIDTH)
    .shrink(0.0)
    .focusable(true)
}
