use crowntest::{Role, TestApp, role, text as text_query};
use input::{Key, Keybind, KeyboardEvent, Modifiers, NamedKey, PhysicalKey};
use reactive::Signal;
use view::{AnyView, Listeners, ScrollHandle, Semantic, Styled, View, bind, component, show};
use widgets::{
    ScrollOptions, hstack,
    kit::{DialogOptions, Theme, button, dialog, provide_theme},
    scroll_view, text, vstack,
};
use windowing::WindowEvent;

fn confirm(dismiss_on_scrim: bool) -> TestApp {
    TestApp::new(component(move |cx| {
        provide_theme(cx, Theme::dark());
        let open = cx.signal(false);
        vstack((
            button("Open").on_click(move |cx, _| open.set(cx, true)),
            vstack(
                dialog(open, move || {
                    (
                        text("Delete 3 items?"),
                        button("Cancel").on_click(move |cx, _| open.set(cx, false)),
                        button("Delete"),
                    )
                })
                .dismiss_on_scrim(dismiss_on_scrim),
            )
            .p(40.0),
        ))
        .p(24.0)
        .items_start()
    }))
}

fn opened(dismiss_on_scrim: bool) -> TestApp {
    let mut app = confirm(dismiss_on_scrim);
    app.click(role(Role::Button).name("Open"));
    app.settle();
    app
}

fn focused_name(app: &mut TestApp) -> Option<String> {
    let id = app.ui().focused_semantic_id()?;
    app.ui().semantic_tree().get(id)?.name.clone()
}

#[test]
fn a_closed_dialog_shows_nothing() {
    let mut app = confirm(true);
    assert!(!app.exists(role(Role::Dialog)));
}

#[test]
fn an_open_dialog_centers_its_card_over_a_scrim_covering_the_window() {
    let mut app = opened(true);
    let card = app.find(role(Role::Dialog)).bounds;
    assert!((card.center().x - 400.0).abs() < 0.5, "{card:?}");
    assert!((card.center().y - 300.0).abs() < 0.5, "{card:?}");
    assert_eq!(card.size.width, 320.0);
    let layout = app.layout_snapshot();
    assert!(layout.contains("kit_dialog_sheet @0,0 800x600"), "{layout}");
}

#[test]
fn focus_moves_into_the_card_and_tab_cycles_inside_it() {
    let mut app = opened(true);
    assert_eq!(focused_name(&mut app).as_deref(), Some("Cancel"));
    app.press_key("Tab");
    assert_eq!(focused_name(&mut app).as_deref(), Some("Delete"));
    app.press_key("Tab");
    assert_eq!(focused_name(&mut app).as_deref(), Some("Cancel"));
    app.press_key("Shift+Tab");
    assert_eq!(focused_name(&mut app).as_deref(), Some("Delete"));
}

#[test]
fn escape_closes_the_dialog() {
    let mut app = opened(true);
    app.press_key("Escape").settle();
    assert!(!app.exists(role(Role::Dialog)));
}

#[test]
fn pressing_the_scrim_closes_it_unless_turned_off() {
    let mut app = opened(true);
    app.pointer_down(780.0, 20.0)
        .pointer_up(780.0, 20.0)
        .settle();
    assert!(!app.exists(role(Role::Dialog)));

    let mut kept = opened(false);
    kept.pointer_down(780.0, 20.0)
        .pointer_up(780.0, 20.0)
        .settle();
    assert!(kept.exists(role(Role::Dialog)));
}

#[test]
fn the_scrim_keeps_presses_from_the_content_behind_it() {
    let mut app = opened(false);
    let open = app.find(role(Role::Button).name("Open")).bounds.center();
    app.pointer_down(open.x, open.y).pointer_up(open.x, open.y);
    assert!(app.exists(text_query("Delete 3 items?")));
    assert_eq!(focused_name(&mut app).as_deref(), Some("Cancel"));
}

