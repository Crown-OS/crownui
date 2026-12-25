use crowntest::{Role, TestApp, role};
use view::{Listeners, component};
use widgets::kit::{Theme, button, provide_theme, toast_host, use_toasts};

#[test]
fn a_resting_toast_needs_no_animation_frames() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        toast_host(component(|cx| {
            let toasts = use_toasts(cx);
            button("Copy").on_click(move |cx, _| toasts.show(cx, "Copied"))
        }))
    }));
    app.click(role(Role::Button).name("Copy")).advance_ms(1_000);

    let mut woken_for_nothing = 0;
    for _ in 0..60 {
        let asked_for_a_frame = app.inline().ui().wants_animation_frame();
        app.advance_ms(16);
        let stats = app.inline().last_stats();
        if asked_for_a_frame && stats.recorded == 0 && !stats.animating {
            woken_for_nothing += 1;
        }
    }
    assert_eq!(woken_for_nothing, 0);
}
