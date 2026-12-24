//! A layout asks each measured leaf a bounded number of times, whatever the nesting depth.

use geometry::Size;
use layouting::{AvailableSpace, FlexDirection, LayoutEngine, LayoutStyle, MeasureInput};
use taffy_layout::{TaffyEngine, TaffyNode};

const TEXT_WIDTH: f32 = 500.0;
const LINE_HEIGHT: f32 = 17.0;

fn wrapped_text(input: MeasureInput) -> Size {
    let width = match (input.known_width, input.available_width) {
        (Some(width), _) => width,
        (None, AvailableSpace::Definite(width)) => width.min(TEXT_WIDTH),
        (None, AvailableSpace::MinContent) => 40.0,
        (None, AvailableSpace::MaxContent) => TEXT_WIDTH,
    };
    let lines = (TEXT_WIDTH / width.max(1.0)).ceil();
    Size::new(width, input.known_height.unwrap_or(lines * LINE_HEIGHT))
}

/// Rows inside columns inside rows, with one text at each level.
fn nested(engine: &mut TaffyEngine, depth: usize) -> TaffyNode {
    let flex_direction = if depth.is_multiple_of(2) {
        FlexDirection::Row
    } else {
        FlexDirection::Column
    };
    let style = LayoutStyle {
        flex_direction,
        ..LayoutStyle::default()
    };
    let node = engine.create_node(&style, false);
    let mut children = vec![engine.create_node(&LayoutStyle::default(), true)];
    if depth > 1 {
        children.push(nested(engine, depth - 1));
    }
    engine.set_children(node, &children);
    node
}

fn measures(engine: &mut TaffyEngine, root: TaffyNode, width: f32) -> usize {
    let mut measures = 0;
    engine.compute_layout(root, Size::new(width, 600.0), |_, input| {
        measures += 1;
        wrapped_text(input)
    });
    measures
}

#[test]
fn measures_grow_linearly_with_the_depth() {
    for depth in [8, 16, 32] {
        let mut engine = TaffyEngine::new();
        let root = nested(&mut engine, depth);

        let mounted = measures(&mut engine, root, 800.0);
        assert!(mounted <= depth * 30, "depth {depth}: {mounted} measures");

        let resized = measures(&mut engine, root, 700.0);
        assert!(resized <= depth * 30, "depth {depth}: {resized} measures");

        assert_eq!(measures(&mut engine, root, 700.0), 0);
    }
}

#[test]
fn a_long_resize_gives_the_same_layout_as_a_new_tree() {
    let mut resized = TaffyEngine::new();
    let resized_root = nested(&mut resized, 6);
    for width in 200..900 {
        let width = width as f32;
        measures(&mut resized, resized_root, width);

        let mut fresh = TaffyEngine::new();
        let fresh_root = nested(&mut fresh, 6);
        measures(&mut fresh, fresh_root, width);
        assert_eq!(resized.layout(resized_root), fresh.layout(fresh_root));
    }
}
