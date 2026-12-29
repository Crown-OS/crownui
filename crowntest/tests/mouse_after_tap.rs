use std::{
    sync::mpsc::{Receiver, channel},
    time::Duration,
};

use crowntest::TestApp;
use geometry::{Point, Vector};
use input::{
    AxisSource, GesturePhase, Modifiers, PointerButton, PointerEvent, PointerId, PointerType,
    RelativeMotionEvent, TouchpadGesture, WheelDelta, WheelEvent,
};
use view::{Listeners, Styled};
use widgets::{button, scroll_view, vstack};
use windowing::WindowEvent;

const ROW_HEIGHT: f32 = 20.0;
const MOUSE: Point = Point::new(50.0, 10.0);
const TAP: Point = Point::new(50.0, 150.0);

/// A list whose rows report what reaches them. The mouse rests on row 0 and a finger has just
/// tapped row 7.
fn tapped_list() -> (TestApp, Receiver<(&'static str, usize)>) {
    let (sender, heard) = channel();
    let rows: Vec<_> = (0..50)
        .map(|index| {
            let (entered, pinched, moved) = (sender.clone(), sender.clone(), sender.clone());
            button(format!("Row {index}"))
                .h(ROW_HEIGHT)
                .on_pointer_enter(move |_, _| {
                    let _ = entered.send(("enter", index));
                })
                .on_pinch(move |_, _| {
                    let _ = pinched.send(("pinch", index));
                })
                .on_relative_motion(move |_, _| {
                    let _ = moved.send(("motion", index));
                })
        })
        .collect();
    let mut app = TestApp::with_size(scroll_view(vstack(rows)).h(200.0), 300.0, 200.0);
    app.pointer_move(MOUSE.x, MOUSE.y);
    let finger = PointerEvent {
        pointer_id: PointerId(1),
        pointer_type: PointerType::Touch,
        button: Some(PointerButton::Primary),
        ..PointerEvent::mouse(TAP)
    };
    app.deliver(WindowEvent::PointerDown(finger));
    app.deliver(WindowEvent::PointerUp(finger));
    let _ = heard.try_iter().count();
    (app, heard)
}

#[test]
fn a_wheel_scroll_after_a_tap_hovers_the_row_under_the_mouse() {
    let (mut app, heard) = tapped_list();
    app.deliver(WindowEvent::Wheel(WheelEvent {
        delta: WheelDelta::Pixels(Vector::new(0.0, 2.0 * ROW_HEIGHT)),
        position: MOUSE,
        modifiers: Modifiers::NONE,
        source: AxisSource::Wheel,
        stop: false,
        timestamp: Duration::ZERO,
    }));
    app.settle();
    assert_eq!(heard.try_iter().collect::<Vec<_>>(), [("enter", 2)]);
}

#[test]
fn a_pinch_and_relative_motion_after_a_tap_reach_the_row_under_the_mouse() {
    let (mut app, heard) = tapped_list();
    for phase in [GesturePhase::Begin, GesturePhase::Update] {
        app.deliver(WindowEvent::TouchpadGesture(TouchpadGesture::Pinch {
            phase,
            scale: 1.5,
            rotation: 0.0,
            delta: Vector::ZERO,
        }));
    }
    app.deliver(WindowEvent::RelativeMotion(RelativeMotionEvent {
        delta: Vector::ZERO,
        delta_unaccelerated: Vector::ZERO,
    }));
    assert_eq!(
        heard.try_iter().collect::<Vec<_>>(),
        [("pinch", 0), ("motion", 0)]
    );
}
