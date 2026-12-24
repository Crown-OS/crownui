use std::{
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use geometry::Point;
use graphics::RecordingBackend;
use input::{PointerButton, PointerEvent};
use runtime::{AppConfig, RunError, Runner};
use taffy_layout::TaffyEngine;
use view::{Listeners, Styled, View};
use widgets::vstack;
use windowing::{WindowEvent, WindowId, headless::HeadlessPlatform};

const WINDOW: WindowId = WindowId::from_raw(1);
const LONGER_THAN_A_LONG_PRESS: Duration = Duration::from_millis(700);

fn press_target(clicks: Arc<AtomicU32>, long_presses: Option<Arc<AtomicU32>>) -> impl View {
    let target = vstack(())
        .w_full()
        .h_full()
        .active(|style| style.opacity(0.5))
        .on_click(move |_, _| {
            clicks.fetch_add(1, Ordering::SeqCst);
        });
    match long_presses {
        Some(long_presses) => target.on_long_press(move |_, _| {
            long_presses.fetch_add(1, Ordering::SeqCst);
        }),
        None => target,
    }
}

fn started(
    root: impl View,
) -> Result<(Runner<RecordingBackend, TaffyEngine>, HeadlessPlatform), RunError> {
    let config = AppConfig::new("Press").size(100, 100);
    let mut runner = Runner::new(root, TaffyEngine::new(), config)?;
    let mut platform = HeadlessPlatform::default();
    platform.start(&mut runner);
    Ok((runner, platform))
}

fn primary(timestamp: Duration) -> PointerEvent {
    PointerEvent {
        button: Some(PointerButton::Primary),
        timestamp,
        ..PointerEvent::mouse(Point::new(50.0, 50.0))
    }
}

/// Event timestamps count from the compositor's clock, days ahead of the app's.
#[test]
fn a_still_press_becomes_a_long_press_while_it_is_held() -> Result<(), RunError> {
    let long_presses = Arc::new(AtomicU32::new(0));
    let view = press_target(Arc::default(), Some(long_presses.clone()));
    let (mut runner, mut platform) = started(view)?;
    let uptime = Duration::from_secs(5 * 24 * 60 * 60);
    platform.inject(WINDOW, WindowEvent::PointerDown(primary(uptime)));

    let pressed = Instant::now();
    while pressed.elapsed() < LONGER_THAN_A_LONG_PRESS {
        platform.run_until_idle(&mut runner);
        thread::sleep(Duration::from_millis(5));
    }

    assert_eq!(long_presses.load(Ordering::SeqCst), 1);
    Ok(())
}

/// The compositor's 32-bit millisecond timestamps start again from zero every 49.7 days.
#[test]
fn a_quick_click_counts_when_event_time_is_behind_the_app_clock() -> Result<(), RunError> {
    let clicks = Arc::new(AtomicU32::new(0));
    let (mut runner, mut platform) = started(press_target(clicks.clone(), None))?;
    thread::sleep(LONGER_THAN_A_LONG_PRESS);

    platform.inject(
        WINDOW,
        WindowEvent::PointerDown(primary(Duration::from_millis(1))),
    );
    platform.run_until_idle(&mut runner);
    platform.inject(
        WINDOW,
        WindowEvent::PointerUp(primary(Duration::from_millis(60))),
    );
    platform.run_until_idle(&mut runner);

    assert_eq!(clicks.load(Ordering::SeqCst), 1);
    Ok(())
}
