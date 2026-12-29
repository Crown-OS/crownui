use std::{
    thread::JoinHandle,
    time::{Duration, Instant},
};

use crossbeam_channel::{Receiver, Sender, TryRecvError};
use geometry::{Color, CornerShape};
use graphics::{CreateRenderer, GraphicsBackend, Renderer};
use view::StreamedFrame;
use windowing::{
    FrameTiming, FrameWaitStopper, PlatformSurface, SurfaceError, SurfaceGeometry, SurfaceState,
    Waker,
};

use crate::{
    FramePacing, batch::RenderBatch, frame_clock::FrameClock, render::RenderTree,
    render_inbox::RenderInbox, stream_inbox::StreamInbox,
};

/// How long the frame after a failed one waits; twice as long for each more that failed in a row.
const FAILED_FRAME_RETRY_DELAY: Duration = Duration::from_millis(250);

/// The longest wait of a renderer that keeps failing.
const LONGEST_RETRY_DELAY: Duration = Duration::from_secs(2);

/// How long the display may want no frame before the messages that came in meanwhile are applied.
const STALLED_DISPLAY_INTERVAL: Duration = Duration::from_secs(1);

/// Messages from the UI thread.
pub(crate) enum RenderMessage<T> {
    Batch(Box<RenderBatch<T>>),
    Viewport(SurfaceGeometry),
    Paused(bool),
    /// Whether the UI thread has animation-frame callbacks waiting, and so wants to be woken
    /// after each frame to run them in step with the display.
    AnimationFrames(bool),
    Shutdown,
}

/// Timings the render thread reports back for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RenderReport {
    pub(crate) frame: u64,
    pub(crate) record_us: u32,
    pub(crate) render_us: u32,
    /// The time the frame's animations were sampled at.
    pub(crate) sampled_at: Duration,
    /// The display's refresh interval, when the platform reports one.
    pub(crate) refresh: Option<Duration>,
}

/// How a window's render thread draws: the color it clears to, the curve of its rounded corners
/// and when it draws the next frame.
#[derive(Debug, Clone, Copy)]
pub(crate) struct RenderSettings {
    pub(crate) clear_color: Color,
    pub(crate) corners: CornerShape,
    pub(crate) pacing: FramePacing,
}

/// Wakes the UI thread when the render thread ends for any reason, so it sees
/// [`TryRecvError::Disconnected`] from [`RenderThread::try_report`].
struct WakeOnEnd(Waker);

impl Drop for WakeOnEnd {
    fn drop(&mut self) {
        (self.0)();
    }
}

/// The UI thread's handle to a running render thread.
pub(crate) struct RenderThread<T> {
    sender: Sender<RenderMessage<T>>,
    reports: Receiver<RenderReport>,
    stop_frame_wait: Option<FrameWaitStopper>,
    thread: Option<JoinHandle<()>>,
}

impl<T: Send + 'static> RenderThread<T> {
    /// Moves `surface` to a new thread that creates a `G` renderer for it and renders whatever the
    /// UI sends as `settings` say, running animations on its own clock. After each frame it wakes the UI thread through `waker`
    /// while the UI waits for animation frames.
    pub(crate) fn spawn<G, S>(
        mut surface: S,
        frames: Receiver<StreamedFrame>,
        settings: RenderSettings,
        epoch: Instant,
        waker: Waker,
    ) -> std::io::Result<Self>
    where
        G: GraphicsBackend<TextLayout = T> + CreateRenderer<S>,
        S: PlatformSurface,
    {
        let (sender, receiver) = crossbeam_channel::unbounded();
        let (report_sender, reports) = crossbeam_channel::bounded(256);
        let stop_frame_wait = surface.take_frame_wait_stopper();
        let thread = std::thread::Builder::new()
            .name("crownui-render".into())
            .spawn(move || {
                let waker = WakeOnEnd(waker);
                render_loop::<G, S>(
                    surface,
                    RenderInputs {
                        messages: receiver,
                        frames,
                    },
                    report_sender,
                    settings,
                    epoch,
                    &waker.0,
                )
            })?;
        Ok(Self {
            sender,
            reports,
            stop_frame_wait: Some(stop_frame_wait),
            thread: Some(thread),
        })
    }

    /// The next frame report, if one arrived; `Disconnected` once the render thread ended.
    pub(crate) fn try_report(&self) -> Result<RenderReport, TryRecvError> {
        self.reports.try_recv()
    }

    /// Sends a message; returns `false` when the render thread is gone.
    pub(crate) fn send(&self, message: RenderMessage<T>) -> bool {
        self.sender.send(message).is_ok()
    }
}

