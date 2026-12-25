//! Animations outside the clip of an ancestor keep a window drawing only when they can move into it.

use std::time::Duration;

use geometry::{Rect, Vector, rgb};
use graphics::{BoundaryId, CompositeOp, Composition, RecordingRenderer};
use motion::{Curve, Spring, Transaction};
use runtime::RenderTree;
use view::{NodeKey, RenderOp, Visual};

const VIEWPORT: NodeKey = NodeKey(1);
const MARKER: NodeKey = NodeKey(2);
const HAND: NodeKey = NodeKey(3);
const VIEWPORT_FRAME: Rect = Rect::from_xywh(0.0, 0.0, 100.0, 100.0);
const FRAME: Duration = Duration::from_millis(16);
const TIME_LIMIT: Duration = Duration::from_secs(5);

fn filled() -> Visual {
    Visual {
        background: Some(rgb(0x3b82f6)),
        ..Visual::default()
    }
}

fn scrolled_by(y: f32) -> Visual {
    Visual {
        clip: true,
        content_offset: Vector::new(0.0, y),
        ..Visual::default()
    }
}

/// A clipping viewport that holds a marker at `frame` drawn as `visual`.
fn viewport_with_marker(
    frame: Rect,
    visual: Visual,
    renderer: &mut RecordingRenderer,
) -> RenderTree {
    let mut tree = RenderTree::default();
    tree.apply(
        [
            RenderOp::SetRoot(VIEWPORT),
            RenderOp::SetChildren(VIEWPORT, vec![MARKER]),
            RenderOp::Frame(VIEWPORT, VIEWPORT_FRAME, None),
            RenderOp::Visual(VIEWPORT, scrolled_by(0.0), None),
            RenderOp::Frame(MARKER, frame, None),
            RenderOp::Visual(MARKER, visual, None),
        ],
        Duration::ZERO,
        renderer,
    );
    tree
}

fn arriving() -> Option<Transaction> {
    Some(Transaction::new(Spring::snappy()))
}

/// Turns `key` round and round, a turn each `millis`.
fn turn_forever(key: NodeKey, visual: Visual, millis: u64) -> RenderOp {
    let turned = Visual {
        rotate: 360.0,
        ..visual
    };
    let endless = Transaction::new(Curve::linear(millis).repeating());
    RenderOp::Visual(key, turned, Some(endless))
}

/// The frame drawn last after `start`, as a render thread draws them: while something animates.
fn last_frame(
    tree: &mut RenderTree,
    start: Duration,
    renderer: &mut RecordingRenderer,
) -> Composition {
    let mut now = start;
    loop {
        let (frame, stats) = tree.prepare(now, renderer);
        if !stats.animating {
            return frame;
        }
        now += FRAME;
        assert!(now < TIME_LIMIT, "still animating after {now:?}");
    }
}

fn draws(frame: &Composition, key: NodeKey) -> bool {
    frame.ops.contains(&CompositeOp::Draw(BoundaryId(key.0)))
}

#[test]
fn a_spinner_scrolled_into_view_is_where_it_would_be_had_it_always_shown() {
    let mut renderer = RecordingRenderer::default();
    let mut spinner = || {
        let frame = Rect::from_xywh(0.0, 500.0, 20.0, 20.0);
        let mut tree = viewport_with_marker(frame, filled(), &mut renderer);
        tree.apply(
            [turn_forever(MARKER, filled(), 900)],
            Duration::ZERO,
            &mut renderer,
        );
        tree
    };
    let (mut clipped, mut shown) = (spinner(), spinner());
    let scroll = || [RenderOp::Visual(VIEWPORT, scrolled_by(450.0), None)];

    clipped.prepare(Duration::ZERO, &mut renderer);
    assert!(!clipped.is_animating());

    shown.apply(scroll(), Duration::ZERO, &mut renderer);
    let mut now = Duration::ZERO;
    while now < Duration::from_millis(2500) {
        now += FRAME;
        shown.prepare(now, &mut renderer);
    }
    clipped.apply(scroll(), now, &mut renderer);
    let (first, stats) = clipped.prepare(now, &mut renderer);
    assert!(stats.animating && draws(&first, MARKER));
    assert_eq!(first, shown.prepare(now, &mut renderer).0);
}

#[test]
fn a_bar_beside_the_clip_that_turns_into_it_keeps_drawing() {
    let mut renderer = RecordingRenderer::default();
    let beside = Rect::from_xywh(105.0, 0.0, 4.0, 60.0);
    let mut tree = viewport_with_marker(beside, filled(), &mut renderer);
    tree.apply(
        [turn_forever(MARKER, filled(), 900)],
        Duration::ZERO,
        &mut renderer,
    );
    let (upright, _) = tree.prepare(Duration::ZERO, &mut renderer);
    assert!(!draws(&upright, MARKER) && tree.is_animating());
}

