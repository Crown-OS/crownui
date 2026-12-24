use crowntest::{Role, TestApp, role};
use view::{Listeners, bind, component};
use widgets::{button, text, toggle, vstack};

#[test]
fn controls_inside_a_container_with_a_context_menu_stay_reachable() {
    let mut app = TestApp::new(component(|cx| {
        let opened = cx.signal(false);
        let muted = cx.signal(false);
        vstack((
            button("Open").on_click(move |cx, _| opened.set(cx, true)),
            vstack(toggle(muted)),
            text(bind(move |runtime| {
                format!("opened: {}", opened.get(runtime))
            })),
        ))
        .on_context_menu(|_, _| {})
    }));
    assert!(app.exists(role(Role::Switch)));
    app.click(role(Role::Button).name("Open"));
    assert_eq!(app.text_of(role(Role::Text)), "opened: true");
}

#[test]
fn a_clickable_container_without_controls_is_one_button() {
    let mut app = TestApp::new(vstack((text("Wi-Fi"), text("Connected"))).on_click(|_, _| {}));
    assert!(app.exists(role(Role::Button).name("Wi-Fi Connected")));
    assert!(!app.exists(role(Role::Text)));
}
