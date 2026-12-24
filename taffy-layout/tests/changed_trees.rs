//! A tree that changes gets the layout of a new tree, for random trees and random changes.

use geometry::{Insets, Size};
use layouting::{
    Align, AvailableSpace, Dimension, Display, FlexDirection, GridTrack, LayoutEngine, LayoutStyle,
    MeasureInput, NodeLayout, Position,
};
use taffy_layout::{TaffyEngine, TaffyNode};

const TREES: u64 = 1500;
const CHANGES: usize = 8;
const LINE_HEIGHT: f32 = 17.0;

/// A xorshift generator, so each run sees the same trees.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) % limit
    }

    fn one_in(&mut self, count: u64) -> bool {
        self.below(count) == 0
    }

    fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.below(choices.len() as u64) as usize]
    }

    fn dimension(&mut self) -> Dimension {
        match self.below(8) {
            0 => Dimension::Length(self.below(300) as f32),
            1 => Dimension::Percent(self.below(100) as f32 / 100.0),
            _ => Dimension::Auto,
        }
    }

    fn style(&mut self) -> LayoutStyle {
        let aligns = [None, None, Some(Align::Start), Some(Align::Stretch)];
        let displays = [
            Display::None,
            Display::Grid,
            Display::Flex,
            Display::Flex,
            Display::Flex,
            Display::Flex,
        ];
        LayoutStyle {
            display: self.pick(&displays),
            position: self.pick(&[
                Position::Relative,
                Position::Relative,
                Position::Relative,
                Position::Absolute,
            ]),
            flex_direction: self.pick(&[FlexDirection::Row, FlexDirection::Column]),
            flex_wrap: self.one_in(6),
            flex_grow: self.pick(&[0.0, 0.0, 1.0]),
            flex_basis: self.pick(&[Dimension::Auto, Dimension::Auto, Dimension::Length(0.0)]),
            align_items: self.pick(&aligns),
            align_self: self.pick(&aligns),
            fit_cross: self.one_in(6),
            width: self.dimension(),
            height: self.dimension(),
            max_width: self.pick(&[Dimension::Auto, Dimension::Auto, Dimension::Length(200.0)]),
            min_height: self.pick(&[Dimension::Auto, Dimension::Auto, Dimension::Length(30.0)]),
            padding: Insets::uniform(self.pick(&[0.0, 0.0, 7.0])),
            grid_columns: self
                .pick(&[&[][..], &[GridTrack::Fraction(1.0), GridTrack::Auto][..]])
                .to_vec(),
            ..LayoutStyle::default()
        }
    }

    fn tree(&mut self, depth: u64) -> Tree {
        let children = if depth == 0 { 0 } else { self.below(4) };
        Tree {
            node: None,
            style: self.style(),
            text_width: 20.0 + self.below(400) as f32,
            children: (0..children).map(|_| self.tree(depth - 1)).collect(),
        }
    }
}

/// What a tree should look like, and its nodes in the engine that is under test.
struct Tree {
    node: Option<TaffyNode>,
    style: LayoutStyle,
    text_width: f32,
    children: Vec<Tree>,
}

impl Tree {
    /// Creates the nodes that are missing in `engine`.
    fn build(&mut self, engine: &mut TaffyEngine) -> TaffyNode {
        if let Some(node) = self.node {
            return node;
        }
        let node = engine.create_node(&self.style, true);
        self.node = Some(node);
        self.link_children(engine, node);
        node
    }

    fn link_children(&mut self, engine: &mut TaffyEngine, node: TaffyNode) {
        let children: Vec<_> = self
            .children
            .iter_mut()
            .map(|child| child.build(engine))
            .collect();
        engine.set_children(node, &children);
    }

    fn remove(self, engine: &mut TaffyEngine) {
        for child in self.children {
            child.remove(engine);
        }
        if let Some(node) = self.node {
            engine.remove_node(node);
        }
    }

    /// The same tree without nodes, to build it in another engine.
    fn blank(&self) -> Self {
        Self {
            node: None,
            style: self.style.clone(),
            text_width: self.text_width,
            children: self.children.iter().map(Self::blank).collect(),
        }
    }

    fn all(&self) -> Vec<&Self> {
        let mut found = vec![self];
        found.extend(self.children.iter().flat_map(Self::all));
        found
    }

    fn change(&mut self, random: &mut Random, engine: &mut TaffyEngine) {
        if !self.children.is_empty() && !random.one_in(3) {
            let child = random.below(self.children.len() as u64) as usize;
            return self.children[child].change(random, engine);
        }
        let node = self.build(engine);
        match random.below(5) {
            0 => {
                self.text_width = 20.0 + random.below(400) as f32;
                engine.mark_dirty(node);
            }
            1 => {
                self.children.push(random.tree(1));
                self.link_children(engine, node);
            }
            2 if !self.children.is_empty() => {
                let child = random.below(self.children.len() as u64) as usize;
                self.children.remove(child).remove(engine);
                self.link_children(engine, node);
            }
            3 => {
                self.children.reverse();
                self.link_children(engine, node);
            }
            _ => {
                self.style = random.style();
                engine.set_style(node, &self.style);
            }
        }
    }

    fn lay_out(&mut self, engine: &mut TaffyEngine, window: Size) -> Vec<NodeLayout> {
        let root = self.build(engine);
        let nodes = self.all();
        engine.compute_layout(root, window, |node, input| {
            let text_width = nodes
                .iter()
                .find(|tree| tree.node == Some(node))
                .map_or(0.0, |tree| tree.text_width);
            wrapped_text(text_width, input)
        });
        nodes
            .iter()
            .filter_map(|tree| tree.node)
            .map(|node| engine.layout(node))
            .collect()
    }
}

fn wrapped_text(text_width: f32, input: MeasureInput) -> Size {
    let width = match (input.known_width, input.available_width) {
        (Some(width), _) => width,
        (None, AvailableSpace::Definite(width)) => width.min(text_width),
        (None, AvailableSpace::MinContent) => 20.0,
        (None, AvailableSpace::MaxContent) => text_width,
    };
    let lines = (text_width / width.max(1.0)).ceil();
    Size::new(width, input.known_height.unwrap_or(lines * LINE_HEIGHT))
}

#[test]
fn a_changed_tree_has_the_layout_of_a_new_one() {
    for seed in 1..=TREES {
        let mut random = Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut tree = random.tree(4);
        let mut engine = TaffyEngine::new();
        for change in 0..CHANGES {
            let window = Size::new(random.pick(&[300.0, 450.0, 600.0]), 400.0);
            let changed = tree.lay_out(&mut engine, window);
            let new = tree.blank().lay_out(&mut TaffyEngine::new(), window);
            assert_eq!(changed, new, "tree {seed} after {change} changes");
            tree.change(&mut random, &mut engine);
        }
        let count = tree.all().len();
        tree.build(&mut engine);
        assert_eq!(engine.node_count(), count, "tree {seed}");
        tree.remove(&mut engine);
        assert_eq!(engine.node_count(), 0, "tree {seed}");
    }
}
