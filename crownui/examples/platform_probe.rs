//! A bounded, animated window for native and GPU qualification jobs.
use crownui::prelude::*;

fn advance(cx: &mut Cx, frame: Signal<u32>) {
    cx.request_animation_frame(move |cx, _| {
        let next = frame.get(cx) + 1;
        frame.set(cx, next);
        if next == 60 {
            eprintln!("CrownUI completed 60 animation callbacks");
            cx.close_window();
        } else {
            advance(cx, frame);
        }
    });
}

fn main() -> Result<(), crownui::RunError> {
    let root = component(|cx| {
        let frame = cx.signal(0_u32);
        let size = cx.window_size();
        let enabled = cx.signal(true);
        advance(cx, frame);
        vstack((
            crownui::kit::window_header("Platform probe"),
            text(bind(move |rt| {
                format!(
                    "Frame {} at {} logical pixels",
                    frame.get(rt),
                    size.get(rt).width
                )
            })),
            crownui::kit::toggle(enabled),
            crownui::kit::button("Close").on_click(|cx, _| cx.close_window()),
        ))
        .gap(12.0)
        .p(16.0)
    });
    crownui::run(root, AppConfig::new("Platform probe").size(480, 320))
}
