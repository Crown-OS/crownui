use std::{
    fs::File,
    io::{ErrorKind, Read, Write},
    os::fd::OwnedFd,
    sync::mpsc,
    time::Duration,
};

use sctk::{
    data_device_manager::{ReadPipe, WritePipe},
    reexports::calloop::{LoopHandle, PostAction},
};

use super::timed_pipe::TimedPipe;
use crate::wayland::{event_loop::WaylandPlatform, util::timed_writer::TimedWriter};

/// What a Linux pipe holds by default. Each turn of the loop reads once: a second read waits when
/// the writer is slow, because the pipe is blocking.
const READ_CHUNK_BYTES: usize = 64 * 1024;

/// How long the writer of a pipe may send nothing before its read ends.
const SILENCE_LIMIT: Duration = Duration::from_secs(5);

/// How the read of a pipe ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadEnd {
    /// The writer closed the pipe.
    Complete,
    /// The writer stayed silent for too long, or the pipe could not be read.
    CutOff,
}

impl WaylandPlatform {
    /// Reads `pipe` to its end without blocking the loop, then hands the bytes to `done`. A writer
    /// that stays silent for [`SILENCE_LIMIT`] ends the read with the bytes it sent until then.
    /// Returns `false`, without calling `done`, when the pipe cannot be watched.
    pub(crate) fn read_pipe(
        &mut self,
        pipe: ReadPipe,
        done: impl FnOnce(&mut Self, Vec<u8>, ReadEnd) + 'static,
    ) -> bool {
        read_to_end(&self.loop_handle, TimedPipe::new(pipe, SILENCE_LIMIT), done)
    }
}

fn read_to_end<State>(
    loop_handle: &LoopHandle<'static, State>,
    pipe: TimedPipe,
    done: impl FnOnce(&mut State, Vec<u8>, ReadEnd) + 'static,
) -> bool {
    let mut contents = Vec::new();
    let mut done = Some(done);
    let inserted = loop_handle.insert_source(pipe, move |ready, pipe, state| {
        let mut chunk = [0; READ_CHUNK_BYTES];
        let end = match ready.and_then(|()| pipe.read(&mut chunk)) {
            Err(error)
                if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) =>
            {
                return PostAction::Continue;
            }
            Ok(0) => ReadEnd::Complete,
            Err(_) => ReadEnd::CutOff,
            Ok(read) => {
                contents.extend_from_slice(&chunk[..read]);
                return PostAction::Continue;
            }
        };
        if let Some(done) = done.take() {
            done(state, std::mem::take(&mut contents), end);
        }
        PostAction::Remove
    });
    inserted.is_ok()
}

/// Writes `bytes` into `pipe` from a short-lived thread, so a slow reader never stalls the loop. The
/// thread ends early when the reader stops reading.
pub(crate) fn write_in_background(pipe: WritePipe, bytes: Vec<u8>) -> mpsc::Receiver<()> {
    let (completed, result) = mpsc::channel();
    let file = File::from(OwnedFd::from(pipe));
    let _ = std::thread::Builder::new()
        .name("clipboard-writer".to_owned())
        .spawn(move || -> std::io::Result<()> {
            let mut writer = TimedWriter::new(file)?;
            writer.write_all(&bytes)?;
            // The target can finish the move as soon as it sees EOF.
            let _ = completed.send(());
            Ok(())
        });
    result
}

#[cfg(test)]
mod tests {
    use std::{io::PipeWriter, thread, time::Instant};

    use sctk::reexports::calloop::EventLoop;

    use super::*;

    const PROMPTLY: Duration = Duration::from_secs(2);

    type Pasted = Option<(Vec<u8>, ReadEnd)>;

    /// A loop that reads a pipe, and the end that the clipboard's owner writes into.
    fn paste(silence_limit: Duration) -> anyhow::Result<(EventLoop<'static, Pasted>, PipeWriter)> {
        let (reader, writer) = std::io::pipe()?;
        let event_loop = EventLoop::try_new()?;
        let reading = read_to_end(
            &event_loop.handle(),
            TimedPipe::new(OwnedFd::from(reader).into(), silence_limit),
            |pasted: &mut Pasted, text, end| *pasted = Some((text, end)),
        );
        assert!(reading);
        Ok((event_loop, writer))
    }

