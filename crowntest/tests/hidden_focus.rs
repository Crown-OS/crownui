use crowntest::{Role, TestApp, role, text as text_query};
use input::{Key, KeyboardEvent, Modifiers, NamedKey, PhysicalKey, TextInputEvent};
use view::{Listeners, Styled, bind, component};
use widgets::{
    button,
    kit::{Theme, button as kit_button, dialog as kit_dialog, provide_theme},
    text, text_field, vstack,
};
use windowing::WindowEvent;

fn press(app: &mut TestApp, key: NamedKey) {
    app.deliver(WindowEvent::KeyDown(KeyboardEvent {
        key: Key::Named(key),
        code: PhysicalKey(0),
        text: None,
        repeat: false,
        modifiers: Modifiers::NONE,
    }));
}

/// A dialog that hides itself when its button is pressed and comes back on Escape.
fn dialog() -> TestApp {
    TestApp::new(component(|cx| {
        let hidden = cx.signal(false);
        let deleted = cx.signal(0);
        vstack((
            vstack(button("Delete").on_click(move |cx, _| {
                deleted.update(cx, |count| *count += 1);
                hidden.set(cx, true);
            }))
            .hidden(hidden),
            text(bind(move |runtime| {
                format!("deleted {}", deleted.get(runtime))
            })),
        ))
        .on_key_down(move |cx, event| {
            if event.detail().key == Key::Named(NamedKey::Escape) {
                hidden.set(cx, false);
            }
        })
    }))
}

#[test]
fn enter_does_not_press_a_button_that_was_hidden_since() {
    let mut app = dialog();
    app.focus(role(Role::Button).name("Delete"));
    press(&mut app, NamedKey::Enter);
    press(&mut app, NamedKey::Enter);
    assert_eq!(app.text_of(text_query("deleted")), "deleted 1");
}

#[test]
fn focus_works_again_once_the_button_is_shown_again() {
    let mut app = dialog();
    app.focus(role(Role::Button).name("Delete"));
    press(&mut app, NamedKey::Enter);
    press(&mut app, NamedKey::Escape);
    press(&mut app, NamedKey::Enter);
    assert_eq!(app.text_of(text_query("deleted")), "deleted 2");
}

#[test]
fn a_field_that_was_hidden_since_takes_no_text() {
    let mut app = TestApp::new(component(|cx| {
        let value = cx.signal(String::new());
        vstack((
            text_field(value, "Name").hidden(bind(move |runtime| !value.get(runtime).is_empty())),
            text(bind(move |runtime| format!("name {}", value.get(runtime)))),
        ))
    }));
    app.focus(role(Role::TextField));
    for typed in ["a", "b"] {
        app.deliver(WindowEvent::TextInput(TextInputEvent::Commit(typed.into())));
    }
    assert_eq!(app.text_of(text_query("name")), "name a");
}

#[test]
fn keys_leave_a_dialog_that_was_hidden_with_the_content_around_it() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let open = cx.signal(true);
        let hidden = cx.signal(false);
        let deleted = cx.signal(0);
        vstack((
            vstack(kit_dialog(open, move || {
                kit_button("Delete").on_click(move |cx, _| {
                    deleted.update(cx, |count| *count += 1);
                    hidden.set(cx, true);
                })
            }))
            .hidden(hidden),
            text(bind(move |runtime| {
                format!("deleted {}", deleted.get(runtime))
            })),
        ))
        .on_key_down(move |cx, event| {
            if event.detail().key == Key::Named(NamedKey::Escape) {
                hidden.set(cx, false);
            }
        })
    }));
    app.settle();
    press(&mut app, NamedKey::Enter);
    press(&mut app, NamedKey::Enter);
    assert_eq!(app.text_of(text_query("deleted")), "deleted 1");

    press(&mut app, NamedKey::Escape);
    press(&mut app, NamedKey::Enter);
    assert_eq!(app.text_of(text_query("deleted")), "deleted 2");
}
