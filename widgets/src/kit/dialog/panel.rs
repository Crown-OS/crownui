use semantics::Role;
use view::{Cx, Element, Kind, Listener, NodeId, StyleProp, Styled, ViewSeq};

use super::{initial_focus::first_focusable, metrics::*};
use crate::{
    kit::{INTER_FAMILY, TEXT_SIZE, use_theme},
    util::{glass::glass_surface, spring, themed::bind_themed_style},
};

/// The kind behind the card a [`dialog`](super::dialog) shows.
pub struct DialogPanelKind<C> {
    content: C,
}

impl<C: ViewSeq> Kind for DialogPanelKind<C> {
    const NAME: &'static str = "kit_dialog_panel";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        cx.set_role(node, Role::Dialog);
        let plate = glass_surface(cx, node, theme, RADIUS);
        bind_themed_style(cx, node, theme, |theme| {
            StyleProp::TextColor(theme.text.body)
        });
        cx.set_children(node, (plate, self.content));
        let first = first_focusable(cx.tree(), node);
        cx.request_focus_without_scrolling(first.unwrap_or(node));
        cx.add_listener(
            node,
            Listener::PointerDown(Box::new(|_, event| event.stop_propagation())),
        );
    }
}

pub(super) fn dialog_panel<C: ViewSeq>(content: C) -> Element<DialogPanelKind<C>> {
    Element::new(DialogPanelKind { content })
        .flex_col()
        .gap(GAP)
        .p(PADDING)
        .min_w(MIN_WIDTH)
        .max_w(MAX_WIDTH)
        .shrink(0.0)
        .rounded(RADIUS)
        .border(BORDER_WIDTH)
        .text_size(TEXT_SIZE)
        .font_family(INTER_FAMILY)
        .enter(|style| style.opacity(0.0).scale(APPEAR_SCALE))
        .transition(spring::snappy())
}
