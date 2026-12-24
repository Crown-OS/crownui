use crowntest::{Role, TestApp, role, text as text_query};
use geometry::Point;
use view::{Listeners, Styled, bind, component};
use widgets::{
    kit::{Theme, button, context_menu_at, menu_item, provide_theme},
    text, vstack,
};

fn files(at: Point) -> TestApp {
    TestApp::new(component(move |cx| {
        provide_theme(cx, Theme::dark());
        let position = cx.signal(None);
        let picked = cx.signal(String::from("none"));
        vstack((
            button("Open menu").on_click(move |cx, _| position.set(cx, Some(at))),
            text(bind(move |rt| format!("picked {}", picked.get(rt)))),
            vstack(context_menu_at(position, move || {
                (
                    menu_item("Rename").on_click(move |cx, _| picked.set(cx, "rename".into())),
                    menu_item("Move to Trash"),
                )
            }))
            .p(32.0),
        ))
        .p(24.0)
        .items_start()
    }))
}

fn opened(at: Point) -> TestApp {
    let mut app = files(at);
    app.click(role(Role::Button).name("Open menu"));
    app.settle();
    app
}

#[test]
fn the_menu_opens_right_of_and_below_the_pointer() {
    let mut app = opened(Point::new(300.0, 200.0));
    let menu = app.find(role(Role::Menu)).bounds;
    assert_eq!(menu.origin, Point::new(300.0, 200.0));
    assert!(menu.size.width >= 180.0, "{menu:?}");
}

#[test]
fn near_the_window_corner_the_menu_flips_left_and_up() {
    let mut app = opened(Point::new(700.0, 560.0));
    let menu = app.find(role(Role::Menu)).bounds;
    assert_eq!(menu.max_x(), 700.0, "{menu:?}");
    assert_eq!(menu.max_y(), 560.0, "{menu:?}");
}

#[test]
fn a_menu_longer_than_the_window_fills_it_and_scrolls() {
    let mut app = TestApp::with_size(
        component(|cx| {
            provide_theme(cx, Theme::dark());
            let position = cx.signal(Some(Point::new(40.0, 40.0)));
            vstack(context_menu_at(position, || {
                (0..40)
                    .map(|index| menu_item(format!("App {index}")))
                    .collect::<Vec<_>>()
            }))
        }),
        400.0,
        300.0,
    );
    app.settle();
    let menu = app.find(role(Role::Menu)).bounds;
    assert_eq!((menu.min_y(), menu.max_y()), (0.0, 300.0));
    app.scroll(role(Role::MenuItem).name("App 2"), 5000.0);
    app.settle();
    let last = app.find(role(Role::MenuItem).name("App 39")).bounds;
    assert!(menu.contains(last.center()), "{last:?}");
}

#[test]
fn picking_a_row_runs_it_and_closes_the_menu() {
    let mut app = opened(Point::new(300.0, 200.0));
    app.click(role(Role::MenuItem).name("Rename")).settle();
    assert!(app.exists(text_query("picked rename")));
    assert!(!app.exists(role(Role::Menu)));
}

#[test]
fn escape_closes_the_menu() {
    let mut app = opened(Point::new(300.0, 200.0));
    app.press_key("Escape").settle();
    assert!(!app.exists(role(Role::Menu)));
}

#[test]
fn the_menu_fades_out_instead_of_vanishing_in_one_frame() {
    let mut app = opened(Point::new(300.0, 200.0));
    app.press_key("Escape").advance_ms(40);
    assert!(app.is_animating(), "the menu left in a single frame");
    app.settle();
    assert!(!app.exists(role(Role::Menu)));
}

#[test]
fn a_press_outside_closes_the_menu_without_reaching_what_is_under_it() {
    let mut app = opened(Point::new(300.0, 200.0));
    let open = app
        .find(role(Role::Button).name("Open menu"))
        .bounds
        .center();
    app.pointer_down(open.x, open.y)
        .pointer_up(open.x, open.y)
        .settle();
    assert!(!app.exists(role(Role::Menu)));
    let inside = Point::new(310.0, 215.0);
    let mut kept = opened(Point::new(300.0, 200.0));
    kept.pointer_down(inside.x, inside.y).settle();
    assert!(kept.exists(role(Role::Menu)));
}

fn focused_name(app: &mut TestApp) -> Option<String> {
    let id = app.ui().focused_semantic_id()?;
    app.ui().semantic_tree().get(id)?.name.clone()
}

fn opened_from_the_keyboard() -> TestApp {
    let mut app = files(Point::new(300.0, 200.0));
    app.focus(role(Role::Button).name("Open menu"));
    app.press_key("Enter").settle();
    app
}

#[test]
fn the_arrow_keys_reach_a_row_and_enter_runs_it() {
    let mut app = opened_from_the_keyboard();
    let resting = app.frame_snapshot();
    app.press_key("ArrowDown").settle();
    assert_eq!(focused_name(&mut app).as_deref(), Some("Rename"));
    assert_ne!(app.frame_snapshot(), resting, "the row lights up");
    app.press_key("Enter").settle();
    assert!(app.exists(text_query("picked rename")));
    assert!(!app.exists(role(Role::Menu)));
}

#[test]
fn tab_stays_inside_the_menu_and_closing_it_returns_focus() {
    let mut app = opened_from_the_keyboard();
    app.press_key("Tab");
    app.press_key("Tab").settle();
    assert_eq!(focused_name(&mut app).as_deref(), Some("Rename"));
    app.press_key("Escape").settle();
    assert_eq!(focused_name(&mut app).as_deref(), Some("Open menu"));
}
