//! Callbacks that wait for a delay with `Cx::request_animation_frame_after`.

use std::{
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

use crowntest::{Role, TestApp, role};
use view::{Cx, Listeners, View, component, show};
use widgets::{button, text, vstack};

const DELAY: Duration = Duration::from_millis(100);
const FRAME: Duration = Duration::from_millis(17);

/// Reports `name` and the time once `delay` has passed.
fn report_after(cx: &mut Cx, delay: Duration, name: &'static str, reports: &Sender<Report>) {
    let reports = reports.clone();
    cx.request_animation_frame_after(delay, move |_, now| {
        let _ = reports.send((name, now));
    });
}

type Report = (&'static str, Duration);

fn reporting<V: View>(root: impl FnOnce(Sender<Report>) -> V) -> (TestApp, Receiver<Report>) {
    let (sender, reports) = mpsc::channel();
    (TestApp::new(root(sender)), reports)
}

#[test]
fn a_delayed_callback_runs_once_on_the_first_frame_after_its_delay() {
    let (mut app, reports) = reporting(|sender| {
        button("Start").on_click(move |cx, _| report_after(cx, DELAY, "over", &sender))
    });
    app.advance_ms(5_000);
    let clicked = app.inline().now();
    app.click(role(Role::Button).name("Start")).settle();
    let reports: Vec<Report> = reports.try_iter().collect();
    let [("over", ran)] = reports[..] else {
        panic!("{reports:?}");
    };
    assert!(
        ran >= clicked + DELAY && ran < clicked + DELAY + FRAME,
        "{ran:?}"
    );
    assert!(!app.inline().needs_frame());
}

#[test]
fn callbacks_run_in_the_order_their_delays_end() -> Result<(), graphics::GraphicsError> {
    let (mut app, reports) = reporting(|sender| {
        button("Start").on_click(move |cx, _| {
            report_after(cx, DELAY, "second", &sender);
            report_after(cx, DELAY / 2, "first", &sender);
        })
    });
    app.click(role(Role::Button).name("Start"));
    let late = app.inline().now() + DELAY * 2;
    app.inline().frame_at(late)?;
    let names: Vec<_> = reports.try_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["first", "second"]);
    Ok(())
}

#[test]
fn a_delayed_callback_does_not_run_after_its_component_is_gone() {
    let (mut app, reports) = reporting(|sender| {
        component(move |cx| {
            let shown = cx.signal(true);
            let waiting = move || {
                let sender = sender.clone();
                component(move |cx| {
                    report_after(cx, DELAY, "gone", &sender);
                    text("Waiting")
                })
            };
            vstack((
                button("Close").on_click(move |cx, _| shown.set(cx, false)),
                show(shown, waiting, || text("Closed")),
            ))
        })
    });
    app.advance_ms(50);
    assert!(app.inline().needs_frame());
    app.click(role(Role::Button).name("Close"));
    assert_eq!(app.ui().next_delayed_frame(), None);
    app.advance_ms(500);
    assert_eq!(reports.try_iter().count(), 0);
}
