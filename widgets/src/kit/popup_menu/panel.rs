use semantics::Role;
use view::{AnyView, Cx, Element, Kind, Listener, NodeId, Styled, View, bind};

use super::{
    entry::RowSpec, handles::MenuHandles, metrics::*, row::pickable_row, separator::separator_row,
};
use crate::{
    kit::{INTER_FAMILY, TEXT_SIZE, use_theme},
    scroll_options::ScrollOptions,
    scroll_view::scroll_view,
    stack::vstack,
    util::glass::glass_surface,
};

fn row_height(row: &RowSpec) -> f32 {
    if row.separator {
        SEPARATOR_HEIGHT
    } else {
        ROW_HEIGHT
    }
}

/// How far below the first row `rows` end.
pub(super) fn rows_height(rows: &[RowSpec]) -> f32 {
    rows.iter().map(row_height).sum()
}

pub(super) fn panel_height(rows: &[RowSpec]) -> f32 {
    PANEL_PADDING * 2.0 + rows_height(rows)
}

/// The kind behind the floating panel of a popup menu.
pub struct PopupMenuPanelKind {
    rows: Vec<RowSpec>,
    handles: MenuHandles,
}

impl Kind for PopupMenuPanelKind {
    const NAME: &'static str = "kit_popup_menu_panel";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let handles = self.handles;
        cx.set_role(node, Role::Menu);
        let plate = glass_surface(cx, node, theme, PANEL_RADIUS);
        cx.add_listener(
            node,
            Listener::PointerDown(Box::new(|_, event| event.prevent_default())),
        );
        cx.add_listener(
            node,
            Listener::Click(Box::new(|_, event| event.stop_propagation())),
        );
        cx.add_listener(
            node,
            Listener::PointerLeave(Box::new(move |cx, _| handles.highlighted.set(cx, None))),
        );
        let rows: Vec<AnyView> = self
            .rows
            .into_iter()
            .enumerate()
            .map(|(index, spec)| {
                if spec.separator {
                    separator_row().boxed()
                } else {
                    pickable_row(spec, index, handles).boxed()
                }
            })
            .collect();
        let rows = scroll_view(vstack(rows).items_stretch())
            .scroll_handle(handles.popup.scroll())
            .h(bind(move |runtime| handles.popup.rows_height(runtime)));
        cx.set_children(node, (plate, rows));
    }
}

pub(super) fn popup_menu_panel(
    rows: Vec<RowSpec>,
    handles: MenuHandles,
) -> Element<PopupMenuPanelKind> {
    Element::new(PopupMenuPanelKind { rows, handles })
        .flex_col()
        .items_stretch()
        .p(PANEL_PADDING)
        .min_w(PANEL_MIN_WIDTH)
        .max_w(PANEL_MAX_WIDTH)
        .rounded(PANEL_RADIUS)
        .border(1.0)
        .text_size(TEXT_SIZE)
        .font_family(INTER_FAMILY)
}
