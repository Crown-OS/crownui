use crowntest::{Role, TestApp, role};
use geometry::{Point, Vector};
use input::PointerEvent;
use view::{Listeners, Styled, bind, component};
use widgets::{hstack, text, vstack};
use windowing::WindowEvent;

/// A drag surface over a text that counts the drags in progress.
fn surface() -> TestApp {
    TestApp::with_size(
        component(|cx| {
            let dragging = cx.signal(0);
            let velocity = cx.signal(Vector::ZERO);
            vstack((
                hstack(())
                    .w(100.0)
                    .h(100.0)
                    .on_drag_start(move |cx, _| dragging.update(cx, |count| *count += 1))
                    .on_drag_end(move |cx, event| {
                        dragging.update(cx, |count| *count -= 1);
                        velocity.set(cx, event.velocity);
                    }),
                text(bind(move |runtime| {
                    let velocity = velocity.get(runtime);
                    format!("{} at {} {}", dragging.get(runtime), velocity.x, velocity.y)
                })),
            ))
        }),
        200.0,
        200.0,
    )
}

#[test]
fn a_drag_the_platform_cancels_still_ends() {
    let mut app = surface();
    app.pointer_down(10.0, 10.0).pointer_move(40.0, 40.0);
    assert_eq!(app.text_of(role(Role::Text)), "1 at 0 0");
    let interrupted = PointerEvent::mouse(Point::new(40.0, 40.0));
    app.deliver(WindowEvent::PointerCancel(interrupted));
    assert_eq!(app.text_of(role(Role::Text)), "0 at 0 0");
}

#[test]
fn a_press_that_never_became_a_drag_does_not_end_one() {
    let mut app = surface();
    app.pointer_down(10.0, 10.0);
    let interrupted = PointerEvent::mouse(Point::new(10.0, 10.0));
    app.deliver(WindowEvent::PointerCancel(interrupted));
    assert_eq!(app.text_of(role(Role::Text)), "0 at 0 0");
}
