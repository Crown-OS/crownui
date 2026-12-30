use std::{
    fs::File,
    io::{self, ErrorKind, Write},
    time::Duration,
};

use rustix::{
    event::{PollFd, PollFlags, poll},
    io::{ioctl_fionbio, retry_on_intr},
    time::Timespec,
};

/// How long a reader may leave its pipe full before the write ends.
const STALL_LIMIT: Duration = Duration::from_secs(5);

/// Writes into a pipe and waits for the reader to make room, but fails with
/// [`ErrorKind::TimedOut`] when it makes none for [`STALL_LIMIT`].
pub(crate) struct TimedWriter {
    pipe: File,
    limit: Duration,
}

impl TimedWriter {
    pub(crate) fn new(pipe: File) -> io::Result<Self> {
        Self::with_limit(pipe, STALL_LIMIT)
    }

    fn with_limit(pipe: File, limit: Duration) -> io::Result<Self> {
        ioctl_fionbio(&pipe, true)?;
        Ok(Self { pipe, limit })
    }

    fn wait_for_room(&self) -> io::Result<()> {
        let limit = Timespec::try_from(self.limit).ok();
        let mut room = [PollFd::new(&self.pipe, PollFlags::OUT)];
        match retry_on_intr(|| poll(&mut room, limit.as_ref()))? {
            0 => Err(ErrorKind::TimedOut.into()),
            _ => Ok(()),
        }
    }
}

impl Write for TimedWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        loop {
            match self.pipe.write(bytes) {
                Err(error) if error.kind() == ErrorKind::WouldBlock => self.wait_for_room()?,
                result => return result,
            }
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        self.pipe.flush()
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{PipeReader, Read},
        os::fd::OwnedFd,
        thread,
        time::Instant,
    };

    use super::*;

    const PIPE_BYTES: usize = 64 * 1024;

    fn pipe(limit: Duration) -> io::Result<(PipeReader, TimedWriter)> {
        let (reader, writer) = io::pipe()?;
        let writer = TimedWriter::with_limit(File::from(OwnedFd::from(writer)), limit)?;
        Ok((reader, writer))
    }

    #[test]
    fn a_reader_that_never_reads_ends_the_write() -> anyhow::Result<()> {
        let limit = Duration::from_millis(100);
        let (_reader, mut writer) = pipe(limit)?;

        let started = Instant::now();
        let written = writer.write_all(&vec![0; 4 * PIPE_BYTES]);
        assert_eq!(
            written.map_err(|error| error.kind()),
            Err(ErrorKind::TimedOut)
        );
        assert!(started.elapsed() >= limit);
        Ok(())
    }

    #[test]
    fn a_slow_reader_that_keeps_reading_gets_everything() -> anyhow::Result<()> {
        let limit = Duration::from_millis(500);
        let (mut reader, mut writer) = pipe(limit)?;
        let sent: Vec<u8> = (0..8 * PIPE_BYTES).map(|index| index as u8).collect();
        let expected = sent.clone();
        let started = Instant::now();
        let writing = thread::spawn(move || writer.write_all(&sent));

        let mut received = Vec::new();
        let mut chunk = vec![0; PIPE_BYTES];
        while received.len() < expected.len() {
            thread::sleep(limit / 5);
            let read = reader.read(&mut chunk)?;
            assert_ne!(read, 0, "the writer gave up");
            received.extend_from_slice(&chunk[..read]);
        }
        assert!(received == expected);
        assert!(started.elapsed() > limit);
        assert!(writing.join().is_ok_and(|written| written.is_ok()));
        Ok(())
    }
}
