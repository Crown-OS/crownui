//! Several components may observe one node; the first of them to leave must not break the others.
use std::sync::mpsc;

use crowntest::{Role, TestApp, role};
use reactive::Signal;
use view::{Cx, NodeId, Semantic, Styled, View, component, keyed};
use widgets::{button, text, vstack};

#[derive(Clone, Copy)]
struct Switches {
    is_observed: Signal<bool>,
    is_disabled: Signal<bool>,
    width: Signal<f32>,
}

struct Observed<F> {
    switches: Switches,
    describe: F,
}

impl<F: Fn(&mut Cx, NodeId) -> String + Copy + 'static> View for Observed<F> {
    fn build(self, cx: &mut Cx) -> NodeId {
        let Self { switches, describe } = self;
        let target = button("Target")
            .disabled(switches.is_disabled)
            .w(switches.width)
            .build(cx);
        let observer = keyed(
            move |runtime| switches.is_observed.get(runtime),
            move |cx, is_observed| {
                text(if is_observed {
                    describe(cx, target)
                } else {
                    "Nobody looks".to_owned()
                })
            },
        )
        .build(cx);
        let root = vstack(()).build(cx);
        cx.adopt_children(root, vec![target, observer]);
        root
    }
}

/// Observes the target, stops, changes it, observes it again and returns what the new observer saw.
fn observe_again(describe: impl Fn(&mut Cx, NodeId) -> String + Copy + 'static) -> String {
    let (sender, receiver) = mpsc::channel();
    let mut app = TestApp::new(component(move |cx| {
        let switches = Switches {
            is_observed: cx.signal(true),
            is_disabled: cx.signal(false),
            width: cx.signal(100.0),
        };
        let _ = sender.send(switches);
        Observed { switches, describe }
    }));
    let Ok(switches) = receiver.recv() else {
        panic!("the first build sends the switches");
    };
    switches.is_observed.set(app.ui().cx(), false);
    app.settle();
    switches.is_disabled.set(app.ui().cx(), true);
    switches.width.set(app.ui().cx(), 200.0);
    app.settle();
    switches.is_observed.set(app.ui().cx(), true);
    app.settle();
    app.text_of(role(Role::Text))
}

#[test]
fn a_size_is_still_followed() {
    let seen = observe_again(|cx, node| {
        let size = cx.observe_size(node);
        format!("{}", size.get(cx).width)
    });
    assert_eq!(seen, "200");
}

#[test]
fn a_rect_is_still_followed() {
    let seen = observe_again(|cx, node| {
        let rect = cx.observe_rect(node);
        format!("{}", rect.get(cx).size.width)
    });
    assert_eq!(seen, "200");
}

#[test]
fn a_disabled_state_is_still_followed() {
    let seen = observe_again(|cx, node| {
        let disabled = cx.observe_disabled(node);
        format!("{}", disabled.get(cx))
    });
    assert_eq!(seen, "true");
}
