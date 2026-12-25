use std::{
    thread,
    time::{Duration, Instant},
};

use geometry::Point;
use graphics::RecordingBackend;
use input::PointerEvent;
use taffy_layout::TaffyEngine;
use view::{Listeners, View, bind, component};
use widgets::text;
use windowing::WindowEvent;

use super::WindowRunner;
use crate::AppConfig;

#[allow(dead_code)]
#[path = "../../tests/support/mod.rs"]
mod support;

use support::{ThrottledPlatform, wait_until};

fn counting_label() -> impl View {
    component(|cx| {
        let moves = cx.signal(0_usize);
        text(bind(move |rt| format!("Moves: {};", moves.get(rt))))
            .on_pointer_move(move |cx, _| moves.update(cx, |moves| *moves += 1))
    })
}

#[test]
fn the_semantic_tree_stays_current_while_the_display_wants_no_frames() -> anyhow::Result<()> {
    let mut platform = ThrottledPlatform::default();
    let mut window = WindowRunner::<RecordingBackend, _>::new(
        counting_label(),
        TaffyEngine::new(),
        AppConfig::new("Stalled"),
    )?;
    let epoch = Instant::now();
    window.open(&mut platform, epoch)?;
    assert!(wait_until(|| platform.presented() == 1));

    for moves in 1..=500 {
        let position = Point::new(5.0 + (moves % 2) as f32, 5.0);
        let moved = WindowEvent::PointerMove(PointerEvent::mouse(position));
        window.window_event(&mut platform, &moved);
        window.before_wait(&mut platform, epoch)?;
        let tree = window.ui.semantic_tree().to_string();
        assert!(
            tree.contains(&format!("Moves: {moves};")),
            "{moves}: {tree}"
        );
    }
    assert_eq!(platform.presented(), 1);
    Ok(())
}

const DELAY: Duration = Duration::from_millis(150);

fn label_that_waits() -> impl View {
    component(|cx| {
        let waited = cx.signal(false);
        text(bind(move |rt| format!("Waited: {};", waited.get(rt)))).on_pointer_move(
            move |cx, _| {
                cx.request_animation_frame_after(DELAY, move |cx, _| waited.set(cx, true));
            },
        )
    })
}

#[test]
fn a_window_sleeps_until_a_delayed_callback_is_due() -> anyhow::Result<()> {
    let mut platform = ThrottledPlatform::default();
    let mut window = WindowRunner::<RecordingBackend, _>::new(
        label_that_waits(),
        TaffyEngine::new(),
        AppConfig::new("Waiting"),
    )?;
    let epoch = Instant::now();
    window.open(&mut platform, epoch)?;
    assert_eq!(window.before_wait(&mut platform, epoch)?, None);
    thread::sleep(DELAY);

    let asked = Instant::now();
    let moved = WindowEvent::PointerMove(PointerEvent::mouse(Point::new(5.0, 5.0)));
    window.window_event(&mut platform, &moved);
    let wake = window.before_wait(&mut platform, epoch)?;
    let Some(wake) = wake.filter(|wake| *wake >= asked + DELAY) else {
        anyhow::bail!("wakes at {wake:?} for a delay asked for at {asked:?}");
    };
    assert!(!window.render_wakes_ui);

    thread::sleep(wake.saturating_duration_since(Instant::now()));
    assert_eq!(window.before_wait(&mut platform, epoch)?, None);
    let tree = window.ui.semantic_tree().to_string();
    assert!(tree.contains("Waited: true;"), "{tree}");
    Ok(())
}
