use std::{
    io::{self, ErrorKind},
    time::{Duration, Instant},
};

use sctk::{
    data_device_manager::ReadPipe,
    reexports::calloop::{
        self, EventSource, Poll, PostAction, Readiness, Token, TokenFactory,
        timer::{TimeoutAction, Timer},
    },
};

/// A pipe whose writer may stay silent for a limited time only. The event is `Ok` when the pipe
/// can be read, and [`ErrorKind::TimedOut`] after the limit. Pipe and timer are one source, so the
/// loop always removes them together.
pub(super) struct TimedPipe {
    pipe: ReadPipe,
    silence: Timer,
    limit: Duration,
}

impl TimedPipe {
    pub(super) fn new(pipe: ReadPipe, limit: Duration) -> Self {
        Self {
            pipe,
            silence: Timer::from_duration(limit),
            limit,
        }
    }
}

impl EventSource for TimedPipe {
    type Event = io::Result<()>;
    type Metadata = ReadPipe;
    type Ret = PostAction;
    type Error = io::Error;

    fn process_events<F>(
        &mut self,
        readiness: Readiness,
        token: Token,
        mut callback: F,
    ) -> io::Result<PostAction>
    where
        F: FnMut(Self::Event, &mut Self::Metadata) -> Self::Ret,
    {
        let mut event = None;
        self.pipe.process_events(readiness, token, |(), _| {
            event = Some(Ok(()));
            PostAction::Continue
        })?;
        self.silence
            .process_events(readiness, token, |deadline, ()| {
                if deadline > Instant::now() {
                    return TimeoutAction::ToInstant(deadline);
                }
                event = Some(Err(ErrorKind::TimedOut.into()));
                TimeoutAction::Drop
            })?;
        let Some(event) = event else {
            return Ok(PostAction::Continue);
        };
        // The loop still wakes at the old deadline; the timer then moves on to this one.
        self.silence.set_duration(self.limit);
        Ok(callback(event, &mut self.pipe))
    }

    fn register(&mut self, poll: &mut Poll, tokens: &mut TokenFactory) -> calloop::Result<()> {
        self.pipe.register(poll, tokens)?;
        self.silence.register(poll, tokens)
    }

    fn reregister(&mut self, poll: &mut Poll, tokens: &mut TokenFactory) -> calloop::Result<()> {
        self.pipe.reregister(poll, tokens)?;
        self.silence.reregister(poll, tokens)
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.silence.unregister(poll)?;
        self.pipe.unregister(poll)
    }
}
