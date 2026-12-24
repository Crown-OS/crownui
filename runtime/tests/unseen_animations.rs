//! Animations inside something hidden do not keep a window drawing.

use std::time::Duration;

use geometry::{Rect, rgb};
use graphics::RecordingRenderer;
use motion::{Curve, Spring, Transaction};
use runtime::RenderTree;
use view::{NodeKey, RenderOp, Visual};

const PAGE: NodeKey = NodeKey(1);
const BOX: NodeKey = NodeKey(2);
const SPINNER: NodeKey = NodeKey(3);
const FRAME: Duration = Duration::from_millis(16);

fn filled() -> Visual {
    Visual {
        background: Some(rgb(0x3b82f6)),
        ..Visual::default()
    }
}

fn hiding() -> [Visual; 2] {
    [
        Visual {
            hidden: true,
            ..Visual::default()
        },
        Visual {
            opacity: 0.0,
            ..Visual::default()
        },
    ]
}

/// A page with a box that shows as `visual` and holds an endless spinner.
fn spinner_inside(visual: Visual, renderer: &mut RecordingRenderer) -> RenderTree {
    let mut tree = RenderTree::default();
    let frame = Rect::from_xywh(0.0, 0.0, 40.0, 40.0);
    let turned = Visual {
        rotate: 360.0,
        ..filled()
    };
    let endless = Transaction::new(Curve::linear(900).repeating());
    tree.apply(
        [
            RenderOp::SetRoot(PAGE),
            RenderOp::SetChildren(PAGE, vec![BOX]),
            RenderOp::SetChildren(BOX, vec![SPINNER]),
            RenderOp::Frame(PAGE, frame, None),
            RenderOp::Frame(BOX, frame, None),
            RenderOp::Visual(BOX, visual, None),
            RenderOp::Frame(SPINNER, frame, None),
            RenderOp::Visual(SPINNER, filled(), None),
            RenderOp::Visual(SPINNER, turned, Some(endless)),
        ],
        Duration::ZERO,
        renderer,
    );
    tree
}

#[test]
fn an_endless_animation_asks_for_frames_only_while_it_shows() {
    for hidden in hiding() {
        let mut renderer = RecordingRenderer::default();
        let mut tree = spinner_inside(hidden, &mut renderer);
        let (_, stats) = tree.prepare(FRAME, &mut renderer);
        assert!(!stats.animating && !tree.is_animating());

        tree.apply(
            [RenderOp::Visual(BOX, Visual::default(), None)],
            FRAME * 2,
            &mut renderer,
        );
        let (shown, stats) = tree.prepare(FRAME * 2, &mut renderer);
        assert!(stats.animating && tree.is_animating());
        let (turned, _) = tree.prepare(FRAME * 3, &mut renderer);
        assert_ne!(shown.ops, turned.ops);
    }
}

#[test]
fn a_node_removed_inside_a_hidden_box_still_goes_away() {
    for hidden in hiding() {
        let mut renderer = RecordingRenderer::default();
        let mut tree = spinner_inside(hidden, &mut renderer);
        tree.prepare(FRAME, &mut renderer);
        let exit = (
            Visual {
                opacity: 0.0,
                ..filled()
            },
            Transaction::new(Spring::snappy()),
        );
        tree.apply(
            [
                RenderOp::Remove(SPINNER, Some(exit)),
                RenderOp::SetChildren(BOX, vec![]),
            ],
            FRAME,
            &mut renderer,
        );
        let mut now = FRAME;
        while tree.is_animating() && now < Duration::from_secs(5) {
            now += FRAME;
            tree.prepare(now, &mut renderer);
        }
        assert_eq!(tree.len(), 2);
    }
}
