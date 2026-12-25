//! A list that loses many rows at once, some of which play an exit animation first.

use std::time::Duration;

use geometry::{Rect, rgb};
use graphics::{BoundaryId, CompositeOp, Composition, RecordingRenderer};
use motion::{Spring, Transaction};
use runtime::RenderTree;
use view::{NodeKey, RenderOp, Visual};

const LIST: NodeKey = NodeKey(0);
const ROWS: u64 = 100;
const FRAME: Duration = Duration::from_millis(16);

fn filled() -> Visual {
    Visual {
        background: Some(rgb(0x3b82f6)),
        ..Visual::default()
    }
}

fn list_of_rows(renderer: &mut RecordingRenderer) -> RenderTree {
    let rows = (1..=ROWS).map(NodeKey);
    let mut tree = RenderTree::default();
    tree.apply(
        [
            RenderOp::SetRoot(LIST),
            RenderOp::SetChildren(LIST, rows.clone().collect()),
            RenderOp::Frame(LIST, Rect::from_xywh(0.0, 0.0, 200.0, 200.0), None),
        ]
        .into_iter()
        .chain(rows.flat_map(|row| {
            let top = row.0 as f32;
            [
                RenderOp::Frame(row, Rect::from_xywh(0.0, top, 100.0, 1.0), None),
                RenderOp::Visual(row, filled(), None),
            ]
        })),
        Duration::ZERO,
        renderer,
    );
    tree
}

fn drawn(composition: &Composition) -> Vec<u64> {
    composition
        .ops
        .iter()
        .filter_map(|op| match op {
            CompositeOp::Draw(BoundaryId(row)) => Some(*row),
            _ => None,
        })
        .collect()
}

#[test]
fn rows_that_play_an_exit_outlive_the_ones_cleared_with_them() {
    let leaving = [7, 50, 100];
    let gone = Visual {
        opacity: 0.0,
        ..filled()
    };
    let remove = |row: u64| {
        let exit = leaving
            .contains(&row)
            .then(|| (gone, Transaction::new(Spring::snappy())));
        RenderOp::Remove(NodeKey(row), exit)
    };
    for new_rows in [vec![], vec![NodeKey(500)]] {
        let mut renderer = RecordingRenderer::default();
        let mut tree = list_of_rows(&mut renderer);
        let mut now = Duration::ZERO;
        tree.prepare(now, &mut renderer);

        let left = 1 + new_rows.len();
        let cleared = (1..=ROWS)
            .map(remove)
            .chain([RenderOp::SetChildren(LIST, new_rows)]);
        tree.apply(cleared, now, &mut renderer);
        assert_eq!(tree.len(), left + leaving.len());
        now += FRAME;
        assert_eq!(drawn(&tree.prepare(now, &mut renderer).0), leaving);

        tree.prepare(now + Duration::from_secs(5), &mut renderer);
        assert!(!tree.is_animating());
        assert_eq!(tree.len(), left);
    }
}

#[test]
fn a_removed_row_can_come_back_under_the_same_key() {
    let mut renderer = RecordingRenderer::default();
    let mut tree = list_of_rows(&mut renderer);
    tree.prepare(Duration::ZERO, &mut renderer);
    let (first, second) = (NodeKey(1), NodeKey(2));
    tree.apply(
        [
            RenderOp::Remove(first, None),
            RenderOp::Remove(second, None),
            RenderOp::Frame(first, Rect::from_xywh(0.0, 0.0, 10.0, 10.0), None),
            RenderOp::Visual(first, filled(), None),
            RenderOp::SetChildren(second, vec![first]),
            RenderOp::SetChildren(LIST, vec![second]),
        ],
        FRAME,
        &mut renderer,
    );
    assert_eq!(drawn(&tree.prepare(FRAME, &mut renderer).0), [1]);
}
