use geometry::Vector;
use semantics::Role;
use view::{
    Cx, Element, ItemLayout, Kind, Listener, NodeId, Semantic, Styled, bind, lazy_index, show,
};

use super::{handles::SelectHandles, metrics::*, row::option_row};
use crate::{
    kit::{INTER_FAMILY, TEXT_SIZE, icon::tinted_icon, icons, use_theme},
    scroll_options::ScrollOptions,
    scroll_view::scroll_view,
    stack::vstack,
    util::{glass::glass_surface, spring, themed::themed},
};

const PILL_WIDTH: f32 = TRIGGER_WIDTH - PANEL_PADDING * 2.0;
const CHECK_X: f32 = PILL_WIDTH - ROW_H_PADDING - CHECK_BOX;
const CHECK_Y: f32 = (ROW_HEIGHT - CHECK_BOX) / 2.0;

fn highlight_pill(
    theme: reactive::Signal<crate::kit::Theme>,
    handles: SelectHandles,
) -> Element<crate::stack::StackKind<()>> {
    let mut resting_row = 0;
    vstack(())
        .absolute()
        .left(0.0)
        .top(0.0)
        .w(PILL_WIDTH)
        .h(ROW_HEIGHT)
        .rounded(ROW_RADIUS)
        .border(BORDER_WIDTH)
        .bg(themed(theme, |theme| theme.menu.selected_bg))
        .border_color(themed(theme, |theme| theme.menu.selected_border))
        .translate(bind(move |runtime| {
            if let Some(row) = handles.highlighted.get(runtime) {
                resting_row = row;
            }
            Vector::new(0.0, resting_row as f32 * ROW_HEIGHT)
        }))
        .transition(spring::snappy())
        .enter(|style| style.opacity(0.0))
        .exit(|style| style.opacity(0.0))
}

fn checkmark(
    theme: reactive::Signal<crate::kit::Theme>,
    handles: SelectHandles,
) -> Element<crate::svg::SvgKind> {
    let row = move |runtime: &mut reactive::Runtime| {
        let count = handles.option_count(runtime);
        handles.selected.get(runtime).filter(|&row| row < count)
    };
    let ink = move |runtime: &mut reactive::Runtime| {
        let lit = row(runtime).is_some() && handles.highlighted.get(runtime) == row(runtime);
        theme.with(runtime, |theme| {
            if lit {
                theme.menu.selected_text
            } else {
                theme.menu.text
            }
        })
    };
    tinted_icon(icons::CHECK, ICON_STROKE, bind(ink))
        .size(CHECK_BOX)
        .absolute()
        .left(0.0)
        .top(0.0)
        .hidden(bind(move |runtime| row(runtime).is_none()))
        .translate(bind(move |runtime| {
            let row = row(runtime).unwrap_or(0);
            Vector::new(CHECK_X, row as f32 * ROW_HEIGHT + CHECK_Y)
        }))
        .transition(spring::snappy())
}

/// The kind behind the floating panel of a select.
pub struct SelectPanelKind {
    handles: SelectHandles,
}

impl Kind for SelectPanelKind {
    const NAME: &'static str = "kit_select_panel";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let handles = self.handles;
        cx.set_role(node, Role::List);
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

        let pill = show(
            bind(move |runtime| handles.highlighted.get(runtime).is_some()),
            move || highlight_pill(theme, handles),
            || vstack(()),
        )
        .absolute()
        .left(0.0)
        .top(0.0);
        let option_count = handles.option_count(cx);
        let (count, revision) = (cx.signal(option_count), cx.signal(0));
        let scroll = handles.popup.scroll();
        let rows = lazy_index(
            count,
            revision,
            ItemLayout::rows(ROW_HEIGHT),
            scroll,
            move |cx, index| {
                let label = handles
                    .options
                    .with_untracked(cx, |options| options.get(index).cloned());
                option_row(label.unwrap_or_default(), index, handles)
            },
        )
        .role(Role::Group);
        let rows = scroll_view(vstack((pill, rows, checkmark(theme, handles))).relative())
            .scroll_handle(scroll)
            .h(bind(move |runtime| handles.popup.rows_height(runtime)));
        cx.set_children(node, (plate, rows));
    }
}

pub(super) fn select_panel(handles: SelectHandles) -> Element<SelectPanelKind> {
    Element::new(SelectPanelKind { handles })
        .relative()
        .flex_col()
        .items_stretch()
        .w(TRIGGER_WIDTH)
        .p(PANEL_PADDING)
        .rounded(PANEL_RADIUS)
        .border(BORDER_WIDTH)
        .text_size(TEXT_SIZE)
        .font_family(INTER_FAMILY)
}
