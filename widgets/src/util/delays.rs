use std::time::Duration;

use reactive::{ScopeId, Store};
use view::Cx;

/// Callbacks of a component that wait for a delay and that it can call off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Delays {
    component: ScopeId,
    /// Holds the callbacks that wait, which are dropped when it ends.
    waiting: Store<Option<ScopeId>>,
}

impl Delays {
    /// No callbacks yet, for the component of the current scope.
    pub(crate) fn new(cx: &mut Cx) -> Self {
        Self {
            component: cx.current_scope(),
            waiting: cx.store(None),
        }
    }

    /// Calls `callback` in the component's scope once `delay` has passed.
    pub(crate) fn start(
        self,
        cx: &mut Cx,
        delay: Duration,
        callback: impl FnOnce(&mut Cx, Duration) + 'static,
    ) {
        let waiting = self
            .waiting
            .with(cx, |waiting| *waiting)
            .unwrap_or_else(|| cx.create_child_scope(self.component));
        self.waiting.update(cx, |current| *current = Some(waiting));
        let caller = cx.set_current_scope(waiting);
        cx.request_animation_frame_after(delay, move |cx, now| {
            // What the callback makes has to outlive the next cancel.
            let waiting = cx.set_current_scope(self.component);
            callback(cx, now);
            cx.set_current_scope(waiting);
        });
        cx.set_current_scope(caller);
    }

    /// Calls off every callback that waits.
    pub(crate) fn cancel(self, cx: &mut Cx) {
        if let Some(waiting) = self.waiting.update(cx, Option::take) {
            cx.dispose_scope(waiting);
        }
    }

    /// Like [`Self::start`], instead of every callback that waits.
    pub(crate) fn restart(
        self,
        cx: &mut Cx,
        delay: Duration,
        callback: impl FnOnce(&mut Cx, Duration) + 'static,
    ) {
        self.cancel(cx);
        self.start(cx, delay, callback);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use view::{Ui, component};

    use super::*;
    use crate::text;

    const DELAY: Duration = Duration::from_millis(100);

    #[test]
    fn a_callback_runs_in_the_scope_of_its_component() {
        let (sender, in_component) = mpsc::channel();
        let mut ui = Ui::new(component(move |cx| {
            let component = cx.current_scope();
            Delays::new(cx).start(cx, DELAY, move |cx, _| {
                let _ = sender.send(cx.current_scope() == component);
            });
            text("Waiting")
        }));
        ui.run_delayed_frames(Duration::ZERO);
        ui.run_delayed_frames(DELAY);
        assert_eq!(in_component.try_recv(), Ok(true));
    }
}