#[test]
fn a_button_inside_can_close_it() {
    let mut app = opened(true);
    app.click(role(Role::Button).name("Cancel")).settle();
    assert!(!app.exists(role(Role::Dialog)));
}

/// A page that scrolls and counts clicks, with a dialog mounted inside it.
fn page_with_dialog(content: impl Fn(Signal<bool>) -> AnyView + Clone + 'static) -> TestApp {
    TestApp::new(component(move |cx| {
        provide_theme(cx, Theme::dark());
        let open = cx.signal(false);
        let clicks = cx.signal(0);
        let scroll = ScrollHandle::new(cx);
        let page = vstack((
            button("Open").on_click(move |cx, event| {
                open.set(cx, true);
                event.stop_propagation();
            }),
            text(bind(move |runtime| {
                format!("Clicks {}", clicks.get(runtime))
            })),
            text(bind(move |runtime| {
                format!("Scrolled {}", scroll.offset().get(runtime).y)
            })),
            dialog(open, move || content(open)),
            vstack(()).h(2000.0),
        ))
        .items_start()
        .p(24.0)
        .role(Role::List)
        .on_click(move |cx, _| clicks.update(cx, |clicks| *clicks += 1));
        scroll_view(page).scroll_handle(scroll).flex_1()
    }))
}

fn opened_on_page(content: impl Fn(Signal<bool>) -> AnyView + Clone + 'static) -> TestApp {
    let mut app = page_with_dialog(content);
    app.click(role(Role::Button).name("Open")).settle();
    app
}

fn two_buttons(open: Signal<bool>) -> AnyView {
    hstack((
        button("Cancel").on_click(move |cx, _| open.set(cx, false)),
        button("Delete"),
    ))
    .boxed()
}

#[test]
fn closing_the_dialog_gives_focus_back_to_what_opened_it() {
    let mut app = page_with_dialog(two_buttons);
    app.focus(role(Role::Button).name("Open"));
    app.press_key("Enter").settle();
    assert_eq!(focused_name(&mut app).as_deref(), Some("Cancel"));
    app.press_key("Escape").settle();
    assert_eq!(focused_name(&mut app).as_deref(), Some("Open"));
}

#[test]
fn the_page_behind_an_open_dialog_neither_scrolls_nor_gets_clicked() {
    let mut app = opened_on_page(two_buttons);
    app.scroll(role(Role::Button).name("Delete"), 200.0)
        .click(role(Role::Button).name("Delete"))
        .settle();
    assert!(app.exists(role(Role::Text).name("Clicks 0")));
    assert!(app.exists(role(Role::Text).name("Scrolled 0")));
}

#[test]
fn tab_in_an_open_dialog_does_not_scroll_the_pane_it_was_opened_from() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let open = cx.signal(true);
        let scroll = ScrollHandle::new(cx);
        let pane = vstack((
            text(bind(move |runtime| {
                format!("Scrolled {}", scroll.offset().get(runtime).y)
            })),
            dialog(open, move || two_buttons(open)),
            vstack(()).h(2000.0),
        ));
        vstack(scroll_view(pane).scroll_handle(scroll).h(100.0))
    }));
    app.settle();
    app.press_key("Tab").settle();
    assert_eq!(focused_name(&mut app).as_deref(), Some("Delete"));
    assert!(app.exists(role(Role::Text).name("Scrolled 0")));
}

#[test]
fn a_dialog_taller_than_the_window_scrolls_to_its_buttons() {
    let mut app = opened_on_page(|open| {
        vstack((text("Terms"), vstack(()).h(900.0), two_buttons(open))).boxed()
    });
    let title = app.find(role(Role::Text).name("Terms")).bounds;
    assert!(title.min_y() >= 0.0, "{title:?}");
    assert_eq!(focused_name(&mut app).as_deref(), Some("Cancel"));
    app.scroll(role(Role::Dialog), 2000.0).settle();
    let button = app.find(role(Role::Button).name("Delete")).bounds;
    assert!(button.max_y() <= 600.0, "{button:?}");
}

