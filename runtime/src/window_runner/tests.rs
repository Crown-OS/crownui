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
        AppConfig::new("Stalled").accessibility(false),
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

#[test]
fn repeated_resume_preserves_the_same_window_and_mounted_state() -> anyhow::Result<()> {
    use windowing::headless::HeadlessPlatform;
    let mut platform = HeadlessPlatform::default();
    let mut window = WindowRunner::<RecordingBackend, _>::new(
        counting_label(),
        TaffyEngine::new(),
        AppConfig::new("Lifecycle").accessibility(false),
    )?;
    let epoch = Instant::now();
    let id = window.open(&mut platform, epoch)?;
    window.window_event(
        &mut platform,
        &WindowEvent::PointerMove(PointerEvent::mouse(Point::new(5.0, 5.0))),
    );
    window.before_wait(&mut platform, epoch)?;
    for _ in 0..3 {
        assert_eq!(window.open(&mut platform, epoch)?, id);
        window.suspend();
        window.suspend();
        assert!(window.render.is_none());
        window.push_frame(&mut platform, epoch)?;
        assert!(window.before_wait(&mut platform, epoch)?.is_none());
        assert_eq!(window.open(&mut platform, epoch)?, id);
        assert!(window.render.is_some());
        assert!(window.ui.semantic_tree().to_string().contains("Moves: 1;"));
    }
    Ok(())
}

#[test]
fn window_size_reacts_only_to_logical_viewport_changes() {
    use geometry::Size;
    use std::sync::mpsc;
    let (sender, receiver) = mpsc::channel();
    let mut ui = view::Ui::new(component(move |cx| {
        let size = cx.window_size();
        cx.effect(move |runtime| {
            let _ = sender.send(size.get(runtime));
        });
        text(bind(move |rt| format!("{} wide", size.get(rt).width)))
    }));
    ui.update(std::time::Duration::ZERO);
    let first = Size::new(320.0, 400.0);
    ui.set_viewport(first);
    ui.set_viewport(first);
    ui.set_output_size(Some(Size::new(4096.0, 2160.0)));
    ui.set_scale_factor(2.0);
    let second = Size::new(960.0, 400.0);
    ui.set_viewport(second);
    ui.update(std::time::Duration::ZERO);
    assert_eq!(
        receiver.try_iter().collect::<Vec<_>>(),
        [Size::ZERO, first, second]
    );
    assert!(ui.semantic_tree().to_string().contains("960 wide"));
}

#[test]
fn suspend_cancels_contact_once_and_releases_the_surface() -> anyhow::Result<()> {
    use std::sync::mpsc;
    let (send, receive) = mpsc::channel();
    let root = text("Pressed").on_pointer_cancel(move |_, _| {
        let _ = send.send(());
    });
    let mut platform = ThrottledPlatform::default();
    let mut window = WindowRunner::<RecordingBackend, _>::new(
        root,
        TaffyEngine::new(),
        AppConfig::default().accessibility(false),
    )?;
    let epoch = Instant::now();
    let id = window.open(&mut platform, epoch)?;
    assert!(wait_until(|| platform.presented() == 1));
    window.window_event(
        &mut platform,
        &WindowEvent::PointerDown(PointerEvent::mouse(Point::new(5.0, 5.0))),
    );
    window.suspend();
    window.suspend();
    assert_eq!(receive.try_iter().count(), 1);
    windowing::Platform::close_window(&mut platform, id);
    assert_eq!(platform.closed_while_drawing, [false]);
    Ok(())
}

#[test]
fn replacement_frame_replays_text_images_and_painted_canvases() -> anyhow::Result<()> {
    use geometry::Size;
    use view::{RenderContent, RenderOp, Styled};
    let root = widgets::vstack((
        text("Persistent"),
        widgets::image(1, 1, vec![10, 20, 30, 255]),
        widgets::canvas(|_, _, list| {
            list.save();
            list.restore();
        })
        .w(12.0)
        .h(12.0),
    ));
    let mut window = WindowRunner::<RecordingBackend, _>::new(
        root,
        TaffyEngine::new(),
        AppConfig::default().accessibility(false),
    )?;
    window.ui.set_viewport(Size::new(300.0, 180.0));
    for _ in 0..3 {
        let (batch, _) = crate::frame::build_batch(
            &mut window.ui,
            &mut window.layout,
            &mut window.text,
            std::time::Duration::ZERO,
        );
        assert_eq!(batch.images.len(), 1);
        assert_eq!(batch.images[0].rgba, [10, 20, 30, 255]);
        assert_eq!(batch.text_uploads.len(), 1);
        assert!(
            batch
                .ops
                .iter()
                .any(|op| matches!(op, RenderOp::SetRoot(_)))
        );
        assert!(batch.ops.iter().any(
            |op| matches!(op, RenderOp::Content(_,RenderContent::Canvas(list)) if !list.is_empty())
        ));
        assert!(batch.ops.iter().any(|op| matches!(op, RenderOp::Content(_,RenderContent::Text{layout, ..}) if *layout == batch.text_uploads[0].0)));
        window.ui.reset_presentation();
        window.text.reset_presentation();
        window.ui.restore_images(batch.images.into_iter());
    }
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
        AppConfig::new("Waiting").accessibility(false),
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
