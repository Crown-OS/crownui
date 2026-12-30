use view::{Styled, View, component};

use crate::kit::{
    ControlStyle, Preview, button, navigation_split, provide_control_style, window_header,
};

pub(super) fn previews() -> Vec<Preview> {
    vec![
        Preview {
            name: "window_header",
            build: || crate::stack::vstack(window_header("Preferences")).boxed(),
        },
        Preview {
            name: "navigation_split",
            build: || {
                component(|cx| {
                    provide_control_style(cx, ControlStyle::Material);
                    let detail = cx.signal(false);
                    navigation_split(detail, button("Layout"), button("Back")).h(144.0)
                })
                .boxed()
            },
        },
    ]
}
