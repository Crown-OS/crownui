use crowntest::{Role, TestApp, role};
use view::{Listeners, Styled};
use widgets::{button, hstack, text, vstack};

fn settings(advanced: impl view::View) -> TestApp {
    TestApp::new(vstack((
        button("Save").on_click(|_, _| {}),
        advanced,
        button("Close").on_click(|_, _| {}),
    )))
}

fn tab(app: &mut TestApp) -> Option<String> {
    app.press_key("Tab");
    let focused = app.ui().focused_semantic_id()?;
    app.ui().semantic_tree().get(focused)?.name.clone()
}

fn assert_only_shown_controls(mut app: TestApp) {
    app.focus(role(Role::Button).name("Save"));
    assert_eq!(tab(&mut app).as_deref(), Some("Close"));
    assert_eq!(tab(&mut app).as_deref(), Some("Save"));
    assert_eq!(app.count(role(Role::Button)), 2);
}

#[test]
fn hidden_text_is_not_part_of_a_name() {
    let mut app =
        TestApp::new(hstack((text("Send"), text("Sending").hidden(true))).on_click(|_, _| {}));
    assert!(app.exists(role(Role::Button).name("Send")));
}

fn reset() -> impl view::View {
    vstack(button("Reset").on_click(|_, _| {}))
}

#[test]
fn controls_inside_a_hidden_parent_are_not_reachable() {
    assert_only_shown_controls(settings(vstack(reset()).hidden(true)));
}

#[test]
fn controls_inside_a_parent_that_displays_nothing_are_not_reachable() {
    assert_only_shown_controls(settings(vstack(reset()).display_none()));
}