    fn wait_for_text(event_loop: &mut EventLoop<'static, Pasted>) -> anyhow::Result<Pasted> {
        let mut pasted = None;
        let deadline = Instant::now() + PROMPTLY;
        while pasted.is_none() && Instant::now() < deadline {
            event_loop.dispatch(PROMPTLY, &mut pasted)?;
        }
        Ok(pasted)
    }

    #[test]
    fn a_silent_owner_ends_the_paste_and_its_pipe_is_closed() -> anyhow::Result<()> {
        for sent in [&b""[..], b"half a te"] {
            let limit = Duration::from_millis(100);
            let started = Instant::now();
            let (mut event_loop, mut writer) = paste(limit)?;
            writer.write_all(sent)?;
            let pasted = wait_for_text(&mut event_loop)?;
            assert_eq!(pasted, Some((sent.to_vec(), ReadEnd::CutOff)));
            assert!((limit..PROMPTLY).contains(&started.elapsed()));

            let refused = writer.write(b"late").map_err(|error| error.kind());
            assert_eq!(refused, Err(ErrorKind::BrokenPipe));
        }
        Ok(())
    }

    #[test]
    fn a_slow_owner_that_keeps_writing_is_not_cut_off() -> anyhow::Result<()> {
        let limit = Duration::from_millis(500);
        let (mut event_loop, mut writer) = paste(limit)?;
        thread::spawn(move || {
            for _ in 0..8 {
                thread::sleep(limit / 5);
                writer.write_all(b"slow ")?;
            }
            std::io::Result::Ok(())
        });

        let started = Instant::now();
        let pasted = wait_for_text(&mut event_loop)?;
        assert_eq!(pasted, Some((b"slow ".repeat(8), ReadEnd::Complete)));
        assert!(started.elapsed() > limit);
        Ok(())
    }

    #[test]
    fn a_loop_that_was_busy_still_reads_an_owner_that_answered() -> anyhow::Result<()> {
        let limit = Duration::from_millis(50);
        let (mut event_loop, mut writer) = paste(limit)?;
        writer.write_all(b"text")?;
        drop(writer);
        thread::sleep(limit * 2);

        let pasted = wait_for_text(&mut event_loop)?;
        assert_eq!(pasted, Some((b"text".to_vec(), ReadEnd::Complete)));

        let idle = Instant::now();
        event_loop.dispatch(limit * 2, &mut None)?;
        assert!(idle.elapsed() >= limit * 2, "the timer outlived the read");
        Ok(())
    }
    #[test]
    fn a_turn_of_the_loop_takes_what_the_pipe_holds() -> anyhow::Result<()> {
        let text = vec![b'a'; 32 * 1024 * 1024];
        let (mut event_loop, mut writer) = paste(SILENCE_LIMIT)?;
        // Fill the pipe before each dispatch. Its capacity can be less than 64 KiB.
        rustix::io::ioctl_fionbio(&writer, true)?;
        let mut pasted = None;
        let mut sent = 0;
        let mut turns = 0;
        let capacity = writer.write(&text[..64 * 1024])?;
        assert!(capacity > 0);
        while sent < text.len() {
            let count = capacity.min(text.len() - sent);
            if sent != 0 {
                assert_eq!(writer.write(&text[sent..sent + count])?, count);
            }
            sent += count;
            event_loop.dispatch(PROMPTLY, &mut pasted)?;
            turns += 1;
        }
        drop(writer);
        event_loop.dispatch(PROMPTLY, &mut pasted)?;
        assert_eq!(turns, text.len().div_ceil(capacity));
        assert!(pasted == Some((text, ReadEnd::Complete)));
        Ok(())
    }

    #[test]
    fn a_slow_owner_does_not_block_the_loop() -> anyhow::Result<()> {
        let (mut event_loop, mut writer) = paste(SILENCE_LIMIT)?;
        let (resume, resumed) = mpsc::channel();
        thread::spawn(move || {
            writer.write_all(b"slow ")?;
            let _ = resumed.recv_timeout(PROMPTLY);
            writer.write_all(b"text")
        });

        let mut pasted = None;
        let started = Instant::now();
        for _ in 0..5 {
            event_loop.dispatch(Duration::from_millis(10), &mut pasted)?;
        }
        assert!(started.elapsed() < PROMPTLY);
        assert_eq!(pasted, None);

        resume.send(())?;
        while pasted.is_none() {
            event_loop.dispatch(PROMPTLY, &mut pasted)?;
        }
        assert_eq!(pasted, Some((b"slow text".to_vec(), ReadEnd::Complete)));
        Ok(())
    }
}