#[test]
fn tab_follows_a_control_that_appeared_after_the_dialog_opened() {
    let mut app = opened_on_page(|open| {
        component(move |cx| {
            let extra = cx.signal(false);
            hstack((
                button("Add").on_click(move |cx, _| extra.set(cx, true)),
                show(extra, || button("Extra"), || vstack(())),
                two_buttons(open),
            ))
        })
        .boxed()
    });
    app.press_key("Enter").settle();
    let mut visited = Vec::new();
    for _ in 0..4 {
        app.press_key("Tab");
        visited.extend(focused_name(&mut app));
    }
    assert_eq!(visited, ["Extra", "Cancel", "Delete", "Add"]);
}

#[test]
fn a_dialog_over_a_dialog_takes_escape_first() {
    let mut app = opened_on_page(|open| {
        component(move |cx| {
            let sure = cx.signal(false);
            vstack((
                button("Delete").on_click(move |cx, _| sure.set(cx, true)),
                dialog(sure, || button("Really delete")),
                button("Cancel").on_click(move |cx, _| open.set(cx, false)),
            ))
        })
        .boxed()
    });
    app.press_key("Enter").settle();
    assert_eq!(focused_name(&mut app).as_deref(), Some("Really delete"));
    app.press_key("Escape").settle();
    assert_eq!(app.count(role(Role::Dialog)), 1);
    assert_eq!(focused_name(&mut app).as_deref(), Some("Delete"));
    app.press_key("Escape").settle();
    assert_eq!(app.count(role(Role::Dialog)), 0);
}

#[test]
fn the_dialog_keeps_the_keyboard_after_the_window_lost_focus() {
    let mut app = opened_on_page(two_buttons);
    app.deliver(WindowEvent::Focused(false))
        .deliver(WindowEvent::Focused(true));
    let press = |app: &mut TestApp, key| {
        app.deliver(WindowEvent::KeyDown(KeyboardEvent {
            key: Key::Named(key),
            code: PhysicalKey(0),
            text: None,
            repeat: false,
            modifiers: Modifiers::NONE,
        }));
    };
    assert_eq!(focused_name(&mut app).as_deref(), Some("Cancel"));
    press(&mut app, NamedKey::Tab);
    assert_eq!(focused_name(&mut app).as_deref(), Some("Delete"));
    app.deliver(WindowEvent::Focused(false));
    press(&mut app, NamedKey::Escape);
    app.settle();
    assert!(!app.exists(role(Role::Dialog)));
}

#[test]
fn a_shortcut_behind_an_open_dialog_does_not_fire() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let open = cx.signal(false);
        let saved = cx.signal(0);
        vstack((
            button("Save")
                .shortcut(Keybind {
                    key: Key::Character('s'),
                    modifiers: Modifiers {
                        ctrl_key: true,
                        ..Modifiers::NONE
                    },
                })
                .on_click(move |cx, _| saved.update(cx, |saved| *saved += 1)),
            button("Open").on_click(move |cx, _| open.set(cx, true)),
            text(bind(move |runtime| format!("Saved {}", saved.get(runtime)))),
            dialog(open, move || two_buttons(open)),
        ))
    }));
    app.click(role(Role::Button).name("Open")).settle();
    app.press_key("Ctrl+S");
    assert!(app.exists(text_query("Saved 0")));
    app.press_key("Escape").settle();
    app.press_key("Ctrl+S");
    assert!(app.exists(text_query("Saved 1")));
}

#[test]
fn the_dialog_stays_centered_when_the_window_grows() {
    let mut app = TestApp::new(component(|cx| {
        provide_theme(cx, Theme::dark());
        let open = cx.signal(true);
        vstack(vstack(dialog(open, move || two_buttons(open))))
            .items_center()
            .justify_center()
            .flex_1()
    }));
    app.settle();
    app.resize(1200, 900).settle();
    let center = app.find(role(Role::Dialog)).bounds.center();
    assert_eq!((center.x.round(), center.y.round()), (600.0, 450.0));
}
