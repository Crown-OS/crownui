use std::time::Duration;

use reactive::ScopeId;

use crate::{Cx, animation_frames::FrameCallback};

/// A callback that waits for its delay to pass, with the scope that asked.
pub(crate) struct DelayedFrame {
    scope: ScopeId,
    delay: Duration,
    /// When the delay started; `None` until the host next runs delayed frames.
    started: Option<Duration>,
    callback: FrameCallback,
}

impl DelayedFrame {
    fn due(&self) -> Duration {
        self.started
            .map_or(Duration::ZERO, |started| started.saturating_add(self.delay))
    }
}

impl Cx {
    /// Calls `callback` with the time once `delay` has passed, just before the next frame is laid
    /// out. The UI thread sleeps until then, so use it, and not an animation frame that looks at
    /// the time and asks for the next one, to wait for a deadline. Dropped if the calling component
    /// unmounts first. Without a delay it is [`Self::request_animation_frame`].
    pub fn request_animation_frame_after(
        &mut self,
        delay: Duration,
        callback: impl FnOnce(&mut Cx, Duration) + 'static,
    ) {
        if delay.is_zero() {
            return self.request_animation_frame(callback);
        }
        let scope = self.current_scope();
        self.delayed_frames.push(DelayedFrame {
            scope,
            delay,
            started: None,
            callback: Box::new(callback),
        });
    }

    pub(crate) fn next_delayed_frame(&self) -> Option<Duration> {
        self.delayed_frames
            .iter()
            .filter(|frame| self.is_scope_alive(frame.scope))
            .map(DelayedFrame::due)
            .min()
    }

    pub(crate) fn run_delayed_frames(&mut self, now: Duration) {
        self.start_delays(now);
        let mut due: Vec<_> = self
            .delayed_frames
            .extract_if(.., |frame| frame.due() <= now)
            .collect();
        if due.is_empty() {
            return;
        }
        due.sort_by_key(DelayedFrame::due);
        for frame in due {
            self.run_frame_callback(frame.scope, frame.callback, now);
        }
        self.apply_pending();
        self.start_delays(now);
    }

    /// Starts the delays asked for since the last call, and drops the callbacks whose scope ended.
    fn start_delays(&mut self, now: Duration) {
        let mut frames = std::mem::take(&mut self.delayed_frames);
        frames.retain_mut(|frame| {
            frame.started.get_or_insert(now);
            self.is_scope_alive(frame.scope)
        });
        self.delayed_frames = frames;
    }
}
