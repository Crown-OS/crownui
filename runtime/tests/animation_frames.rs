use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use graphics::{
    BoundaryId, Composition, CreateRenderer, DrawList, GraphicsBackend, GraphicsError, ImageId,
    RecordingBackend, RecordingRenderer, RecordingTextLayout, RecordingTextSystem, Renderer,
    StreamFrame, TextLayoutId,
};
use reactive::Signal;
use runtime::{AppConfig, RunError, Runner};
use taffy_layout::TaffyEngine;
use view::{Cx, Styled, View, component};
use widgets::vstack;
use windowing::{
    ApplicationHandler, Visibility, WindowEvent, WindowId, headless::HeadlessPlatform,
};

const WINDOW: WindowId = WindowId::from_raw(1);
const SLOW_RENDER: Duration = Duration::from_millis(120);

fn turn(cx: &mut Cx, angle: Signal<f32>, frames: Arc<AtomicU32>) {
    cx.request_animation_frame(move |cx, now| {
        frames.fetch_add(1, Ordering::SeqCst);
        angle.set(cx, now.as_secs_f32() * 90.0);
        turn(cx, angle, frames);
    });
}

fn spinner(frames: Arc<AtomicU32>) -> impl View {
    component(move |cx| {
        let angle = cx.signal(0.0_f32);
        turn(cx, angle, frames);
        vstack(()).size(24.0).rotate(angle)
    })
}

struct Spinning<G: GraphicsBackend> {
    runner: Runner<G, TaffyEngine>,
    platform: HeadlessPlatform,
    frames: Arc<AtomicU32>,
}

impl<G: GraphicsBackend> Spinning<G>
where
    Runner<G, TaffyEngine>: ApplicationHandler<HeadlessPlatform>,
{
    fn start() -> Result<Self, RunError> {
        let frames = Arc::new(AtomicU32::new(0));
        let config = AppConfig::new("Spinner");
        let mut runner = Runner::new(spinner(frames.clone()), TaffyEngine::new(), config)?;
        let mut platform = HeadlessPlatform::default();
        platform.start(&mut runner);
        Ok(Self {
            runner,
            platform,
            frames,
        })
    }

    fn show(&mut self, visibility: Visibility) {
        let event = WindowEvent::Visibility {
            visibility,
            thumbnail_scale: 0.0,
        };
        self.platform.inject(WINDOW, event);
    }

    /// Runs the app for `time`; returns how many animation frames ran.
    fn frames_within(&mut self, time: Duration) -> u32 {
        let before = self.frames.load(Ordering::SeqCst);
        let started = Instant::now();
        while started.elapsed() < time {
            self.platform.run_until_idle(&mut self.runner);
            thread::sleep(Duration::from_millis(2));
        }
        self.frames.load(Ordering::SeqCst) - before
    }
}

#[test]
fn animation_frames_nearly_stop_while_the_window_is_hidden() -> Result<(), RunError> {
    let mut app = Spinning::<RecordingBackend>::start()?;
    app.show(Visibility::Hidden);
    let hidden = app.frames_within(Duration::from_millis(800));
    app.show(Visibility::Visible);
    let shown = app.frames_within(Duration::from_millis(400));

    assert!(hidden <= 2, "{hidden} frames ran while hidden");
    assert!(shown > 4, "only {shown} frames ran once shown again");
    Ok(())
}

#[test]
fn a_slow_renderer_gets_one_animation_frame_per_presented_frame() -> Result<(), RunError> {
    let mut app = Spinning::<SlowBackend>::start()?;
    let time = SLOW_RENDER * 10;
    let ran = app.frames_within(time);

    assert!(ran >= 2, "the animation stalled after {ran} frames");
    assert!(ran <= 13, "{ran} frames ran in the time of 10 renders");
    Ok(())
}

/// A renderer that takes [`SLOW_RENDER`] for each frame.
struct SlowBackend;

#[derive(Default)]
struct SlowRenderer(RecordingRenderer);

impl GraphicsBackend for SlowBackend {
    type TextLayout = RecordingTextLayout;
    type TextSystem = RecordingTextSystem;
    type Renderer = SlowRenderer;

    fn create_text_system() -> Result<RecordingTextSystem, GraphicsError> {
        Ok(RecordingTextSystem)
    }
}

impl<S> CreateRenderer<S> for SlowBackend {
    fn create_renderer(_: &S) -> Result<SlowRenderer, GraphicsError> {
        Ok(SlowRenderer::default())
    }
}

impl Renderer for SlowRenderer {
    type TextLayout = RecordingTextLayout;

    fn set_viewport(&mut self, width: u32, height: u32, scale: f32) {
        self.0.set_viewport(width, height, scale);
    }

    fn upload_text(&mut self, id: TextLayoutId, layout: RecordingTextLayout) {
        self.0.upload_text(id, layout);
    }

    fn release_text(&mut self, id: TextLayoutId) {
        self.0.release_text(id);
    }

    fn upload_image(
        &mut self,
        id: ImageId,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<(), GraphicsError> {
        self.0.upload_image(id, width, height, rgba)
    }

    fn replace_image(&mut self, id: ImageId, frame: StreamFrame) -> Result<(), GraphicsError> {
        self.0.replace_image(id, frame)
    }

    fn release_image(&mut self, id: ImageId) {
        self.0.release_image(id);
    }

    fn record_boundary(&mut self, id: BoundaryId, list: &DrawList) {
        self.0.record_boundary(id, list);
    }

    fn release_boundary(&mut self, id: BoundaryId) {
        self.0.release_boundary(id);
    }

    fn render(&mut self, composition: &Composition) -> Result<(), GraphicsError> {
        thread::sleep(SLOW_RENDER);
        self.0.render(composition)
    }
}
