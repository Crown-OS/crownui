use std::{
    sync::mpsc::{Receiver, Sender, channel},
    time::Duration,
};

use crowntest::TestApp;
use geometry::Point;
use input::{PointerButton, PointerEvent};
use view::{Cx, Element, Event, Kind, Listeners, Styled, bind, component};
use widgets::{ButtonKind, button, vstack};
use windowing::WindowEvent;

/// Longer than a long press takes.
const SLOW_MS: u64 = 700;
const INSIDE: Point = Point::new(10.0, 10.0);
const OUTSIDE: Point = Point::new(10.0, 51.0);

type Log = Sender<&'static str>;

/// A handler that reports `name`.
fn says<T>(log: &Log, name: &'static str) -> impl FnMut(&mut Cx, &mut Event<T>) + 'static {
    let log = log.clone();
    move |_, _| {
        let _ = log.send(name);
    }
}

fn heard(events: &Receiver<&'static str>) -> Vec<&'static str> {
    events.try_iter().collect()
}

fn save(log: &Log) -> Element<ButtonKind> {
    button("Save").w(100.0).h(50.0).on_click(says(log, "click"))
}

fn draggable<K: Kind>(element: Element<K>, log: &Log) -> Element<K> {
    element
        .on_long_press(says(log, "long press"))
        .on_drag_start(says(log, "drag"))
        .on_drag_end(says(log, "drag end"))
}

fn press(app: &mut TestApp, held_ms: u64, released_at: Point) {
    app.pointer_down(INSIDE.x, INSIDE.y)
        .advance_ms(held_ms)
        .pointer_move(released_at.x, released_at.y)
        .pointer_up(released_at.x, released_at.y)
        .advance_ms(1000);
}

#[test]
fn a_slow_or_unsteady_press_on_a_button_clicks_it() {
    let (log, events) = channel();
    let mut app = TestApp::new(save(&log));
    press(&mut app, SLOW_MS, INSIDE);
    assert_eq!(heard(&events), ["click"]);
    press(&mut app, 100, Point::new(90.0, 40.0));
    assert_eq!(heard(&events), ["click"]);
}

#[test]
fn a_press_that_is_released_outside_the_button_does_not_click() {
    let (log, events) = channel();
    let row = vstack(save(&log))
        .w(100.0)
        .h(100.0)
        .on_click(says(&log, "row"));
    let mut app = TestApp::new(vstack((row, save(&log))));
    press(&mut app, 100, OUTSIDE);
    press(&mut app, 100, Point::new(10.0, 110.0));
    assert_eq!(heard(&events), Vec::<&str>::new());
    press(&mut app, 100, INSIDE);
    assert_eq!(heard(&events), ["click", "row"]);
}

#[test]
fn a_long_press_or_a_drag_wins_over_a_click() {
    let (log, events) = channel();
    let on_itself = TestApp::new(draggable(save(&log), &log));
    let around_it = TestApp::new(draggable(vstack(save(&log)), &log));
    for app in &mut [on_itself, around_it] {
        press(app, 100, INSIDE);
        assert_eq!(heard(&events), ["click"]);
        press(app, SLOW_MS, INSIDE);
        assert_eq!(heard(&events), ["long press"]);
        press(app, 100, Point::new(17.0, 10.0));
        assert_eq!(heard(&events), ["drag", "drag end"]);
    }
}

#[test]
fn a_long_press_that_no_frame_noticed_still_wins_over_a_click() {
    let (log, events) = channel();
    let mut app = TestApp::new(vstack(save(&log)).on_long_press(says(&log, "long press")));
    let down = PointerEvent {
        button: Some(PointerButton::Primary),
        ..PointerEvent::mouse(INSIDE)
    };
    app.deliver(WindowEvent::PointerDown(down));
    app.deliver(WindowEvent::PointerUp(PointerEvent {
        timestamp: Duration::from_millis(SLOW_MS),
        ..down
    }));
    assert_eq!(heard(&events), ["long press"]);
}

#[test]
fn a_slow_secondary_press_opens_a_context_menu_where_it_started() {
    let (log, events) = channel();
    let mut app = TestApp::new(
        button("File")
            .w(100.0)
            .h(50.0)
            .on_context_menu(says(&log, "menu")),
    );
    for (released_at, expected) in [(INSIDE, vec!["menu"]), (OUTSIDE, vec![])] {
        let down = PointerEvent {
            button: Some(PointerButton::Secondary),
            ..PointerEvent::mouse(INSIDE)
        };
        app.deliver(WindowEvent::PointerDown(down));
        app.advance_ms(SLOW_MS);
        app.deliver(WindowEvent::PointerUp(PointerEvent {
            position: released_at,
            timestamp: Duration::from_millis(SLOW_MS),
            ..down
        }));
        assert_eq!(heard(&events), expected);
    }
}

#[test]
fn a_moving_button_clicks_only_at_its_current_position() {
    for (position, expected) in [(INSIDE, vec![]), (Point::new(10.0, 70.0), vec!["click"])] {
        let (log, events) = channel();
        let mut app = TestApp::new(component(move |cx| {
            let message_height = cx.signal(0.0);
            vstack((
                vstack(()).h(bind(move |runtime| message_height.get(runtime))),
                save(&log).on_pointer_down(move |cx, _| message_height.set(cx, 60.0)),
            ))
        }));
        press(&mut app, 100, position);
        assert_eq!(heard(&events), expected);
    }
}
