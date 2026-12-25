use std::{
    io::{ErrorKind, Read, Write},
    os::unix::net::UnixStream,
};

use anyhow::Context;
use sctk::reexports::{
    calloop::{self, ping::make_ping},
    client::{Proxy, globals::registry_queue_init},
};

use super::*;
use crate::{WindowAttributes, wayland::event_loop::WaylandPlatform};

const PROMPTLY: Duration = Duration::from_secs(2);

const REGISTRY_ID: u32 = 2;
const FIRST_SYNC_ID: u32 = 3;
const SURFACE_FRAME: u32 = 3;
const PRESENTATION_FEEDBACK: u32 = 1;

/// The compositor's end of a render surface's socket. It keeps what each frame asks for and
/// answers a frame callback only when the test says so.
struct TestCompositor(UnixStream);

#[derive(Default)]
struct FrameRequests {
    callback_ids: Vec<u32>,
    feedbacks: usize,
}

impl TestCompositor {
    fn new() -> anyhow::Result<(Self, RenderSurface)> {
        let (client, socket) = UnixStream::pair()?;
        socket.set_nonblocking(true)?;
        let mut compositor = Self(socket);
        let globals = ["wl_compositor", "wl_shm", "xdg_wm_base", "wp_presentation"];
        for (name, interface) in (1..).zip(globals) {
            compositor.announce(name, interface)?;
        }
        compositor.answer_callback(FIRST_SYNC_ID, 0)?;

        let connection = Connection::from_socket(client)?;
        let (globals, queue) = registry_queue_init(&connection)?;
        let event_loop = calloop::EventLoop::try_new()?;
        let (waker, _) = make_ping()?;
        let mut platform = WaylandPlatform::new(
            connection,
            &globals,
            queue.handle(),
            event_loop.handle(),
            waker,
        )?;
        let window = platform.create_window(WindowAttributes::default());
        let window = platform.window_mut(window).context("no window")?;
        Ok((compositor, window.render_surface()?))
    }

    fn announce(&mut self, name: u32, interface: &str) -> std::io::Result<()> {
        let length = interface.len() + 1;
        let mut text = interface.as_bytes().to_vec();
        text.resize(length.next_multiple_of(4), 0);
        let mut arguments = vec![name, length as u32];
        arguments.extend(words(&text));
        arguments.push(1);
        self.send_first_event(REGISTRY_ID, &arguments)
    }

    fn answer_callback(&mut self, id: u32, milliseconds: u32) -> std::io::Result<()> {
        self.send_first_event(id, &[milliseconds])
    }

    /// Sends the event with opcode 0, the only kind these tests need.
    fn send_first_event(&mut self, object: u32, arguments: &[u32]) -> std::io::Result<()> {
        let size = 8 + 4 * arguments.len() as u32;
        for word in [&[object, size << 16], arguments].concat() {
            self.0.write_all(&word.to_ne_bytes())?;
        }
        Ok(())
    }

    /// What the frames of `surface` asked for since the last call.
    fn take_requests(&mut self, surface: &RenderSurface) -> anyhow::Result<FrameRequests> {
        let handle = &surface.handle;
        let presentation = handle.presentation.as_ref().context("no wp_presentation")?;
        let frame = (handle.wl_surface().id().protocol_id(), SURFACE_FRAME);
        let feedback = (presentation.id().protocol_id(), PRESENTATION_FEEDBACK);

        handle.connection().flush()?;
        let mut sent = Vec::new();
        match self.0.read_to_end(&mut sent) {
            Err(error) if error.kind() != ErrorKind::WouldBlock => return Err(error.into()),
            _ => {}
        }
        let sent: Vec<u32> = words(&sent).collect();
        let mut unread = sent.as_slice();
        let mut requests = FrameRequests::default();
        while let [object, size_and_opcode, first_argument, ..] = *unread {
            let request = (object, size_and_opcode & 0xffff);
            if request == frame {
                requests.callback_ids.push(first_argument);
            } else if request == feedback {
                requests.feedbacks += 1;
            }
            unread = &unread[(size_and_opcode >> 16) as usize / 4..];
        }
        Ok(requests)
    }
}

fn words(bytes: &[u8]) -> impl Iterator<Item = u32> {
    let (words, _) = bytes.as_chunks();
    words.iter().map(|word| u32::from_ne_bytes(*word))
}

#[test]
fn failed_frames_leave_one_frame_callback_that_paces_the_retry() -> anyhow::Result<()> {
    let (mut compositor, mut surface) = TestCompositor::new()?;
    for _ in 0..100 {
        surface.pre_present_notify();
        surface.present_failed();
        let timing = surface.wait_for_frame_within(PROMPTLY)?;
        assert!(timing.is_some_and(|timing| !timing.waited));
    }
    let requests = compositor.take_requests(&surface)?;
    assert_eq!(requests.callback_ids.len(), 1);
    assert_eq!(requests.feedbacks, 1);

    surface.pre_present_notify();
    assert_eq!(surface.wait_for_frame_within(Duration::ZERO)?, None);
    compositor.answer_callback(requests.callback_ids[0], 16)?;
    let timing = surface.wait_for_frame_within(PROMPTLY)?;
    assert_eq!(
        timing.and_then(|timing| timing.callback_time),
        Some(Duration::from_millis(16))
    );

    surface.pre_present_notify();
    let requests = compositor.take_requests(&surface)?;
    assert_eq!(requests.callback_ids.len(), 1);
    assert_eq!(requests.feedbacks, 1);
    Ok(())
}

#[test]
fn a_frame_drawn_before_the_callback_still_asks_when_it_is_shown() -> anyhow::Result<()> {
    let (mut compositor, mut surface) = TestCompositor::new()?;
    for _ in 0..3 {
        surface.pre_present_notify();
        surface.poll_frame()?;
    }
    let requests = compositor.take_requests(&surface)?;
    assert_eq!(requests.callback_ids.len(), 1);
    assert_eq!(requests.feedbacks, 3);
    Ok(())
}
