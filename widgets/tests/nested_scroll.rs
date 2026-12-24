use crowntest::{TestApp, text as text_query};
use geometry::{Point, Vector};
use input::{AxisSource, Modifiers, WheelDelta, WheelEvent};
use std::time::Duration;
use view::{ScrollHandle, Styled, bind, component};
use widgets::{ScrollOptions, scroll_view, text, vstack};
use windowing::WindowEvent;

const OVER_INNER: Point = Point::new(50.0, 60.0);

fn wheel(app: &mut TestApp, dy: f32) {
    app.deliver(WindowEvent::Wheel(WheelEvent {
        delta: WheelDelta::Pixels(Vector::new(0.0, dy)),
        position: OVER_INNER,
        modifiers: Modifiers::NONE,
        source: AxisSource::Continuous,
        stop: false,
        timestamp: Duration::ZERO,
    }));
}

/// A 300px page around a 100px list holding `inner_content` pixels.
fn page(inner_content: f32) -> TestApp {
    let mut app = TestApp::with_size(
        component(move |cx| {
            let (outer, inner) = (ScrollHandle::new(cx), ScrollHandle::new(cx));
            vstack((
                text(bind(move |runtime| {
                    let (outer, inner) = (outer.offset().get(runtime), inner.offset().get(runtime));
                    format!("outer {} inner {}", outer.y, inner.y)
                }))
                .h(20.0),
                scroll_view(vstack((
                    scroll_view(vstack(()).h(inner_content))
                        .scroll_handle(inner)
                        .h(100.0)
                        .shrink(0.0),
                    vstack(()).h(1000.0).shrink(0.0),
                )))
                .scroll_handle(outer)
                .h(300.0),
            ))
        }),
        400.0,
        400.0,
    );
    app.settle();
    app
}

fn offsets(app: &mut TestApp) -> String {
    app.text_of(text_query("outer "))
}

#[test]
fn scrolling_an_inner_view_leaves_the_outer_one_alone() {
    let mut app = page(500.0);
    wheel(&mut app, 30.0);
    assert_eq!(offsets(&mut app), "outer 0 inner 30");
}

#[test]
fn a_wheel_over_an_inner_view_that_fits_scrolls_the_outer_one() {
    let mut app = page(50.0);
    wheel(&mut app, 30.0);
    assert_eq!(offsets(&mut app), "outer 30 inner 0");
}

#[test]
fn a_wheel_past_the_end_of_an_inner_view_scrolls_the_outer_one() {
    let mut app = page(150.0);
    wheel(&mut app, 60.0);
    assert_eq!(offsets(&mut app), "outer 0 inner 50");
    wheel(&mut app, 30.0);
    assert_eq!(offsets(&mut app), "outer 30 inner 50");
}

#[test]
fn fingers_keep_the_view_they_scroll_until_they_lift() {
    let mut app = page(150.0);
    app.finger_scroll(OVER_INNER, Vector::new(0.0, 30.0), 4);
    assert_eq!(offsets(&mut app), "outer 0 inner 50");
    app.finger_lift(OVER_INNER);
    app.advance_ms(3000);
    app.finger_scroll(OVER_INNER, Vector::new(0.0, 30.0), 1);
    assert_eq!(offsets(&mut app), "outer 30 inner 50");
}
