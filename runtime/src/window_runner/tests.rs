use std::time::Instant;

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
