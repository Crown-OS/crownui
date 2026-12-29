use crowntest::{Role, TestApp, role};
use semantics::{SemanticId, UiAction};
use view::{ActionError, Listeners, bind, component};
use widgets::{text, vstack};

#[test]
fn a_shortcut_works_while_nothing_has_focus() {
    let mut app = TestApp::new(component(|cx| {
        let pressed = cx.signal(false);
        vstack(text(bind(move |runtime| {
            format!("pressed: {}", pressed.get(runtime))
        })))
        .on_key_down(move |cx, _| pressed.set(cx, true))
    }));
    app.press_key("Ctrl+S");
    assert_eq!(app.text_of(role(Role::Text)), "pressed: true");
}

#[test]
fn a_click_on_the_window_reaches_the_root_view() -> Result<(), ActionError> {
    let mut app = TestApp::new(component(|cx| {
        let clicked = cx.signal(false);
        vstack(text(bind(move |runtime| {
            format!("clicked: {}", clicked.get(runtime))
        })))
        .on_click(move |cx, _| clicked.set(cx, true))
    }));
    let window = app.find(role(Role::Window)).id;
    app.ui().perform(window, &UiAction::Click)?;
    app.settle();
    assert_eq!(app.text_of(role(Role::Button)), "clicked: true");
    Ok(())
}

#[test]
fn an_unknown_id_is_refused() {
    let mut app = TestApp::new(text("Hello"));
    let refused = app.ui().perform(SemanticId(7), &UiAction::Hover);
    assert_eq!(
        refused.map_err(|error| error.to_string()),
        Err("CUI0103: no node with semantic id 7".to_owned())
    );
}
