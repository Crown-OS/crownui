use crowntest::{Role, TestApp, role, text as text_query};
use input::{Key, KeyboardEvent, Modifiers, PhysicalKey, TextInputEvent};
use view::{Listeners, ScrollHandle, bind, component};
use widgets::{ScrollOptions, button, text, text_area, vstack};
use windowing::{HostPlatform, WindowEvent};

/// Padding of the area, width of a recorded character and height of a line.
const PADDING: f32 = 8.0;
const CHARACTER: f32 = 14.0 * 0.6;
const LINE: f32 = 20.0;

fn app(initial: &'static str) -> TestApp {
    TestApp::new(component(move |cx| {
        let value = cx.signal(initial.to_owned());
        vstack((
            text_area(value, "Notes"),
            text(bind(move |runtime| {
                format!("value=[{}]", value.get(runtime))
            })),
            button("Elsewhere"),
        ))
    }))
}

fn focused(initial: &'static str) -> TestApp {
    let mut app = app(initial);
    app.focus(role(Role::TextField));
    app
}

fn echoed(app: &mut TestApp) -> String {
    app.text_of(text_query("value=["))
}

fn click(app: &mut TestApp, column: f32, line: f32) {
    let (x, y) = (PADDING + column * CHARACTER, PADDING + (line + 0.5) * LINE);
    app.pointer_down(x, y);
    app.pointer_up(x, y);
}

fn preedit(app: &mut TestApp, text: &str) {
    app.deliver(WindowEvent::TextInput(TextInputEvent::Preedit {
        text: text.into(),
        cursor: Some((text.len(), text.len())),
    }));
}

fn commit(app: &mut TestApp, text: &str) {
    app.deliver(WindowEvent::TextInput(TextInputEvent::Commit(text.into())));
}

#[test]
fn alt_graph_types_printable_text_instead_of_a_clipboard_command() {
    let mut app = TestApp::new(component(|cx| {
        cx.provide(HostPlatform::Windows);
        text_area(cx.signal("ab".into()), "")
    }));
    app.focus(role(Role::TextField))
        .press_key("Shift+ArrowLeft");
    app.deliver(WindowEvent::KeyDown(KeyboardEvent {
        key: Key::Character('x'),
        code: PhysicalKey(0),
        text: Some("ź".into()),
        repeat: false,
        modifiers: Modifiers {
            ctrl_key: true,
            alt_key: true,
            ..Modifiers::NONE
        },
    }));
    assert_eq!(app.find(role(Role::TextField)).value.as_deref(), Some("aź"));
}

#[test]
fn mac_command_moves_and_deletes_to_the_edge_of_the_current_line() {
    let mut app = TestApp::new(component(|cx| {
        cx.provide(HostPlatform::Mac);
        text_area(cx.signal("first\none two".into()), "")
    }));
    app.focus(role(Role::TextField))
        .press_key("Ctrl+a")
        .type_text("!")
        .press_key("Meta+ArrowLeft")
        .type_text(">");
    assert_eq!(
        app.find(role(Role::TextField)).value.as_deref(),
        Some("first\n>one two!")
    );
    app.press_key("Meta+ArrowRight")
        .press_key("Alt+ArrowLeft")
        .press_key("Meta+Backspace");
    assert_eq!(
        app.find(role(Role::TextField)).value.as_deref(),
        Some("first\ntwo!")
    );
}

#[test]
fn enter_breaks_the_line_and_backspace_joins_it_again() {
    let mut app = focused("ab");
    app.press_key("ArrowLeft");
    app.press_key("Enter");
    assert_eq!(echoed(&mut app), "value=[a\nb]");
    app.press_key("Backspace");
    assert_eq!(echoed(&mut app), "value=[ab]");
}

#[test]
fn pasted_text_keeps_its_line_breaks() {
    let mut app = focused("");
    app.deliver(WindowEvent::ClipboardText("a\r\nb\u{7}".into()));
    assert_eq!(echoed(&mut app), "value=[a\nb]");
}

#[test]
fn arrows_move_between_lines_and_keep_the_column() {
    let mut app = focused("abcd\ne\nfghi");
    app.press_key("ArrowUp");
    app.press_key("ArrowUp");
    app.type_text("|");
    assert_eq!(echoed(&mut app), "value=[abcd|\ne\nfghi]");
}

#[test]
fn home_and_end_stay_on_the_line_unless_control_is_held() {
    let mut app = focused("ab\ncd");
    app.press_key("Home");
    app.type_text("1");
    app.press_key("Ctrl+Home");
    app.type_text("2");
    app.press_key("End");
    app.type_text("3");
    assert_eq!(echoed(&mut app), "value=[2ab3\n1cd]");
}

#[test]
fn shift_up_selects_across_lines_and_copies_the_break() {
    let mut app = focused("ab\ncd");
    app.press_key("Shift+ArrowUp");
    app.press_key("Ctrl+X");
    assert_eq!(echoed(&mut app), "value=[ab]");
}

#[test]
fn a_composition_shows_without_changing_the_value_until_committed() {
    let mut app = focused("ab");
    preedit(&mut app, "にほ");
    assert_eq!(echoed(&mut app), "value=[ab]");
    assert!(app.frame_snapshot().contains("にほ"));
    preedit(&mut app, "");
    commit(&mut app, "日本");
    assert_eq!(echoed(&mut app), "value=[ab日本]");
    assert!(!app.frame_snapshot().contains("にほ"));
}

