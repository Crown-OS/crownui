//! A window that the platform asks for no frames, such as a minimized one.

#[allow(dead_code)]
mod support;

use std::{
    alloc::{GlobalAlloc, Layout, System},
    sync::atomic::{AtomicIsize, Ordering},
    thread,
    time::{Duration, Instant},
};

use geometry::Point;
use graphics::RecordingBackend;
use input::PointerEvent;
use runtime::{AppConfig, Runner};
use support::{ThrottledPlatform, wait_until};
use taffy_layout::TaffyEngine;
use view::{Listeners, View, bind, component};
use widgets::text;
use windowing::{ApplicationHandler, WindowEvent, WindowId};

const UPDATES: usize = 4_000;
const KEPT_BYTES: isize = 64 * 1024;

struct CountingAllocator;

static LIVE_BYTES: AtomicIsize = AtomicIsize::new(0);

// SAFETY: every call goes to the system allocator unchanged.
unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE_BYTES.fetch_add(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size() as isize, Ordering::Relaxed);
        unsafe { System.dealloc(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn moving_label() -> impl View {
    component(|cx| {
        let position = cx.signal(0.0f32);
        text(bind(move |rt| format!("Position: {}", position.get(rt))))
            .on_pointer_move(move |cx, event| position.set(cx, event.position.x))
    })
}

#[test]
fn a_window_without_frames_lets_go_of_old_updates_every_second() -> anyhow::Result<()> {
    let mut platform = ThrottledPlatform::default();
    let mut runner = Runner::<RecordingBackend, TaffyEngine>::new(
        moving_label(),
        TaffyEngine::new(),
        AppConfig::new("Hidden"),
    )?;
    runner.resumed(&mut platform);
    let window = WindowId::from_raw(1);
    let mut update = |platform: &mut ThrottledPlatform, count: usize| {
        for step in 0..count {
            let position = Point::new(5.0 + (step % 40) as f32 * 0.25, 5.0);
            let moved = WindowEvent::PointerMove(PointerEvent::mouse(position));
            runner.window_event(platform, window, moved);
            runner.about_to_wait(platform);
        }
    };
    assert!(
        wait_until(|| platform.presented() == 1),
        "the first frame maps it"
    );

    update(&mut platform, UPDATES);
    thread::sleep(Duration::from_millis(2_500));
    let before = LIVE_BYTES.load(Ordering::Relaxed);
    let kept = || LIVE_BYTES.load(Ordering::Relaxed) - before;
    for round in 1..=4 {
        update(&mut platform, UPDATES);
        let added = kept();
        let sent = Instant::now();
        while kept() > KEPT_BYTES && sent.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(10));
        }
        println!(
            "round {round}: {added} live bytes added, {} left after {:?}",
            kept(),
            sent.elapsed()
        );
        assert!(kept() <= KEPT_BYTES, "{} bytes kept", kept());
    }
    assert_eq!(platform.presented(), 1);

    platform.send_frame_callback()?;
    assert!(
        wait_until(|| platform.presented() == 2),
        "the last update is drawn once the platform wants a frame"
    );
    Ok(())
}
