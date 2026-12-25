use geometry::Size;
use layouting::{LayoutEngine, LayoutStyle, MeasureInput, NodeLayout};
use taffy::{AlignItems, FlexDirection, NodeId, compute_root_layout};

use crate::{
    TaffyNode, convert::root_available_space, layout_pass::LayoutPass, node_data::NodeData,
    node_tree::NodeTree,
};

/// A [`LayoutEngine`] running taffy's flexbox and grid algorithms.
///
/// Layouts stay in fractional logical pixels so the framework can snap them to device pixels at
/// the actual scale factor.
#[derive(Default)]
pub struct TaffyEngine {
    tree: NodeTree,
    pass: u32,
}

impl TaffyEngine {
    /// Creates an empty engine.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of live nodes.
    pub fn node_count(&self) -> usize {
        self.tree.len()
    }

    /// Gives a `fit_cross` node `align-self: flex-start` while its parent is a column without an
    /// explicit `align-items`, and no override otherwise.
    fn resolve_fit_cross(&mut self, node: NodeId) {
        let data = &self.tree[node];
        if !data.fit_cross {
            return;
        }
        let in_plain_column = data.parent.is_some_and(|parent| {
            let style = &self.tree[parent].style;
            style.align_items.is_none()
                && matches!(
                    style.flex_direction,
                    FlexDirection::Column | FlexDirection::ColumnReverse
                )
        });
        let wanted = in_plain_column.then_some(AlignItems::FLEX_START);
        if data.style.align_self != wanted {
            self.tree[node].style.align_self = wanted;
            self.tree.mark_dirty(node);
        }
    }

    fn resolve_children_fit_cross(&mut self, node: NodeId) {
        for index in 0..self.tree[node].children.len() {
            self.resolve_fit_cross(self.tree[node].children[index]);
        }
    }
}

impl LayoutEngine for TaffyEngine {
    type Node = TaffyNode;

    fn create_node(&mut self, style: &LayoutStyle, measured: bool) -> TaffyNode {
        TaffyNode(self.tree.insert(NodeData::new(style, measured)))
    }

    fn set_style(&mut self, node: TaffyNode, style: &LayoutStyle) {
        self.tree[node.0].set_style(style);
        self.tree.mark_dirty(node.0);
        self.resolve_fit_cross(node.0);
        self.resolve_children_fit_cross(node.0);
    }

    fn set_children(&mut self, node: TaffyNode, children: &[TaffyNode]) {
        self.tree
            .set_children(node.0, children.iter().map(|child| child.0).collect());
        self.resolve_children_fit_cross(node.0);
    }

    fn remove_node(&mut self, node: TaffyNode) {
        self.tree.remove(node.0);
    }

    fn mark_dirty(&mut self, node: TaffyNode) {
        self.tree.mark_dirty(node.0);
    }

    fn compute_layout<M>(&mut self, root: TaffyNode, available: Size, measure: M)
    where
        M: FnMut(TaffyNode, MeasureInput) -> Size,
    {
        self.pass = self.pass.wrapping_add(1);
        let mut pass = LayoutPass {
            tree: &mut self.tree,
            number: self.pass,
            measure,
        };
        compute_root_layout(&mut pass, root.0, root_available_space(available));
    }

    fn layout(&self, node: TaffyNode) -> NodeLayout {
        self.tree[node.0].layout
    }
}
