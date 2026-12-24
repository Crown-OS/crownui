//! What is left of a removed node once its exit animation ends.

use std::time::Duration;

use geometry::{Rect, Vector, rgb};
use graphics::{BoundaryId, CompositeOp, Composition, RecordingRenderer};
use motion::{Curve, Spring, Transaction};
use runtime::RenderTree;
use view::{NodeKey, RenderOp, Visual};

const PAGE: NodeKey = NodeKey(1);
const TOAST: NodeKey = NodeKey(2);
const FRAME: Duration = Duration::from_millis(16);
const FRAME_LIMIT: u32 = 600;

fn filled() -> Visual {
    Visual {
        background: Some(rgb(0x3b82f6)),
        ..Visual::default()
    }
}

/// A page showing a toast that is then removed with `exit`; the frame drawn last, as a render
/// thread draws them: only while something animates.
fn last_frame_after(exit: (Visual, Transaction)) -> (RenderTree, Option<Composition>) {
    let mut tree = RenderTree::default();
    let mut renderer = RecordingRenderer::default();
    let mut now = Duration::ZERO;
    tree.apply(
        [
            RenderOp::SetChildren(PAGE, vec![TOAST]),
            RenderOp::Frame(PAGE, Rect::from_xywh(0.0, 0.0, 200.0, 200.0), None),
            RenderOp::Visual(PAGE, filled(), None),
            RenderOp::Frame(TOAST, Rect::from_xywh(10.0, 10.0, 50.0, 50.0), None),
            RenderOp::Visual(TOAST, filled(), None),
            RenderOp::SetRoot(PAGE),
        ],
        now,
        &mut renderer,
    );
    tree.prepare(now, &mut renderer);
    tree.apply(
        [
            RenderOp::Remove(TOAST, Some(exit)),
            RenderOp::SetChildren(PAGE, vec![]),
        ],
        now,
        &mut renderer,
    );
    let mut last = None;
    for _ in 0..FRAME_LIMIT {
        now += FRAME;
        last = Some(tree.prepare(now, &mut renderer).0);
        if !tree.is_animating() {
            break;
        }
    }
    (tree, last)
}

#[test]
fn a_node_that_slid_out_is_not_in_the_last_frame_drawn() {
    for curve in [Curve::from(Spring::snappy()), Curve::ease_out(120)] {
        let slid = Visual {
            translate: Vector::new(0.0, 40.0),
            ..filled()
        };
        let (tree, last) = last_frame_after((slid, Transaction::new(curve)));
        let Some(last) = last else {
            panic!("no frame was drawn");
        };
        let toast = CompositeOp::Draw(BoundaryId(TOAST.0));
        assert!(!last.ops.contains(&toast), "{last}");
        assert_eq!(tree.len(), 1);
    }
}
