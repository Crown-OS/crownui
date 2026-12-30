use crowntest::{Role, TestApp, role};
use motion::MotionPolicy;
use view::{Listeners, Semantic, View, component};
use widgets::{
    hstack,
    kit::{
        SearchOptions, TextInputOptions, Theme, button, dialog, provide_theme, search, select,
        spinner, toast_host, toggle, use_toasts,
    },
    text, vstack,
};

fn themed<V: View>(build: impl FnOnce(&mut view::Cx) -> V + 'static) -> TestApp {
    TestApp::new(component(move |cx| {
        provide_theme(cx, Theme::dark());
        build(cx)
    }))
}

fn rests(app: &mut TestApp) -> bool {
    app.advance_ms(16);
    app.advance_ms(16);
    let landed = app.frame_snapshot();
    !app.is_animating() && landed == app.advance_ms(2000).frame_snapshot()
}

#[test]
fn without_motion_a_toggle_flips_at_once() {
    let mut app = themed(|cx| toggle(cx.signal(false)).label("Blur"));
    app.set_motion_policy(MotionPolicy::None);
    app.click(role(Role::Switch).name("Blur"));
    assert_eq!(
        app.find(role(Role::Switch).name("Blur")).states.checked,
        Some(true)
    );
    assert!(rests(&mut app));
}

#[test]
fn without_motion_a_select_opens_picks_and_closes_at_once() {
    let mut app = themed(|cx| {
        let options = cx.signal(vec!["Slow".to_owned(), "Fast".to_owned()]);
        select(options, cx.signal(Some(0)))
    });
    app.set_motion_policy(MotionPolicy::None);
    app.click(role(Role::ComboBox));
    assert!(app.exists(role(Role::ListItem).name("Fast")));
    assert!(!app.is_animating());
    app.click(role(Role::ListItem).name("Fast"));
    assert!(!app.exists(role(Role::ListItem).name("Fast")));
    assert_eq!(
        app.find(role(Role::ComboBox)).value.as_deref(),
        Some("Fast")
    );
    assert!(rests(&mut app));
}

#[test]
fn without_motion_a_dialog_still_opens_takes_focus_and_gives_it_back() {
    let mut app = themed(|cx| {
        let open = cx.signal(false);
        vstack((
            button("Remove").on_click(move |cx, _| open.set(cx, true)),
            dialog(open, move || {
                button("Keep").on_click(move |cx, _| open.set(cx, false))
            }),
        ))
    });
    app.set_motion_policy(MotionPolicy::None);
    app.click(role(Role::Button).name("Remove"));
    assert!(!app.is_animating());
    assert!(app.find(role(Role::Button).name("Keep")).states.focused);
    app.press_key("Escape");
    assert!(!app.exists(role(Role::Dialog)));
    assert!(app.find(role(Role::Button).name("Remove")).states.focused);
    assert!(rests(&mut app));
}

#[test]
fn a_search_field_that_widens_on_focus_jumps_to_its_width_without_motion() {
    let widths = |policy| {
        let mut app = themed(|cx| {
            hstack(
                search(cx.signal(String::new()))
                    .stretch()
                    .widens_on_focus(120.0, 320.0),
            )
        });
        app.set_motion_policy(policy);
        app.focus(role(Role::SearchField));
        app.advance_ms(16);
        let early = app.find(role(Role::SearchField)).bounds.size.width;
        app.advance_ms(3000);
        (early, app.find(role(Role::SearchField)).bounds.size.width)
    };
    let (early, settled) = widths(MotionPolicy::None);
    assert_eq!((early, settled), (320.0, 320.0));
    let (early, moved) = widths(MotionPolicy::Standard);
    assert!(early < moved);
    assert_eq!(moved, settled);
}

#[test]
fn a_toast_stays_as_long_without_motion() {
    let mut app = themed(|cx| {
        let toasts = use_toasts(cx);
        toast_host(button("Save").on_click(move |cx, _| toasts.show(cx, "Saved")))
    });
    app.set_motion_policy(MotionPolicy::None);
    app.click(role(Role::Button).name("Save"));
    app.advance_ms(16);
    app.advance_ms(2500);
    assert!(app.exists(role(Role::Group).name("Saved")));
    app.advance_ms(1000);
    assert!(!app.exists(role(Role::Group).name("Saved")));
    assert!(!app.is_animating());
}

#[test]
fn a_spinner_rests_without_motion_and_is_still_announced() {
    let mut app = themed(|_| vstack((spinner().label("Loading"), text("Working"))));
    app.set_motion_policy(MotionPolicy::None);
    assert!(rests(&mut app));
    assert!(app.exists(role(Role::ProgressBar).name("Loading")));
}
