//! A page goes away while one of its widgets still waits for an animation frame.
use std::{sync::mpsc, time::Duration};

use crowntest::{Role, TestApp, role};
use geometry::{Point, Vector};
use input::{AxisSource, Modifiers, WheelDelta, WheelEvent};
use reactive::Signal;
use view::{Styled, View, component, show};
use widgets::{kit, scroll_view, text, vstack};
use windowing::WindowEvent;

struct Book {
    app: TestApp,
    is_on_first_page: Signal<bool>,
}

impl Book {
    fn open<V: View>(first_page: impl FnMut() -> V + 'static) -> Self {
        let (sender, receiver) = mpsc::channel();
        let app = TestApp::with_size(
            component(move |cx| {
                let is_on_first_page = cx.signal(true);
                let _ = sender.send(is_on_first_page);
                show(is_on_first_page, first_page, || text("Second page"))
            }),
            300.0,
            200.0,
        );
        let Ok(is_on_first_page) = receiver.recv() else {
            panic!("the first build sends the signal");
        };
        Self {
            app,
            is_on_first_page,
        }
    }

    fn turn_the_page(&mut self) {
        self.is_on_first_page.set(self.app.ui().cx(), false);
        self.app.advance_ms(1000);
        assert!(self.app.exists(role(Role::Text).name("Second page")));
    }
}

#[test]
fn a_page_can_leave_right_after_it_scrolled() {
    let mut book = Book::open(|| {
        scroll_view(vstack(
            (0..100)
                .map(|row| text(format!("Row {row}")).h(20.0))
                .collect::<Vec<_>>(),
        ))
        .h(100.0)
    });
    book.app.deliver(WindowEvent::Wheel(WheelEvent {
        delta: WheelDelta::Pixels(Vector::new(0.0, 40.0)),
        position: Point::new(50.0, 50.0),
        modifiers: Modifiers::NONE,
        source: AxisSource::Continuous,
        stop: false,
        timestamp: Duration::ZERO,
    }));
    book.turn_the_page();
}

#[test]
fn a_page_can_leave_while_a_tooltip_waits_to_show() {
    let mut book = Book::open(|| vstack(kit::tooltip("Go on", kit::button("Next"))).items_start());
    book.app.pointer_move(20.0, 15.0);
    book.turn_the_page();
}

#[test]
fn a_page_can_leave_in_the_middle_of_a_swipe() {
    let mut book =
        Book::open(|| kit::swipe_navigation(text("Body").w(300.0).h(200.0), true, true, |_, _| {}));
    book.app
        .finger_scroll(Point::new(100.0, 100.0), Vector::new(-20.0, 0.0), 6);
    book.turn_the_page();
}