#[test]
fn a_hand_that_only_the_turn_of_its_parent_brings_into_the_clip_keeps_drawing() {
    let mut renderer = RecordingRenderer::default();
    let hand = Visual {
        origin: Vector::new(0.0, 0.5),
        ..filled()
    };
    let beside = Rect::from_xywh(110.0, 40.0, 20.0, 20.0);
    let mut tree = viewport_with_marker(beside, filled(), &mut renderer);
    tree.apply(
        [
            RenderOp::SetChildren(MARKER, vec![HAND]),
            RenderOp::Frame(HAND, Rect::from_xywh(18.0, 9.0, 15.0, 2.0), None),
            RenderOp::Visual(
                HAND,
                Visual {
                    rotate: 180.0,
                    ..hand
                },
                None,
            ),
            turn_forever(MARKER, filled(), 900),
            turn_forever(HAND, hand, 300),
        ],
        Duration::ZERO,
        &mut renderer,
    );
    tree.prepare(Duration::ZERO, &mut renderer);
    assert!(tree.is_animating());
}

#[test]
fn a_sheet_that_starts_outside_the_clip_arrives() {
    let mut renderer = RecordingRenderer::default();
    let below = Rect::from_xywh(0.0, 400.0, 100.0, 100.0);
    let faint = Visual {
        opacity: 0.5,
        ..filled()
    };
    let lowered = Visual {
        translate: Vector::new(0.0, 400.0),
        ..filled()
    };
    for (frame, visual) in [(below, faint), (VIEWPORT_FRAME, lowered)] {
        let mut tree = viewport_with_marker(frame, visual, &mut renderer);
        tree.apply(
            [
                RenderOp::Frame(MARKER, VIEWPORT_FRAME, arriving()),
                RenderOp::Visual(MARKER, filled(), arriving()),
            ],
            Duration::ZERO,
            &mut renderer,
        );
        let last = last_frame(&mut tree, Duration::ZERO, &mut renderer);
        assert!(draws(&last, MARKER));
    }
}

#[test]
fn a_box_that_starts_without_a_color_shows_in_the_end() {
    let mut renderer = RecordingRenderer::default();
    let inside = Rect::from_xywh(0.0, 0.0, 20.0, 20.0);
    let mut tree = viewport_with_marker(inside, Visual::default(), &mut renderer);
    tree.apply(
        [RenderOp::Visual(MARKER, filled(), arriving())],
        Duration::ZERO,
        &mut renderer,
    );
    let last = last_frame(&mut tree, Duration::ZERO, &mut renderer);
    assert!(draws(&last, MARKER));
}

#[test]
fn a_transparent_group_outside_the_clip_shows_the_child_that_reaches_in() {
    let mut renderer = RecordingRenderer::default();
    let above = Rect::from_xywh(0.0, -50.0, 20.0, 20.0);
    let transparent = Visual {
        opacity: 0.0,
        ..Visual::default()
    };
    let mut tree = viewport_with_marker(above, transparent, &mut renderer);
    tree.apply(
        [
            RenderOp::SetChildren(MARKER, vec![HAND]),
            RenderOp::Frame(HAND, Rect::from_xywh(0.0, 60.0, 20.0, 20.0), None),
            RenderOp::Visual(HAND, filled(), None),
            RenderOp::Visual(MARKER, Visual::default(), arriving()),
        ],
        Duration::ZERO,
        &mut renderer,
    );
    let last = last_frame(&mut tree, Duration::ZERO, &mut renderer);
    assert!(draws(&last, HAND));
}

#[test]
fn a_node_that_fades_out_outside_the_clip_goes_away() {
    let mut renderer = RecordingRenderer::default();
    let below = Rect::from_xywh(0.0, 400.0, 20.0, 20.0);
    let mut tree = viewport_with_marker(below, filled(), &mut renderer);
    tree.prepare(Duration::ZERO, &mut renderer);
    let gone = Visual {
        opacity: 0.0,
        ..filled()
    };
    tree.apply(
        [
            RenderOp::Remove(MARKER, Some((gone, Transaction::new(Spring::snappy())))),
            RenderOp::SetChildren(VIEWPORT, vec![]),
        ],
        Duration::ZERO,
        &mut renderer,
    );
    last_frame(&mut tree, Duration::ZERO, &mut renderer);
    assert_eq!(tree.len(), 1);
}
