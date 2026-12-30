use layouting::{Dimension, Display, FlexDirection};
use reactive::Signal;
use view::{Cx, Element, Kind, NodeId, SizeProperty, StyleProp, Styled, View};

use super::compact::provide_compact;
use crate::stack::vstack;

const PANE_BREAKPOINT: f32 = 600.0;
const SIDEBAR_BREAKPOINT: f32 = 840.0;

/// The kind behind [`navigation_split`].
pub struct NavigationSplitKind<Menu, Detail> {
    menu: Menu,
    detail: Detail,
    show_detail: Signal<bool>,
}

impl<Menu: View, Detail: View> Kind for NavigationSplitKind<Menu, Detail> {
    const NAME: &'static str = "kit_navigation_split";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        cx.set_default_style(node, StyleProp::FlexDirection(FlexDirection::Row));
        let size = cx.observe_size(node);
        let viewport = cx.window_size();
        let width = move |runtime: &mut reactive::Runtime| {
            let measured = size.get(runtime).width;
            if measured > 0.0 {
                measured
            } else {
                viewport.get(runtime).width
            }
        };
        let compact = move |runtime: &mut reactive::Runtime| {
            (PANE_BREAKPOINT..SIDEBAR_BREAKPOINT).contains(&width(runtime))
        };
        let menu = cx.build(view::component(move |cx| {
            provide_compact(cx, view::Prop::Dynamic(Box::new(compact)));
            vstack(self.menu).shrink(0.0)
        }));
        cx.bind_style(menu, move |runtime| {
            let available = width(runtime);
            let menu_width = if available < PANE_BREAKPOINT {
                Dimension::Percent(1.0)
            } else if available < SIDEBAR_BREAKPOINT {
                Dimension::Length(72.0)
            } else {
                Dimension::Length(260.0)
            };
            StyleProp::Size(SizeProperty::Width, menu_width)
        });
        let detail = cx.build(vstack(self.detail).flex_1().min_w(0.0));
        for (pane, is_detail) in [(menu, false), (detail, true)] {
            let hidden = move |runtime: &mut reactive::Runtime| {
                width(runtime) < PANE_BREAKPOINT && self.show_detail.get(runtime) != is_detail
            };
            cx.bind_style(pane, move |runtime| {
                StyleProp::Display(if hidden(runtime) {
                    Display::None
                } else {
                    Display::Flex
                })
            });
            cx.bind_style(pane, move |runtime| StyleProp::Hidden(hidden(runtime)));
        }
        cx.adopt_children(node, vec![menu, detail]);
        for (from, to, show_detail) in [(menu, detail, true), (detail, menu, false)] {
            cx.transfer_focus_when(from, to, move |runtime| {
                width(runtime) < PANE_BREAKPOINT && self.show_detail.get(runtime) == show_detail
            });
        }
    }
}

/// Shows one pane below 600 logical pixels, a rail below 840, and a full sidebar otherwise.
/// Set `show_detail` on selection and clear it on Back. Both panes keep their local state.
pub fn navigation_split<Menu: View, Detail: View>(
    show_detail: Signal<bool>,
    menu: Menu,
    detail: Detail,
) -> Element<NavigationSplitKind<Menu, Detail>> {
    Element::new(NavigationSplitKind {
        menu,
        detail,
        show_detail,
    })
    .w_full()
    .h_full()
}
