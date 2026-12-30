use std::{
    fs::File,
    io::{ErrorKind, Read, Write},
    os::fd::OwnedFd,
    sync::mpsc,
};

use sctk::{
    data_device_manager::{ReadPipe, WritePipe},
    reexports::calloop::{LoopHandle, PostAction},
};

use crate::wayland::{event_loop::WaylandPlatform, util::timed_writer::TimedWriter};

/// What a Linux pipe holds by default. Each turn of the loop reads once: a second read waits when
/// the writer is slow, because the pipe is blocking.
const READ_CHUNK_BYTES: usize = 64 * 1024;

impl WaylandPlatform {
    /// Reads `pipe` to its end without blocking the loop, then hands the bytes to `done`.
    /// Returns `false`, without calling `done`, when the pipe cannot be watched.
    pub(crate) fn read_pipe(
        &mut self,
        pipe: ReadPipe,
        done: impl FnOnce(&mut Self, Vec<u8>) + 'static,
    ) -> bool {
        read_to_end(&self.loop_handle, pipe, done)
    }
}

fn read_to_end<State>(
    loop_handle: &LoopHandle<'static, State>,
    pipe: ReadPipe,
    done: impl FnOnce(&mut State, Vec<u8>) + 'static,
) -> bool {
    let mut contents = Vec::new();
    let mut done = Some(done);
    let inserted = loop_handle.insert_source(pipe, move |_, file, state| {
        let mut chunk = [0; READ_CHUNK_BYTES];
        let mut reader: &File = file;
        match reader.read(&mut chunk) {
            Err(error)
                if matches!(error.kind(), ErrorKind::Interrupted | ErrorKind::WouldBlock) =>
            {
                PostAction::Continue
            }
            Ok(0) | Err(_) => {
                if let Some(done) = done.take() {
                    done(state, std::mem::take(&mut contents));
                }
                PostAction::Remove
            }
            Ok(read) => {
                contents.extend_from_slice(&chunk[..read]);
                PostAction::Continue
            }
        }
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
    use std::{
        io::PipeWriter,
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    use sctk::reexports::calloop::EventLoop;

    use super::*;

    const PROMPTLY: Duration = Duration::from_secs(2);

    type Pasted = Option<Vec<u8>>;

    /// A loop that reads a pipe, and the end that the clipboard's owner writes into.
    fn paste() -> anyhow::Result<(EventLoop<'static, Pasted>, PipeWriter)> {
        let (reader, writer) = std::io::pipe()?;
        let event_loop = EventLoop::try_new()?;
        let reading = read_to_end(
            &event_loop.handle(),
            OwnedFd::from(reader).into(),
            |pasted: &mut Pasted, text| *pasted = Some(text),
        );
        assert!(reading);
        Ok((event_loop, writer))
    }

    #[test]
    fn a_turn_of_the_loop_takes_what_the_pipe_holds() -> anyhow::Result<()> {
        let text = vec![b'a'; 32 * 1024 * 1024];
        let (mut event_loop, mut writer) = paste()?;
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
        assert!(pasted == Some(text));
        Ok(())
    }

    #[test]
    fn a_slow_owner_does_not_block_the_loop() -> anyhow::Result<()> {
        let (mut event_loop, mut writer) = paste()?;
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
        assert_eq!(pasted, Some(b"slow text".to_vec()));
        Ok(())
    }
}
