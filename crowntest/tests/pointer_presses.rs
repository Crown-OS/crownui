use std::sync::mpsc::{Receiver, channel};

use crowntest::TestApp;
use geometry::{Color, Point};
use input::{PointerButton, PointerEvent, PointerId, PointerType};
use view::{Listeners, Styled};
use widgets::{button, hstack, vstack};
use windowing::WindowEvent;

const MOUSE: u64 = 0;
const PRESSED: Color = Color::new(1.0, 0.0, 0.0, 1.0);

fn event(
    app: &mut TestApp,
    id: u64,
    at: (f32, f32),
    button: Option<PointerButton>,
) -> PointerEvent {
    PointerEvent {
        pointer_id: PointerId(id),
        pointer_type: if id == MOUSE {
            PointerType::Mouse
        } else {
            PointerType::Touch
        },
        button,
        timestamp: app.inline().now(),
        ..PointerEvent::mouse(Point::new(at.0, at.1))
    }
}

fn down(app: &mut TestApp, id: u64, at: (f32, f32), button: PointerButton) {
    let event = event(app, id, at, Some(button));
    app.deliver(WindowEvent::PointerDown(event));
}

fn up(app: &mut TestApp, id: u64, at: (f32, f32), button: PointerButton) {
    let event = event(app, id, at, Some(button));
    app.deliver(WindowEvent::PointerUp(event));
}

fn move_to(app: &mut TestApp, at: (f32, f32)) {
    let event = event(app, MOUSE, at, None);
    app.deliver(WindowEvent::PointerMove(event));
}

fn click(app: &mut TestApp, at: (f32, f32)) {
    down(app, MOUSE, at, PointerButton::Primary);
    app.advance_ms(30);
    up(app, MOUSE, at, PointerButton::Primary);
    app.advance_ms(1000);
}

fn pressed_nodes(app: &mut TestApp) -> usize {
    app.ui()
        .cx()
        .tree()
        .iter()
        .filter(|(_, node)| node.visual().background == Some(PRESSED))
        .count()
}

fn heard(events: &Receiver<&'static str>) -> Vec<&'static str> {
    events.try_iter().collect()
}

fn one_button() -> (TestApp, Receiver<&'static str>) {
    let (sender, events) = channel();
    let app = TestApp::with_size(
        button("Save")
            .w(100.0)
            .h(50.0)
            .active(|style| style.bg(PRESSED))
            .on_click(move |_, _| {
                let _ = sender.send("click");
            }),
        200.0,
        100.0,
    );
    (app, events)
}

#[test]
fn a_right_press_during_a_left_press_does_not_break_the_button() {
    let (mut app, events) = one_button();
    let at = (10.0, 10.0);
    down(&mut app, MOUSE, at, PointerButton::Primary);
    down(&mut app, MOUSE, at, PointerButton::Secondary);
    up(&mut app, MOUSE, at, PointerButton::Secondary);
    assert_eq!(pressed_nodes(&mut app), 1);
    up(&mut app, MOUSE, at, PointerButton::Primary);
    assert_eq!(
        (heard(&events), pressed_nodes(&mut app)),
        (vec!["click"], 0)
    );
    app.advance_ms(1000);
    click(&mut app, at);
    click(&mut app, at);
    assert_eq!(heard(&events), ["click", "click"]);
}

#[test]
fn a_right_click_during_a_drag_leaves_the_drag_running() {
    let (sender, events) = channel();
    let (dragged, ended) = (sender.clone(), sender.clone());
    let mut app = TestApp::with_size(
        hstack(())
            .w(100.0)
            .h(100.0)
            .on_drag_start(move |_, _| {
                let _ = sender.send("start");
            })
            .on_drag(move |_, _| {
                let _ = dragged.send("drag");
            })
            .on_drag_end(move |_, _| {
                let _ = ended.send("end");
            }),
        200.0,
        200.0,
    );
    for _ in 0..2 {
        down(&mut app, MOUSE, (10.0, 10.0), PointerButton::Primary);
        move_to(&mut app, (40.0, 40.0));
        down(&mut app, MOUSE, (40.0, 40.0), PointerButton::Secondary);
        up(&mut app, MOUSE, (40.0, 40.0), PointerButton::Secondary);
        move_to(&mut app, (60.0, 60.0));
        up(&mut app, MOUSE, (60.0, 60.0), PointerButton::Primary);
        assert_eq!(heard(&events), ["start", "drag", "drag", "end"]);
    }
}

#[test]
fn two_fingers_press_and_release_their_own_buttons() {
    let labelled = |name: &'static str| {
        button(name)
            .w(100.0)
            .h(50.0)
            .active(|style| style.bg(PRESSED))
            .on_click(|_, _| {})
    };
    let mut app = TestApp::with_size(vstack((labelled("A"), labelled("B"))), 200.0, 200.0);
    let (first, second) = ((10.0, 10.0), (10.0, 60.0));
    down(&mut app, 1, first, PointerButton::Primary);
    down(&mut app, 2, second, PointerButton::Primary);
    assert_eq!(pressed_nodes(&mut app), 2);
    up(&mut app, 1, first, PointerButton::Primary);
    assert_eq!(pressed_nodes(&mut app), 1);
    up(&mut app, 2, second, PointerButton::Primary);
    assert_eq!(pressed_nodes(&mut app), 0);
}

#[test]
fn a_press_ends_when_the_pointer_leaves_the_window() {
    let (sender, events) = channel();
    let clicked = sender.clone();
    let mut app = TestApp::new(
        button("Save")
            .w(100.0)
            .h(50.0)
            .active(|style| style.bg(PRESSED))
            .on_click(move |_, _| {
                let _ = clicked.send("click");
            })
            .on_long_press(move |_, _| {
                let _ = sender.send("long press");
            }),
    );
    let at = (10.0, 10.0);
    down(&mut app, MOUSE, at, PointerButton::Primary);
    app.pointer_leave(at.0, at.1);
    assert_eq!(pressed_nodes(&mut app), 0);
    app.advance_ms(1000);
    assert_eq!(heard(&events), Vec::<&str>::new());
    click(&mut app, at);
    assert_eq!(heard(&events), ["click"]);
}
