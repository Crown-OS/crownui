use std::{
    thread,
    time::{Duration, Instant},
};

use graphics::{
    CreateRenderer, GraphicsBackend, GraphicsError, RecordingRenderer, RecordingTextLayout,
    RecordingTextSystem,
};
use runtime::{AppConfig, RunError, Runner};
use taffy_layout::TaffyEngine;
use widgets::text;
use windowing::headless::HeadlessPlatform;

const PATIENCE: Duration = Duration::from_secs(3);

/// A machine whose GPU cannot be used; finding that out takes a moment, as it does with a driver.
struct NoGpu;

impl GraphicsBackend for NoGpu {
    type TextLayout = RecordingTextLayout;
    type TextSystem = RecordingTextSystem;
    type Renderer = RecordingRenderer;

    fn create_text_system() -> Result<RecordingTextSystem, GraphicsError> {
        Ok(RecordingTextSystem)
    }
}

impl<S> CreateRenderer<S> for NoGpu {
    fn create_renderer(_: &S) -> Result<RecordingRenderer, GraphicsError> {
        thread::sleep(Duration::from_millis(100));
        Err(GraphicsError::Initialization("no GPU".into()))
    }
}

#[test]
fn an_app_without_a_renderer_ends_with_an_error() -> Result<(), RunError> {
    let mut runner =
        Runner::<NoGpu, _>::new(text("Idle"), TaffyEngine::new(), AppConfig::new("No GPU"))?;
    let mut platform = HeadlessPlatform::default();
    platform.start(&mut runner);

    let started = Instant::now();
    while !platform.exiting() && started.elapsed() < PATIENCE {
        platform.run_until_idle(&mut runner);
        thread::sleep(Duration::from_millis(10));
    }

    assert!(platform.exiting(), "the app keeps running without a window");
    assert!(runner.take_failure().is_some());
    Ok(())
}
