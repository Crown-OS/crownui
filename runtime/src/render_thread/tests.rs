use std::{
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use geometry::{CornerShape, Rect, TRANSPARENT};
use graphics::{
    CreateRenderer, GraphicsBackend, GraphicsError, ImageId, RecordingBackend, RecordingRenderer,
    RecordingTextLayout, RecordingTextSystem, StreamFrame,
};
use view::{NodeKey, RenderContent, RenderOp, StreamedFrame};
use windowing::{
    FrameTiming, FrameWaitStopper, PlatformSurface, SurfaceError, SurfaceGeometry, SurfaceState,
    dpi::{LogicalSize, ScaleFactor},
};

use super::{
    FAILED_FRAME_RETRY_DELAY, RenderMessage, RenderSettings, RenderThread, merge_surface_state,
};
use crate::{FramePacing, RenderBatch};

const PROMPTLY: Duration = Duration::from_secs(2);

#[test]
fn merged_states_damage_everything_when_one_of_them_does() {
    let left = Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
    let right = Rect::from_xywh(20.0, 0.0, 10.0, 10.0);
    let merged = |damages: [Vec<Rect>; 2]| {
        let mut pending = None;
        for damage in damages {
            let state = SurfaceState {
                damage,
                ..SurfaceState::default()
            };
            merge_surface_state(&mut pending, state);
        }
        pending.map(|state| state.damage)
    };
    assert_eq!(merged([vec![left], vec![right]]), Some(vec![left, right]));
    assert_eq!(merged([vec![left], Vec::new()]), Some(Vec::new()));
    assert_eq!(merged([Vec::new(), vec![right]]), Some(Vec::new()));
}

/// A surface on a gone output: after `frames_before_output_loss` frames its frame callbacks
/// never come, and only its stopper ends the wait.
struct SurfaceOnRemovedOutput {
    frames_before_output_loss: usize,
    waiting: mpsc::Sender<()>,
    stop: mpsc::Receiver<()>,
    stopper: mpsc::Sender<()>,
}

impl SurfaceOnRemovedOutput {
    fn new(frames_before_output_loss: usize) -> (Self, mpsc::Receiver<()>) {
        let (waiting, waits) = mpsc::channel();
        let (stopper, stop) = mpsc::channel();
        let surface = Self {
            frames_before_output_loss,
            waiting,
            stop,
            stopper,
        };
        (surface, waits)
    }
}

impl PlatformSurface for SurfaceOnRemovedOutput {
    fn pre_present_notify(&mut self) {}

    fn wait_for_frame(&mut self) -> Result<FrameTiming, SurfaceError> {
        if let Some(remaining) = self.frames_before_output_loss.checked_sub(1) {
            self.frames_before_output_loss = remaining;
            return Ok(FrameTiming::default());
        }
        let _ = self.waiting.send(());
        let _ = self.stop.recv();
        Err(SurfaceError::Stopped)
    }

    fn apply(&mut self, _: &SurfaceState) {}

    fn take_frame_wait_stopper(&mut self) -> FrameWaitStopper {
        let stopper = self.stopper.clone();
        Box::new(move || {
            let _ = stopper.send(());
        })
    }
}

type TextLayout = <RecordingBackend as GraphicsBackend>::TextLayout;

/// Starts a render thread on `surface`, sends `messages`, and drops the thread once it waits
/// for a frame that never comes. Returns how long the drop took, or `None` when the thread
/// never waited or the drop did not return in time.
fn drop_while_waiting_for_a_lost_frame(
    frames_before_output_loss: usize,
    messages: impl FnOnce() -> Vec<RenderMessage<TextLayout>> + Send + 'static,
) -> Option<Duration> {
    let (dropped_sender, dropped) = mpsc::channel();
    thread::spawn(move || {
        let (surface, waits) = SurfaceOnRemovedOutput::new(frames_before_output_loss);
        let settings = RenderSettings {
            clear_color: TRANSPARENT,
            corners: CornerShape::default(),
            pacing: FramePacing::Display,
        };
        let Ok(render) = RenderThread::spawn::<RecordingBackend, _>(
            surface,
            crossbeam_channel::never(),
            settings,
            Instant::now(),
            Box::new(|| {}),
        ) else {
            return;
        };
        for message in messages() {
            render.send(message);
        }
        if waits.recv_timeout(PROMPTLY).is_err() {
            return;
        }
        let drop_started = Instant::now();
        drop(render);
        let _ = dropped_sender.send(drop_started.elapsed());
    });
    dropped.recv_timeout(PROMPTLY).ok()
}

fn viewport() -> RenderMessage<TextLayout> {
    RenderMessage::Viewport(SurfaceGeometry {
        size: LogicalSize::new(64, 32),
        scale: ScaleFactor::IDENTITY,
    })
}

#[test]
fn dropping_a_render_thread_waiting_to_draw_a_frame_joins_promptly() {
    let took = drop_while_waiting_for_a_lost_frame(0, || vec![viewport()]);
    assert!(took.is_some_and(|took| took < PROMPTLY), "{took:?}");
}

#[test]
fn dropping_a_render_thread_pacing_ui_animation_joins_promptly() {
    let took = drop_while_waiting_for_a_lost_frame(1, || {
        vec![viewport(), RenderMessage::AnimationFrames(true)]
    });
    assert!(took.is_some_and(|took| took < PROMPTLY), "{took:?}");
}

/// A surface on a screen that is off: after one frame the display wants no more of them.
struct SurfaceOnSleepingScreen {
    presented: bool,
    stop: mpsc::Receiver<()>,
    stopper: mpsc::Sender<()>,
}

impl PlatformSurface for SurfaceOnSleepingScreen {
    fn pre_present_notify(&mut self) {
        self.presented = true;
    }

    fn wait_for_frame(&mut self) -> Result<FrameTiming, SurfaceError> {
        self.wait_for_frame_within(Duration::MAX)
            .map(Option::unwrap_or_default)
    }

    fn wait_for_frame_within(
        &mut self,
        limit: Duration,
    ) -> Result<Option<FrameTiming>, SurfaceError> {
        if !self.presented {
            return Ok(Some(FrameTiming::default()));
        }
        match self.stop.recv_timeout(limit) {
            Err(mpsc::RecvTimeoutError::Timeout) => Ok(None),
            _ => Err(SurfaceError::Stopped),
        }
    }

    fn apply(&mut self, _: &SurfaceState) {}

    fn take_frame_wait_stopper(&mut self) -> FrameWaitStopper {
        let stopper = self.stopper.clone();
        Box::new(move || {
            let _ = stopper.send(());
        })
    }
}

#[test]
fn messages_do_not_pile_up_while_the_screen_is_off() -> std::io::Result<()> {
    let (stopper, stop) = mpsc::channel();
    let surface = SurfaceOnSleepingScreen {
        presented: false,
        stop,
        stopper,
    };
    let render = RenderThread::spawn::<RecordingBackend, _>(
        surface,
        crossbeam_channel::never(),
        RenderSettings {
            clear_color: TRANSPARENT,
            corners: CornerShape::default(),
            pacing: FramePacing::Display,
        },
        Instant::now(),
        Box::new(|| {}),
    )?;
    render.send(viewport());
    assert!(render.reports.recv_timeout(PROMPTLY).is_ok());
    render.send(viewport());
    thread::sleep(Duration::from_millis(100));
    for _ in 0..50 {
        render.send(viewport());
    }
    thread::sleep(2 * super::STALLED_DISPLAY_INTERVAL);
    assert!(render.sender.is_empty());
    Ok(())
}

/// A recording backend whose first `COUNT` frames fail.
struct FailsFrames<const COUNT: u32>;

type FirstFrameFails = FailsFrames<1>;
type EveryFrameFails = FailsFrames<{ u32::MAX }>;

impl<const COUNT: u32> GraphicsBackend for FailsFrames<COUNT> {
    type TextLayout = RecordingTextLayout;
    type TextSystem = RecordingTextSystem;
    type Renderer = RecordingRenderer;

    fn create_text_system() -> Result<RecordingTextSystem, GraphicsError> {
        Ok(RecordingTextSystem)
    }
}

impl<S, const COUNT: u32> CreateRenderer<S> for FailsFrames<COUNT> {
    fn create_renderer(_: &S) -> Result<RecordingRenderer, GraphicsError> {
        let mut renderer = RecordingRenderer::default();
        renderer.fail_next_frames(COUNT);
        Ok(renderer)
    }
}

/// Like a Wayland surface, it gets a frame callback only for a frame that was presented.
#[derive(Default)]
struct UnmappedSurface {
    frame_pending: bool,
}

impl PlatformSurface for UnmappedSurface {
    fn pre_present_notify(&mut self) {
        self.frame_pending = true;
    }

    fn present_failed(&mut self) {
        self.frame_pending = false;
    }

    fn wait_for_frame(&mut self) -> Result<FrameTiming, SurfaceError> {
        if self.frame_pending {
            return Err(SurfaceError::Stopped);
        }
        Ok(FrameTiming::default())
    }

    fn apply(&mut self, _: &SurfaceState) {}
}

fn spawn<G>() -> std::io::Result<RenderThread<TextLayout>>
where
    G: GraphicsBackend<TextLayout = TextLayout> + CreateRenderer<UnmappedSurface>,
{
    RenderThread::spawn::<G, _>(
        UnmappedSurface::default(),
        crossbeam_channel::never(),
        RenderSettings {
            clear_color: TRANSPARENT,
            corners: CornerShape::default(),
            pacing: FramePacing::Display,
        },
        Instant::now(),
        Box::new(|| {}),
    )
}

#[test]
fn a_renderer_that_keeps_failing_is_tried_less_and_less_often() -> std::io::Result<()> {
    let render = spawn::<EveryFrameFails>()?;
    render.send(viewport());
    thread::sleep(8 * FAILED_FRAME_RETRY_DELAY);
    let attempts = render.reports.try_iter().count();
    assert!((2..=5).contains(&attempts), "{attempts} attempts");
    Ok(())
}

#[test]
fn each_failure_in_a_row_doubles_the_retry_delay_up_to_a_limit() {
    let delays = [1, 2, 3, 4, 5, u32::MAX].map(|failures| super::retry_delay(failures).as_millis());
    assert_eq!(delays, [250, 500, 1000, 2000, 2000, 2000]);
}

#[test]
fn dropping_a_render_thread_between_retries_does_not_wait_for_the_next_one() -> std::io::Result<()>
{
    let render = spawn::<EveryFrameFails>()?;
    render.send(viewport());
    assert!(render.reports.recv_timeout(PROMPTLY).is_ok());
    let drop_started = Instant::now();
    drop(render);
    let took = drop_started.elapsed();
    assert!(took < FAILED_FRAME_RETRY_DELAY / 2, "{took:?}");
    Ok(())
}

#[test]
fn a_hidden_window_whose_first_frame_fails_draws_again_until_it_maps() -> std::io::Result<()> {
    let render = spawn::<FirstFrameFails>()?;
    render.send(RenderMessage::Paused(true));
    render.send(viewport());

    let next_frame = || {
        render
            .reports
            .recv_timeout(PROMPTLY)
            .map(|report| report.frame)
    };
    assert_eq!(next_frame(), Ok(1));
    assert_eq!(next_frame(), Ok(2));
    render.send(RenderMessage::AnimationFrames(false));
    assert!(
        render.reports.recv_timeout(2 * FAILED_FRAME_RETRY_DELAY)
            == Err(crossbeam_channel::RecvTimeoutError::Timeout),
        "a mapped window that is hidden does not draw"
    );
    Ok(())
}

type Pushes = crossbeam_channel::Sender<StreamedFrame>;

/// A render thread that has drawn its first frame, and the way to push live-image frames to it.
fn drawn_window() -> anyhow::Result<(RenderThread<TextLayout>, Pushes)> {
    let (pushes, frames) = crossbeam_channel::unbounded();
    let render = RenderThread::spawn::<RecordingBackend, _>(
        UnmappedSurface::default(),
        frames,
        RenderSettings {
            clear_color: TRANSPARENT,
            corners: CornerShape::default(),
            pacing: FramePacing::Unpaced,
        },
        Instant::now(),
        Box::new(|| {}),
    )?;
    render.send(viewport());
    render.reports.recv_timeout(PROMPTLY)?;
    Ok((render, pushes))
}

const LIVE_IMAGE: ImageId = ImageId(7);

fn push_frame(pushes: &Pushes) -> anyhow::Result<()> {
    pushes.send(StreamedFrame {
        image: LIVE_IMAGE,
        frame: StreamFrame::new(1, 1, vec![0; 4])?,
    })?;
    Ok(())
}

#[test]
fn frames_of_a_live_image_nothing_shows_draw_nothing() -> anyhow::Result<()> {
    let (render, pushes) = drawn_window()?;
    for _ in 0..20 {
        push_frame(&pushes)?;
        thread::sleep(Duration::from_millis(5));
    }
    thread::sleep(Duration::from_millis(100));
    assert_eq!(render.reports.try_iter().count(), 0);
    Ok(())
}

#[test]
fn each_frame_of_a_live_image_that_shows_is_drawn() -> anyhow::Result<()> {
    let (render, pushes) = drawn_window()?;
    let preview = NodeKey(1);
    render.send(RenderMessage::Batch(Box::new(RenderBatch {
        ops: vec![
            RenderOp::SetRoot(preview),
            RenderOp::Content(preview, RenderContent::Image(LIVE_IMAGE)),
        ],
        text_uploads: Vec::new(),
        text_releases: Vec::new(),
        images: Vec::new(),
        image_releases: Vec::new(),
        surface: None,
    })));
    render.reports.recv_timeout(PROMPTLY)?;
    for _ in 0..3 {
        push_frame(&pushes)?;
        render.reports.recv_timeout(PROMPTLY)?;
    }
    Ok(())
}
