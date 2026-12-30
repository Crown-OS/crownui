use std::sync::mpsc::channel;

use crowntest::{Role, TestApp, role};
use geometry::{Color, Point};
use input::{PointerButton, PointerEvent, PointerId, PointerType};
use view::{Element, Listeners, Styled};
use widgets::{ButtonKind, button, vstack};
use windowing::WindowEvent;

const HOVERED: Color = Color::new(1.0, 0.0, 0.0, 1.0);
const SAVE: Point = Point::new(10.0, 10.0);
const CANCEL: Point = Point::new(10.0, 60.0);

fn hoverable(name: &'static str) -> Element<ButtonKind> {
    button(name)
        .w(100.0)
        .h(50.0)
        .hover(|style| style.bg(HOVERED))
}

fn save_and_cancel() -> TestApp {
    TestApp::with_size(
        vstack((hoverable("Save"), hoverable("Cancel"))),
        200.0,
        200.0,
    )
}

fn finger(id: u64, position: Point) -> PointerEvent {
    PointerEvent {
        pointer_id: PointerId(id),
        pointer_type: PointerType::Touch,
        button: Some(PointerButton::Primary),
        ..PointerEvent::mouse(position)
    }
}

fn touch_and_move(app: &mut TestApp, finger: PointerEvent) {
    app.deliver(WindowEvent::PointerDown(finger));
    app.deliver(WindowEvent::PointerMove(PointerEvent {
        button: None,
        ..finger
    }));
}

fn is_hovered(app: &mut TestApp, at: Point) -> bool {
    app.ui().cx().tree().iter().any(|(_, node)| {
        node.visual().background == Some(HOVERED) && node.geometry().window_rect.contains(at)
    })
}

#[test]
fn a_finger_that_lifted_or_was_cancelled_hovers_nothing() {
    for end in [WindowEvent::PointerUp, WindowEvent::PointerCancel] {
        let mut app = save_and_cancel();
        touch_and_move(&mut app, finger(1, SAVE));
        assert!(is_hovered(&mut app, SAVE));
        app.deliver(end(finger(1, SAVE)));
        assert!(!is_hovered(&mut app, SAVE));
    }
}

#[test]
fn a_finger_leaves_once_after_it_lifts() {
    let (sender, events) = channel();
    let left = sender.clone();
    let mut app = TestApp::new(
        hoverable("Save")
            .on_pointer_up(move |_, event| {
                let _ = sender.send(("up", event.button));
            })
            .on_pointer_leave(move |_, event| {
                let _ = left.send(("leave", event.button));
            }),
    );
    for _ in 0..2 {
        touch_and_move(&mut app, finger(1, SAVE));
        app.deliver(WindowEvent::PointerUp(finger(1, SAVE)));
        let heard: Vec<_> = events.try_iter().collect();
        assert_eq!(
            heard,
            [("up", Some(PointerButton::Primary)), ("leave", None)]
        );
    }
}

#[test]
fn a_finger_that_lifts_keeps_a_newer_semantic_hover() {
    let mut app = save_and_cancel();
    touch_and_move(&mut app, finger(1, SAVE));
    app.hover(role(Role::Button).name("Cancel"));
    app.deliver(WindowEvent::PointerUp(finger(1, SAVE)));
    assert!(is_hovered(&mut app, CANCEL));
}

#[test]
fn a_mouse_that_releases_a_button_still_hovers() {
    let mut app = save_and_cancel();
    app.pointer_move(SAVE.x, SAVE.y)
        .pointer_down(SAVE.x, SAVE.y)
        .pointer_up(SAVE.x, SAVE.y);
    assert!(is_hovered(&mut app, SAVE));
}

#[test]
fn a_tap_elsewhere_leaves_the_mouse_hover_alone() {
    let mut app = save_and_cancel();
    app.pointer_move(SAVE.x, SAVE.y);
    app.deliver(WindowEvent::PointerDown(finger(1, CANCEL)));
    app.deliver(WindowEvent::PointerUp(finger(1, CANCEL)));
    assert!(is_hovered(&mut app, SAVE));
}

#[test]
fn a_finger_that_lifts_leaves_the_hover_of_another_finger_alone() {
    let mut app = save_and_cancel();
    touch_and_move(&mut app, finger(1, SAVE));
    touch_and_move(&mut app, finger(2, CANCEL));
    app.deliver(WindowEvent::PointerUp(finger(1, SAVE)));
    assert!(is_hovered(&mut app, CANCEL));
    app.deliver(WindowEvent::PointerUp(finger(2, CANCEL)));
    assert!(!is_hovered(&mut app, CANCEL));
}
