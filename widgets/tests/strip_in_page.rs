use std::time::Duration;

use crowntest::{TestApp, text as text_query};
use geometry::{Point, Vector};
use input::{AxisSource, Modifiers, WheelDelta, WheelEvent};
use view::{ScrollHandle, Styled, bind, component};
use widgets::{ScrollOptions, scroll_view, text, vstack};
use windowing::WindowEvent;

const OVER_STRIP: Point = Point::new(50.0, 60.0);

/// A 300px page that starts with a strip as wide as the page, 1000px of content in it.
fn page_with_strip() -> TestApp {
    let mut app = TestApp::with_size(
        component(|cx| {
            let (page, strip) = (ScrollHandle::new(cx), ScrollHandle::new(cx));
            vstack((
                text(bind(move |runtime| {
                    let (page, strip) = (page.offset().get(runtime), strip.offset().get(runtime));
                    format!("page {} strip {}", page.y, strip.x)
                }))
                .h(20.0),
                scroll_view(vstack((
                    scroll_view(vstack(()).w(1000.0).h(100.0).shrink(0.0))
                        .scroll_handle(strip)
                        .h(100.0)
                        .shrink(0.0),
                    vstack(()).h(1000.0).shrink(0.0),
                )))
                .scroll_handle(page)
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
    app.text_of(text_query("page "))
}

#[test]
fn a_downward_swipe_that_drifts_sideways_scrolls_the_page() {
    let mut app = page_with_strip();
    app.finger_scroll(OVER_STRIP, Vector::new(0.4, 20.0), 3);
    assert_eq!(offsets(&mut app), "page 60 strip 0");
}

#[test]
fn a_sideways_swipe_that_drifts_down_scrolls_the_strip() {
    let mut app = page_with_strip();
    app.finger_scroll(OVER_STRIP, Vector::new(20.0, 0.4), 3);
    assert_eq!(offsets(&mut app), "page 0 strip 60");
}

#[test]
fn a_sideways_wheel_scrolls_the_strip() {
    let mut app = page_with_strip();
    app.deliver(WindowEvent::Wheel(WheelEvent {
        delta: WheelDelta::Pixels(Vector::new(30.0, 0.0)),
        position: OVER_STRIP,
        modifiers: Modifiers::NONE,
        source: AxisSource::Continuous,
        stop: false,
        timestamp: Duration::ZERO,
    }));
    assert_eq!(offsets(&mut app), "page 0 strip 30");
}
