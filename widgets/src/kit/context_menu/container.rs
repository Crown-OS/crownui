use semantics::Role;
use view::{Cx, Element, Kind, NodeId, Styled, View, ViewSeq};

use super::metrics::*;
use crate::{kit::use_theme, scroll_view::scroll_view, stack::vstack, util::glass::glass_surface};

/// The kind behind [`context_menu`].
pub struct ContextMenuKind<Items> {
    items: Items,
}

impl<Items: ViewSeq> Kind for ContextMenuKind<Items> {
    const NAME: &'static str = "kit_context_menu";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        cx.set_role(node, Role::Menu);
        let plate = glass_surface(cx, node, theme, MENU_RADIUS);
        cx.set_children(node, (plate, self.items));
    }
}

/// The rows of a menu that may be cut to the window's height: they scroll inside the panel.
pub(super) fn scrolling_rows<Items: ViewSeq>(items: Items) -> impl View {
    scroll_view(vstack(items).items_stretch())
}

/// Stacks menu rows in a frosted-glass panel that blurs what lies behind it and grows to fit
/// its widest row.
pub fn context_menu<Items: ViewSeq>(items: Items) -> Element<ContextMenuKind<Items>> {
    Element::new(ContextMenuKind { items })
        .flex_col()
        .items_stretch()
        .self_start()
        .min_w(MENU_MIN_WIDTH)
        .px(MENU_H_PADDING)
        .py(MENU_V_PADDING)
        .rounded(MENU_RADIUS)
        .border(BORDER_WIDTH)
        .shrink(0.0)
}
