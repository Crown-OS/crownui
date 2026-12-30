use std::time::Duration;

use reactive::Signal;
use view::{Cx, Listener, NodeId};

use crate::util::delays::Delays;

/// How long the scrollbar stays after the last scroll.
const LINGER: Duration = Duration::from_millis(900);

/// When a scroll container's scrollbars show: while the pointer is over it, while a thumb is
/// dragged, and for a moment after it scrolls.
#[derive(Clone, Copy)]
pub(super) struct Activity {
    hovered: Signal<bool>,
    pub(super) dragging: Signal<bool>,
    /// Where along its track the thumb was when it was grabbed.
    pub(super) grab: Signal<f32>,
    recent: Signal<bool>,
    linger: Delays,
}

impl Activity {
    pub(super) fn new(cx: &mut Cx) -> Self {
        Self {
            hovered: cx.signal(false),
            dragging: cx.signal(false),
            grab: cx.signal(0.0),
            recent: cx.signal(false),
            linger: Delays::new(cx),
        }
    }

    /// Whether the scrollbars should show now.
    pub(super) fn is_active(self, runtime: &mut reactive::Runtime) -> bool {
        self.hovered.get(runtime) || self.dragging.get(runtime) || self.recent.get(runtime)
    }

    /// Follows `node`'s pointer and scroll events.
    pub(super) fn watch(self, cx: &mut Cx, node: NodeId) {
        cx.add_listener(
            node,
            Listener::PointerEnter(Box::new(move |cx, _| self.hovered.set(cx, true))),
        );
        cx.add_listener(
            node,
            Listener::PointerLeave(Box::new(move |cx, _| self.hovered.set(cx, false))),
        );
        cx.add_listener(
            node,
            Listener::Scroll(Box::new(move |cx, _| self.scrolled(cx))),
        );
    }

    /// Records a scroll: the bars show, and hide again `LINGER` after the last one.
    pub(super) fn scrolled(self, cx: &mut Cx) {
        if !self.recent.get(cx) {
            self.recent.set(cx, true);
        }
        self.linger
            .restart(cx, LINGER, move |cx, _| self.recent.set(cx, false));
    }
}