#[test]
fn losing_focus_drops_an_unfinished_composition() {
    let mut app = focused("ab");
    preedit(&mut app, "ni");
    app.focus(role(Role::Button));
    assert!(!app.frame_snapshot().contains("text \"ni\""));
    assert_eq!(echoed(&mut app), "value=[ab]");
}

#[test]
fn clicking_focuses_the_field_and_places_the_caret_on_that_line() {
    let mut app = app("abc\ndef");
    click(&mut app, 1.0, 1.0);
    assert!(app.find(role(Role::TextField)).states.focused);
    commit(&mut app, "|");
    assert_eq!(echoed(&mut app), "value=[abc\nd|ef]");
}

#[test]
fn a_double_click_selects_a_word() {
    let mut app = app("one two\nthree");
    click(&mut app, 5.0, 0.0);
    click(&mut app, 5.0, 0.0);
    commit(&mut app, "2");
    assert_eq!(echoed(&mut app), "value=[one 2\nthree]");
}

#[test]
fn dragging_selects_across_lines() {
    let mut app = app("abc\ndef");
    app.pointer_down(PADDING + CHARACTER, PADDING + 0.5 * LINE);
    app.pointer_move(PADDING + 2.0 * CHARACTER, PADDING + 0.5 * LINE);
    app.pointer_move(PADDING + 2.0 * CHARACTER, PADDING + 1.5 * LINE);
    app.pointer_up(PADDING + 2.0 * CHARACTER, PADDING + 1.5 * LINE);
    commit(&mut app, "-");
    assert_eq!(echoed(&mut app), "value=[a-f]");
}

#[test]
fn control_enter_submits_and_typing_reports_input() {
    let mut app = TestApp::new(component(|cx| {
        let value = cx.signal(String::new());
        let log = cx.signal(String::new());
        vstack((
            text_area(value, "")
                .on_input(move |cx, event| log.set(cx, format!("input {}", event.value)))
                .on_submit(move |cx, event| log.set(cx, format!("submit {}", event.value))),
            text(bind(move |runtime| format!("log=[{}]", log.get(runtime)))),
        ))
    }));
    app.focus(role(Role::TextField));
    app.type_text("a");
    assert_eq!(app.text_of(text_query("log=[")), "log=[input a]");
    app.press_key("Ctrl+Enter");
    assert_eq!(app.text_of(text_query("log=[")), "log=[submit a]");
}

#[test]
fn the_area_scrolls_to_keep_the_caret_in_view() {
    let mut app = TestApp::new(component(|cx| {
        let value = cx.signal(String::new());
        let handle = ScrollHandle::new(cx);
        vstack((
            text_area(value, "").scroll_handle(handle),
            text(bind(move |runtime| {
                format!("scrolled={}", handle.offset().get(runtime).y > 0.0)
            })),
        ))
    }));
    app.focus(role(Role::TextField));
    app.type_text("1\n2\n3\n4\n5\n6\n7\n8\n9");
    app.settle();
    assert_eq!(app.text_of(text_query("scrolled=")), "scrolled=true");
    app.press_key("Ctrl+Home");
    app.settle();
    assert_eq!(app.text_of(text_query("scrolled=")), "scrolled=false");
}

#[test]
fn plain_enter_can_submit_without_interfering_with_composition() {
    let mut app = TestApp::new(component(|cx| {
        let value = cx.signal(String::new());
        let submitted = cx.signal(String::new());
        vstack((
            text_area(value, "")
                .configure(|kind| kind.submit_on_enter(true))
                .on_submit(move |cx, event| submitted.set(cx, event.value.clone())),
            text(bind(move |runtime| {
                format!("sent=[{}]", submitted.get(runtime))
            })),
        ))
    }));
    app.focus(role(Role::TextField));
    app.type_text("a");
    app.press_key("Shift+Enter");
    preedit(&mut app, "文");
    app.press_key("Enter");
    assert_eq!(app.text_of(text_query("sent=[")), "sent=[]");
    commit(&mut app, "文");
    app.press_key("Enter");
    assert_eq!(app.text_of(text_query("sent=[")), "sent=[a\n文]");
}

#[test]
fn menu_commands_and_custom_breaks_share_the_live_selection() {
    let mut app = TestApp::new(component(|cx| {
        let value = cx.signal("xy".to_owned());
        let handle = widgets::TextAreaHandle::new(cx);
        vstack((
            text_area(value, "Notes").configure(move |kind| {
                kind.handle(handle);
                kind.line_break(|_, caret| Some((caret, "\n- ".to_owned())));
            }),
            button("All").on_click(move |cx, _| handle.select_all(cx)),
            button("Cut").on_click(move |cx, _| handle.cut(cx)),
            text(bind(move |rt| format!("value=[{}]", value.get(rt)))),
        ))
    }));
    app.focus(role(Role::TextField));
    app.press_key("ArrowLeft");
    app.press_key("Shift+Enter");
    assert_eq!(echoed(&mut app), "value=[x\n- y]");
    app.click(role(Role::Button).name("All"));
    app.click(role(Role::Button).name("Cut"));
    assert_eq!(echoed(&mut app), "value=[]");
}
