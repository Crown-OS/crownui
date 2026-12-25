use geometry::Color;
use input::{Key, NamedKey};
use layouting::{Dimension, Position};
use reactive::Signal;
use view::{
    Cx, Element, Kind, Listener, Listeners, Modifier, NodeId, Semantic, SizeProperty, StyleProp,
    Styled, ViewSeq,
};

use super::{metrics::*, panel::dialog_panel};
use crate::{
    kit::{Theme, ThemeMode, use_theme},
    scroll_view::scroll_view,
    stack::vstack,
    util::{spring, themed::themed},
};

fn scrim_color(theme: &Theme) -> Color {
    let alpha = match theme.mode {
        ThemeMode::Dark => DARK_SCRIM_ALPHA,
        ThemeMode::Light => LIGHT_SCRIM_ALPHA,
    };
    Color {
        a: alpha,
        ..theme.surface.shadow
    }
}

/// The kind behind the window-covering layer of an open [`dialog`](super::dialog): the scrim
/// and the centered card.
pub struct DialogSheetKind<C> {
    content: C,
    open: Signal<bool>,
    dismiss_on_scrim: bool,
}

impl<C: ViewSeq> Kind for DialogSheetKind<C> {
    const NAME: &'static str = "kit_dialog_sheet";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let Self {
            content,
            open,
            dismiss_on_scrim,
        } = self;
        let scrim = vstack(())
            .absolute()
            .inset(0.0)
            .bg(themed(theme, scrim_color))
            .enter(|style| style.opacity(0.0))
            .transition(spring::crisp());
        let fill = StyleProp::Size(SizeProperty::MinHeight, Dimension::Percent(1.0));
        let centered = vstack(dialog_panel(content))
            .items_center()
            .justify_center()
            .modifier(Modifier::Style(fill));
        let page = scroll_view(centered)
            .absolute()
            .inset(0.0)
            .focusable(false)
            .on_pointer_down(move |cx, event| {
                event.prevent_default();
                if dismiss_on_scrim {
                    open.set(cx, false);
                }
            });
        cx.set_default_style(node, StyleProp::Position(Position::Absolute));
        cx.set_modal(node);
        cx.add_listener(
            node,
            Listener::KeyDown(Box::new(move |cx, event| {
                if event.key == Key::Named(NamedKey::Escape) {
                    open.set(cx, false);
                    event.prevent_default();
                }
            })),
        );
        cx.set_children(node, (scrim, page));
    }
}

pub(super) fn dialog_sheet<C: ViewSeq>(
    content: C,
    open: Signal<bool>,
    dismiss_on_scrim: bool,
) -> Element<DialogSheetKind<C>> {
    Element::new(DialogSheetKind {
        content,
        open,
        dismiss_on_scrim,
    })
    .exit(|style| style.opacity(0.0))
    .transition(spring::crisp())
}
