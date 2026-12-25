//! The order in which a window that agreed to close is taken apart.

#[allow(dead_code)]
mod support;

use graphics::RecordingBackend;
use runtime::{AppConfig, Runner};
use support::{ThrottledPlatform, wait_until};
use taffy_layout::TaffyEngine;
use widgets::text;
use windowing::{ApplicationHandler, WindowEvent, WindowId};

/// A frame presented after the platform destroyed the window's roles has the wrong size, or none.
#[test]
fn the_render_thread_is_gone_before_the_platform_closes_its_window() -> anyhow::Result<()> {
    let mut platform = ThrottledPlatform::default();
    let mut runner = Runner::<RecordingBackend, TaffyEngine>::new(
        text("Closing"),
        TaffyEngine::new(),
        AppConfig::new("Closing"),
    )?;
    runner.resumed(&mut platform);
    assert!(wait_until(|| platform.presented() == 1));

    runner.window_event(
        &mut platform,
        WindowId::from_raw(1),
        WindowEvent::CloseRequested,
    );
    assert_eq!(platform.closed_while_drawing, [false]);
    Ok(())
}
