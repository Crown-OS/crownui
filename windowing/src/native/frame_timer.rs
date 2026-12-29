use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    time::{Duration, Instant},
};

use crate::{FrameTiming, FrameWaitStopper, SurfaceError};

/// Winit has no presentation callbacks on these hosts. Bound the submission
/// rate to the monitor refresh without adding another delay after a blocking swap.
pub(super) struct FrameTimer {
    refresh: Duration,
    deadline: Option<Instant>,
    stop: Sender<()>,
    stopped: Option<Receiver<()>>,
    stopper_taken: bool,
}

impl FrameTimer {
    pub fn new(millihertz: Option<u32>) -> Self {
        let rate = millihertz.filter(|rate| *rate > 0).unwrap_or(60_000);
        let (stop, stopped) = mpsc::channel();
        Self {
            refresh: Duration::from_secs_f64(1000.0 / f64::from(rate)),
            deadline: None,
            stop,
            stopped: Some(stopped),
            stopper_taken: false,
        }
    }

    pub fn stopper(&mut self) -> FrameWaitStopper {
        if std::mem::replace(&mut self.stopper_taken, true) {
            return Box::new(|| {});
        }
        let stop = self.stop.clone();
        Box::new(move || {
            let _ = stop.send(());
        })
    }

    pub fn submitted(&mut self) {
        self.deadline = Some(Instant::now() + self.refresh);
    }

    pub fn cancel(&mut self) {
        self.deadline = None;
    }

    pub fn wait(&mut self, limit: Duration) -> Result<Option<FrameTiming>, SurfaceError> {
        let remaining = self
            .deadline
            .map(|deadline| deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_default();
        let stopped = self.stopped.as_ref().ok_or(SurfaceError::Stopped)?;
        match stopped.recv_timeout(remaining.min(limit)) {
            Err(RecvTimeoutError::Timeout) if limit < remaining => Ok(None),
            Err(RecvTimeoutError::Timeout) => {
                self.cancel();
                Ok(Some(FrameTiming {
                    refresh: Some(self.refresh),
                    waited: !remaining.is_zero(),
                    ..FrameTiming::default()
                }))
            }
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                self.stopped = None;
                Err(SurfaceError::Stopped)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_keeps_pending_frame_and_stop_is_permanent() -> Result<(), SurfaceError> {
        let mut timer = FrameTimer::new(Some(1));
        let stop = timer.stopper();
        timer.stopper()();
        assert!(
            !timer
                .wait(Duration::ZERO)?
                .is_some_and(|timing| timing.waited)
        );
        timer.submitted();
        assert_eq!(timer.wait(Duration::ZERO)?, None);
        assert_eq!(timer.wait(Duration::ZERO)?, None);
        stop();
        for _ in 0..2 {
            assert!(matches!(
                timer.wait(Duration::ZERO),
                Err(SurfaceError::Stopped)
            ));
        }
        Ok(())
    }

    #[test]
    fn dropping_the_stopper_does_not_cancel_waits() -> Result<(), SurfaceError> {
        let mut timer = FrameTimer::new(Some(120_000));
        drop(timer.stopper());
        assert!(timer.wait(Duration::ZERO)?.is_some());
        Ok(())
    }

    #[test]
    fn failed_presentation_cancels_deadline_and_missing_refresh_uses_sixty_hz()
    -> Result<(), SurfaceError> {
        let mut timer = FrameTimer::new(Some(0));
        timer.submitted();
        timer.cancel();
        let timing = timer.wait(Duration::ZERO)?;
        assert_eq!(
            timing.and_then(|time| time.refresh),
            Some(Duration::from_secs_f64(1.0 / 60.0))
        );
        Ok(())
    }
}
