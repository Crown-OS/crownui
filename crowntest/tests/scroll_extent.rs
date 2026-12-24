use std::time::Duration;

use crowntest::{Role, TestApp, role};
use geometry::{Point, Vector};
use input::{AxisSource, Modifiers, WheelDelta, WheelEvent};
use view::{AnyView, Listeners, Styled, View, bind, component, for_each};
use widgets::{button, hstack, lazy_list, scroll_view, text, vstack};
use windowing::WindowEvent;

const ROW: f32 = 20.0;

fn list_app(lazy: bool) -> TestApp {
    let mut app = TestApp::with_size(
        component(move |cx| {
            let count = cx.signal(200_usize);
            let revision = cx.signal(0_u64);
            let items = cx.signal((0..200).collect::<Vec<usize>>());
            let list: AnyView = if lazy {
                lazy_list(count, revision, ROW, |_, index| {
                    text(format!("Row {index}")).h(ROW)
                })
                .flex_1()
                .boxed()
            } else {
                scroll_view(for_each(
                    items,
                    |item| *item,
                    |_, item| {
                        text(bind(move |runtime| format!("Row {}", item.get(runtime)))).h(ROW)
                    },
                ))
                .flex_1()
                .boxed()
            };
            hstack((
                vstack(list).w(200.0).h_full(),
                button("filter").on_click(move |cx, _| {
                    count.set(cx, 50);
                    items.set(cx, (0..50).collect());
                }),
            ))
        }),
        300.0,
        200.0,
    );
    app.deliver(WindowEvent::Wheel(WheelEvent {
        delta: WheelDelta::Pixels(Vector::new(0.0, 1.0e6)),
        position: Point::new(50.0, 50.0),
        modifiers: Modifiers::NONE,
        source: AxisSource::Continuous,
        stop: false,
        timestamp: Duration::ZERO,
    }));
    app.settle();
    app
}

fn bottom_of(app: &mut TestApp, row: usize) -> f32 {
    app.find(role(Role::Text).text(format!("Row {row}")))
        .bounds
        .max_y()
}

#[test]
fn a_list_that_shrinks_while_scrolled_to_its_end_shows_its_last_rows() {
    for lazy in [false, true] {
        let mut app = list_app(lazy);
        app.click(role(Role::Button).name("filter"));
        app.settle();
        assert_eq!(bottom_of(&mut app, 49), 200.0, "lazy: {lazy}");
    }
}

#[test]
fn a_window_that_grows_at_the_end_of_a_list_leaves_no_gap() {
    for lazy in [false, true] {
        let mut app = list_app(lazy);
        app.resize(300, 500);
        app.settle();
        assert_eq!(bottom_of(&mut app, 199), 500.0, "lazy: {lazy}");
    }
}