impl<T> Drop for RenderThread<T> {
    /// A surface whose output went away never gets the frame callback its render thread may be
    /// waiting for, so the wait is stopped before the join.
    fn drop(&mut self) {
        let _ = self.sender.send(RenderMessage::Shutdown);
        if let Some(stop_frame_wait) = self.stop_frame_wait.take() {
            stop_frame_wait();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// What the render thread listens to: UI updates, and live-image frames from any thread.
struct RenderInputs<T> {
    messages: Receiver<RenderMessage<T>>,
    frames: Receiver<StreamedFrame>,
}

fn render_loop<G, S>(
    mut surface: S,
    inputs: RenderInputs<G::TextLayout>,
    reports: Sender<RenderReport>,
    settings: RenderSettings,
    epoch: Instant,
    waker: &Waker,
) where
    G: GraphicsBackend + CreateRenderer<S>,
    S: PlatformSurface,
{
    let mut renderer = match G::create_renderer(&surface) {
        Ok(renderer) => renderer,
        Err(error) => {
            tracing::error!("CUI0402: could not create the renderer: {error}");
            return;
        }
    };
    renderer.set_corner_shape(settings.corners);
    let mut tree = RenderTree::new(settings.clear_color);
    let mut inbox = RenderInbox::default();
    let mut clock = FrameClock::default();
    let RenderInputs {
        messages: receiver,
        mut frames,
    } = inputs;
    let mut streams = StreamInbox::default();
    let mut failures_in_a_row = 0_u32;
    loop {
        if std::mem::take(&mut inbox.owes_wake) {
            waker();
        }
        let animating_ui = inbox.ui_waits_for_frames
            && inbox.has_viewport
            && !inbox.paused
            && settings.pacing == FramePacing::Display;
        // While the UI animates, its next batch lands right after each frame: sleeping until the
        // display wants a frame takes one wakeup per frame instead of two.
        let mut waited_for_display = None;
        if animating_ui {
            let timing = wait_for_display(
                &mut surface,
                &mut inbox,
                &receiver,
                &mut tree,
                &mut renderer,
                epoch,
            );
            match timing {
                Ok(timing) => waited_for_display = timing,
                Err(error) => return report_wait_end(&error),
            }
        }
        if !inbox.wants_frame(&tree) {
            crossbeam_channel::select! {
                recv(receiver) -> message => {
                    let Ok(message) = message else {
                        return;
                    };
                    if inbox
                        .receive(message, &mut tree, &mut renderer, epoch.elapsed())
                        .is_break()
                    {
                        return;
                    }
                }
                recv(frames) -> streamed => match streamed {
                    Ok(streamed) => streams.stash(streamed),
                    Err(_) => frames = crossbeam_channel::never(),
                },
            }
        }
        if inbox
            .drain(&receiver, &mut tree, &mut renderer, epoch.elapsed())
            .is_break()
        {
            return;
        }
        streams.take(&frames);
        inbox.dirty |= streams.changes(&tree);
        if !inbox.wants_frame(&tree) {
            continue;
        }
        let timing = match (waited_for_display, settings.pacing) {
            (Some(timing), _) => Ok(Some(timing)),
            (None, FramePacing::Display) => wait_for_display(
                &mut surface,
                &mut inbox,
                &receiver,
                &mut tree,
                &mut renderer,
                epoch,
            ),
            (None, FramePacing::Unpaced) => surface.poll_frame().map(Some),
        };
        let timing = match timing {
            Ok(Some(timing)) => timing,
            Ok(None) => continue,
            Err(error) => return report_wait_end(&error),
        };
        if inbox
            .drain(&receiver, &mut tree, &mut renderer, epoch.elapsed())
            .is_break()
        {
            return;
        }
        streams.take(&frames);
        streams.apply(&mut tree, &mut renderer);
        let now = clock.next(epoch.elapsed() + Duration::from_millis(1), timing);
        let record_started = Instant::now();
        let (composition, stats) = tree.prepare(now, &mut renderer);
        let record_us = crate::frame_stats::micros(record_started.elapsed());
        let frame = tree.frame_count();
        if frame <= 3 || frame.is_power_of_two() {
            tracing::debug!(
                frame,
                nodes = stats.nodes,
                recorded = stats.recorded,
                animating = stats.animating,
                "render frame"
            );
        }
        if let Some(state) = inbox.pending_surface.take() {
            surface.apply(&state);
        }
        surface.pre_present_notify();
        let render_started = Instant::now();
        let rendered = renderer.render(&composition);
        let _ = reports.try_send(RenderReport {
            frame,
            record_us,
            render_us: crate::frame_stats::micros(render_started.elapsed()),
            sampled_at: now,
            refresh: timing.refresh,
        });
        if inbox.ui_waits_for_frames {
            inbox.owes_wake = false;
            waker();
        }
        match rendered {
            Ok(()) => {
                inbox.has_presented = true;
                inbox.dirty = false;
                failures_in_a_row = 0;
            }
            Err(error) => {
                failures_in_a_row = failures_in_a_row.saturating_add(1);
                if failures_in_a_row.is_power_of_two() {
                    tracing::error!(failures_in_a_row, "CUI0404: frame failed: {error}");
                }
                surface.present_failed();
                inbox.dirty = true;
                let retry_at = Instant::now() + retry_delay(failures_in_a_row);
                if inbox
                    .drain_until(retry_at, &receiver, &mut tree, &mut renderer, epoch)
                    .is_break()
                {
                    return;
                }
            }
        }
    }
}

fn retry_delay(failures_in_a_row: u32) -> Duration {
    let doublings = failures_in_a_row.saturating_sub(1);
    (FAILED_FRAME_RETRY_DELAY * 2_u32.saturating_pow(doublings)).min(LONGEST_RETRY_DELAY)
}

/// Waits until the display wants a frame. While it wants none, as with the screen off, the
/// messages that arrive are applied, so they do not pile up; `None` once one of them paused the
/// window, which then has no frame to wait for.
fn wait_for_display<S: PlatformSurface, R: Renderer>(
    surface: &mut S,
    inbox: &mut RenderInbox,
    receiver: &Receiver<RenderMessage<R::TextLayout>>,
    tree: &mut RenderTree,
    renderer: &mut R,
    epoch: Instant,
) -> Result<Option<FrameTiming>, SurfaceError> {
    loop {
        if let Some(timing) = surface.wait_for_frame_within(STALLED_DISPLAY_INTERVAL)? {
            return Ok(Some(timing));
        }
        if inbox
            .drain(receiver, tree, renderer, epoch.elapsed())
            .is_break()
        {
            return Err(SurfaceError::Stopped);
        }
        tree.discard_unseen(renderer);
        inbox.dirty = true;
        if !inbox.wants_frame(tree) {
            return Ok(None);
        }
    }
}

fn report_wait_end(error: &SurfaceError) {
    match error {
        SurfaceError::Stopped => tracing::debug!("render thread stopped while waiting for a frame"),
        SurfaceError::Disconnected(_) => tracing::error!("CUI0403: surface lost: {error}"),
    }
}

/// Adds `next` to the state waiting for the next frame. Empty damage means the whole surface, so
/// merging it with some areas stays the whole surface.
pub(crate) fn merge_surface_state(pending: &mut Option<SurfaceState>, next: SurfaceState) {
    match pending {
        None => *pending = Some(next),
        Some(current) => {
            if next.geometry.is_some() {
                current.geometry = next.geometry;
            }
            if next.damage.is_empty() {
                current.damage.clear();
            } else if !current.damage.is_empty() {
                current.damage.extend(next.damage);
            }
            if next.material.is_some() {
                current.material = next.material;
            }
            if next.material_shapes.is_some() {
                current.material_shapes = next.material_shapes;
            }
            if next.input_region.is_some() {
                current.input_region = next.input_region;
            }
            if next.opaque_region.is_some() {
                current.opaque_region = next.opaque_region;
            }
            if next.keyboard.is_some() {
                current.keyboard = next.keyboard;
            }
        }
    }
}

#[cfg(test)]
mod tests;
