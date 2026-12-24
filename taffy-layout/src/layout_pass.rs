use std::{iter::Copied, slice};

use geometry::Size;
use layouting::MeasureInput;
use taffy::{
    CacheTree, Display, Layout, LayoutFlexboxContainer, LayoutGridContainer, LayoutInput,
    LayoutOutput, LayoutPartialTree, NodeId, RunMode, Style, TraversePartialTree,
    compute_cached_layout, compute_flexbox_layout, compute_grid_layout, compute_hidden_layout,
    compute_leaf_layout,
};

use crate::{
    TaffyNode,
    convert::{measure_input, node_layout, taffy_size},
    node_tree::NodeTree,
};

/// The view of the tree that taffy's algorithms work on during one layout.
pub(crate) struct LayoutPass<'a, M> {
    pub(crate) tree: &'a mut NodeTree,
    pub(crate) number: u32,
    pub(crate) measure: M,
}

impl<M> LayoutPass<'_, M>
where
    M: FnMut(TaffyNode, MeasureInput) -> Size,
{
    fn compute_leaf(&mut self, node: NodeId, inputs: LayoutInput) -> LayoutOutput {
        let data = &self.tree[node];
        compute_leaf_layout(
            inputs,
            &data.style,
            |_, _| 0.0,
            |known, available| {
                if data.measured {
                    let input = measure_input(known, available, inputs.axis);
                    taffy_size((self.measure)(TaffyNode(node), input))
                } else {
                    taffy::Size::ZERO
                }
            },
        )
    }
}

impl<M> TraversePartialTree for LayoutPass<'_, M> {
    type ChildIter<'a>
        = Copied<slice::Iter<'a, NodeId>>
    where
        Self: 'a;

    fn child_ids(&self, parent: NodeId) -> Self::ChildIter<'_> {
        self.tree[parent].children.iter().copied()
    }

    fn child_count(&self, parent: NodeId) -> usize {
        self.tree[parent].children.len()
    }

    fn get_child_id(&self, parent: NodeId, index: usize) -> NodeId {
        self.tree[parent].children[index]
    }
}

impl<M> LayoutPartialTree for LayoutPass<'_, M>
where
    M: FnMut(TaffyNode, MeasureInput) -> Size,
{
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type CustomIdent = String;

    fn get_core_container_style(&self, node: NodeId) -> &Style {
        &self.tree[node].style
    }

    fn set_unrounded_layout(&mut self, node: NodeId, layout: &Layout) {
        self.tree[node].layout = node_layout(layout);
    }

    fn compute_child_layout(&mut self, node: NodeId, inputs: LayoutInput) -> LayoutOutput {
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return compute_hidden_layout(self, node);
        }
        compute_cached_layout(self, node, inputs, |pass, node, inputs| {
            let data = &pass.tree[node];
            match data.style.display {
                Display::None => compute_hidden_layout(pass, node),
                _ if data.children.is_empty() => pass.compute_leaf(node, inputs),
                Display::Flex => compute_flexbox_layout(pass, node, inputs),
                Display::Grid => compute_grid_layout(pass, node, inputs),
            }
        })
    }
}

impl<M> CacheTree for LayoutPass<'_, M> {
    fn cache_get(&mut self, node: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.tree[node].cache.get(input, self.number)
    }

    fn cache_store(&mut self, node: NodeId, input: &LayoutInput, output: LayoutOutput) {
        self.tree[node].cache.store(input, output, self.number);
    }

    fn cache_clear(&mut self, node: NodeId) {
        self.tree[node].cache.clear();
    }
}

impl<M> LayoutFlexboxContainer for LayoutPass<'_, M>
where
    M: FnMut(TaffyNode, MeasureInput) -> Size,
{
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, node: NodeId) -> &Style {
        &self.tree[node].style
    }

    fn get_flexbox_child_style(&self, child: NodeId) -> &Style {
        &self.tree[child].style
    }
}

impl<M> LayoutGridContainer for LayoutPass<'_, M>
where
    M: FnMut(TaffyNode, MeasureInput) -> Size,
{
    type GridContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type GridItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_grid_container_style(&self, node: NodeId) -> &Style {
        &self.tree[node].style
    }

    fn get_grid_child_style(&self, child: NodeId) -> &Style {
        &self.tree[child].style
    }
}
