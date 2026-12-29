//! How often a window wakes while the display asks it for no frames.

#[allow(dead_code)]
mod support;

use std::{thread, time::Duration};

use geometry::Point;
use graphics::RecordingBackend;
use input::PointerEvent;
use runtime::{AppConfig, Runner};
use support::{ThrottledPlatform, wait_until};
use taffy_layout::TaffyEngine;
use view::{Listeners, bind, component};
use widgets::text;
use windowing::{ApplicationHandler, Visibility, WindowEvent, WindowId};

const WATCHED: Duration = Duration::from_millis(3_200);

#[test]
fn only_a_window_with_something_to_draw_wakes_for_a_stalled_display() -> anyhow::Result<()> {
    let label = component(|cx| {
        let position = cx.signal(0.0f32);
        text(bind(move |rt| format!("Position: {}", position.get(rt))))
            .on_pointer_move(move |cx, event| position.set(cx, event.position.x))
    });
    let mut platform = ThrottledPlatform::default();
    let mut runner = Runner::<RecordingBackend, TaffyEngine>::new(
        label,
        TaffyEngine::new(),
        // Only the display may wake this test. A running screen reader also sends a wake.
        AppConfig::new("Stalled").accessibility(false),
    )?;
    runner.resumed(&mut platform);
    let window = WindowId::from_raw(1);
    let mut send = |platform: &mut ThrottledPlatform, event| {
        runner.window_event(platform, window, event);
        runner.about_to_wait(platform);
    };
    let waits_while_watched = |platform: &ThrottledPlatform| {
        let before = platform.waits();
        thread::sleep(WATCHED);
        platform.waits() - before
    };
    let move_to = |x| WindowEvent::PointerMove(PointerEvent::mouse(Point::new(x, 5.0)));
    assert!(wait_until(|| platform.presented() == 1));
    send(&mut platform, move_to(5.0));
    platform.send_frame_callback()?;
    assert!(wait_until(|| platform.presented() == 2));
    thread::sleep(Duration::from_millis(100));

    let idle = waits_while_watched(&platform);
    send(&mut platform, move_to(6.0));
    let waiting_to_draw = waits_while_watched(&platform);
    let hidden = WindowEvent::Visibility {
        visibility: Visibility::Hidden,
        thumbnail_scale: 0.0,
    };
    send(&mut platform, hidden);
    thread::sleep(Duration::from_millis(1_500));
    let paused = waits_while_watched(&platform);

    println!(
        "waits in {WATCHED:?}: idle {idle}, waiting to draw {waiting_to_draw}, hidden {paused}"
    );
    assert_eq!(idle, 0);
    assert!((2..=4).contains(&waiting_to_draw), "{waiting_to_draw}");
    assert_eq!(paused, 0);
    assert_eq!(platform.wakes(), 0);
    Ok(())
}
