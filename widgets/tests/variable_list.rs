use crowntest::{Role, TestApp, name as text_query, role};
use view::{Listeners, ScrollHandle, Styled, View, bind, component, keyed};
use widgets::{ScrollOptions, button, hstack, text, variable_list, vstack};

/// The list starts below the 40px row of buttons.
const LIST_TOP: f32 = 40.0;

#[derive(Clone, PartialEq)]
struct Entry {
    id: u64,
    height: f32,
}

/// Rows 0, 1 and 2 are 20, 35 and 50 tall, and so on in turn.
fn entry(id: u64) -> Entry {
    Entry {
        id,
        height: 20.0 + (id % 3) as f32 * 15.0,
    }
}

fn feed(count: u64) -> impl View {
    component(move |cx| {
        let entries = cx.signal((0..count).map(entry).collect::<Vec<_>>());
        let handle = ScrollHandle::new(cx);
        let rows = variable_list(
            entries,
            |entry: &Entry| entry.id,
            30.0,
            |_, entry| {
                keyed(
                    move |rt| entry.with(rt, |entry| (entry.id, entry.height.to_bits())),
                    |_, (id, height)| text(format!("row {id}")).h(f32::from_bits(height)),
                )
            },
        )
        .scroll_handle(handle)
        .flex_1();
        let controls = hstack((
            button("prepend").on_click(move |cx, _| {
                entries.update(cx, |entries| {
                    entries.splice(0..0, (1000..1050).map(entry));
                });
            }),
            button("grow").on_click(move |cx, _| {
                entries.update(cx, |entries| {
                    for entry in entries.iter_mut().filter(|entry| entry.id == 8) {
                        entry.height += 100.0;
                    }
                });
            }),
            button("remove").on_click(move |cx, _| {
                entries.update(cx, |entries| entries.retain(|entry| entry.id != 10));
            }),
        ))
        .h(LIST_TOP);
        vstack((controls, rows)).h_full()
    })
}

fn top_of(app: &mut TestApp, label: &str) -> f32 {
    app.find(text_query(label)).bounds.origin.y
}

fn assert_near(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() < 0.01,
        "expected {expected}, got {actual}"
    );
}

/// A feed scrolled 5px into row 10, which starts 335px down the list.
fn scrolled_feed() -> TestApp {
    let mut app = TestApp::with_size(feed(1000), 400.0, 340.0);
    app.settle();
    app.scroll(text_query("row 0"), 340.0);
    app.settle();
    assert_near(top_of(&mut app, "row 10"), LIST_TOP - 5.0);
    app
}

#[test]
fn only_the_rows_in_view_are_mounted_and_stacked_by_their_own_heights() {
    let mut app = TestApp::with_size(feed(10_000), 400.0, 340.0);
    app.settle();
    assert_near(top_of(&mut app, "row 0"), LIST_TOP);
    assert_near(top_of(&mut app, "row 1"), LIST_TOP + 20.0);
    assert_near(top_of(&mut app, "row 2"), LIST_TOP + 55.0);
    assert_near(top_of(&mut app, "row 3"), LIST_TOP + 105.0);
    assert!(app.count(role(Role::Text)) < 20);
}

#[test]
fn prepending_items_keeps_the_top_row_where_it_is() {
    let mut app = scrolled_feed();
    app.click(role(Role::Button).name("prepend"));
    app.settle();
    assert_near(top_of(&mut app, "row 10"), LIST_TOP - 5.0);
}

#[test]
fn prepending_at_the_very_top_keeps_the_first_row_in_place() {
    let mut app = TestApp::with_size(feed(100), 400.0, 340.0);
    app.settle();
    app.click(role(Role::Button).name("prepend"));
    app.settle();
    assert_near(top_of(&mut app, "row 0"), LIST_TOP);
}

#[test]
fn a_row_growing_above_the_viewport_does_not_move_what_is_in_view() {
    let mut app = scrolled_feed();
    app.click(role(Role::Button).name("grow"));
    app.settle();
    assert_near(top_of(&mut app, "row 10"), LIST_TOP - 5.0);
    assert_near(top_of(&mut app, "row 8"), LIST_TOP - 5.0 - 20.0 - 150.0);
}

#[test]
fn removing_the_top_row_puts_the_next_one_at_the_top() {
    let mut app = scrolled_feed();
    app.click(role(Role::Button).name("remove"));
    app.settle();
    assert_near(top_of(&mut app, "row 11"), LIST_TOP);
    assert!(!app.exists(text_query("row 10")));
}

fn paragraph(id: u64) -> String {
    format!("paragraph {id}{}", " lorem ipsum dolor sit amet".repeat(4))
}

#[test]
fn resizing_the_window_rewraps_rows_around_the_top_row() {
    let mut app = TestApp::with_size(
        component(|cx| {
            let ids = cx.signal((0..200_u64).collect::<Vec<_>>());
            variable_list(
                ids,
                |id: &u64| *id,
                30.0,
                |_, id| text(bind(move |rt| paragraph(id.get(rt)))),
            )
            .h_full()
        }),
        400.0,
        300.0,
    );
    app.settle();
    app.scroll(text_query(paragraph(0)), 600.0);
    app.settle();
    let mut top_row = None;
    for label in (0..200).map(paragraph) {
        if app.exists(text_query(&label)) {
            let bounds = app.find(text_query(&label)).bounds;
            if bounds.max_y() > 0.0 {
                top_row = Some((label, bounds));
                break;
            }
        }
    }
    let Some((anchor, before)) = top_row else {
        panic!("no row is in view");
    };

    app.resize(250, 300);
    app.settle();

    let after = app.find(text_query(&anchor)).bounds;
    assert!(
        after.size.height > before.size.height,
        "{before:?} {after:?}"
    );
    assert_near(after.origin.y, before.origin.y);
}
