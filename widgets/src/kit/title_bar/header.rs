use semantics::Role;
use view::{Cx, Element, IntoProp, Kind, NodeId, Prop, Semantic, Styled, bind};
use windowing::HostPlatform;

use super::{title_bar_spacer, window_controls};
use crate::{
    kit::{use_control_style, use_theme},
    text::text,
    util::themed::themed,
};

/// The kind behind [`window_header`].
pub struct WindowHeaderKind {
    title: Prop<String>,
}

impl Kind for WindowHeaderKind {
    const NAME: &'static str = "kit_window_header";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let style = use_control_style(cx);
        style.bind_type(cx, node);
        let client = matches!(
            style.host,
            HostPlatform::Crown | HostPlatform::Linux | HostPlatform::Headless
        );
        let title = text(self.title)
            .role(Role::Heading)
            .truncate()
            .font_semibold()
            .text_size(bind(move |runtime| {
                let metrics = style.metrics(runtime);
                metrics.text_size + if metrics.touch_target > 0.0 { 6.0 } else { 2.0 }
            }))
            .text_color(themed(theme, |theme| theme.text.primary));
        cx.set_children(
            node,
            (
                title,
                client.then(|| title_bar_spacer().label("Move window").focusable(false)),
                client.then(window_controls),
            ),
        );
    }
}

/// A heading with drag space and window buttons on client-decorated Linux windows.
/// A style preview does not change who owns the window frame.
pub fn window_header(title: impl IntoProp<String>) -> Element<WindowHeaderKind> {
    Element::new(WindowHeaderKind {
        title: title.into_prop(),
    })
    .flex_row()
    .items_center()
    .shrink(0.0)
    .min_h(48.0)
    .pl(16.0)
    .pr(6.0)
    .py(10.0)
}
