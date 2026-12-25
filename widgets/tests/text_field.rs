use crowntest::{Role, TestApp, role, text as text_query};
use view::{ClipboardRequest, bind, component};
use widgets::{text, text_field, vstack};
use windowing::WindowEvent;

const FAMILY: &str = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";

fn focused(initial: String) -> TestApp {
    let mut app = TestApp::new(component(move |cx| {
        let value = cx.signal(initial);
        vstack((
            text_field(value, ""),
            text(bind(move |runtime| {
                format!("value=[{}]", value.get(runtime))
            })),
        ))
    }));
    app.focus(role(Role::TextField));
    app
}

fn echoed(app: &mut TestApp) -> String {
    app.text_of(text_query("value=["))
}

#[test]
fn backspace_removes_a_whole_cluster() {
    let mut app = focused(format!("a{FAMILY}"));
    app.press_key("Backspace");
    assert_eq!(echoed(&mut app), "value=[a]");
}

#[test]
fn arrows_step_over_a_whole_cluster() {
    let mut app = focused(FAMILY.to_owned());
    app.press_key("ArrowLeft");
    app.type_text("x");
    assert_eq!(echoed(&mut app), format!("value=[x{FAMILY}]"));
}

#[test]
fn pasted_line_breaks_are_dropped() {
    let mut app = focused(String::new());
    app.deliver(WindowEvent::ClipboardText("a\nb".into()));
    assert_eq!(echoed(&mut app), "value=[ab]");
}

#[test]
fn copying_or_cutting_an_empty_field_leaves_the_clipboard_alone() {
    for shortcut in ["Ctrl+C", "Ctrl+X"] {
        let mut app = focused(String::new());
        app.press_key(shortcut);
        assert_eq!(app.ui().take_clipboard_requests(), [], "{shortcut}");
    }
}

#[test]
fn copy_and_cut_take_the_whole_value() {
    let mut app = focused("hello".to_owned());
    app.press_key("Ctrl+C");
    assert_eq!(echoed(&mut app), "value=[hello]");
    app.press_key("Ctrl+X");
    assert_eq!(echoed(&mut app), "value=[]");
    let copied = ClipboardRequest::Copy("hello".to_owned());
    assert_eq!(app.ui().take_clipboard_requests(), [copied.clone(), copied]);
}
