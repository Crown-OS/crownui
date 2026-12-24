use std::ops::{Index, IndexMut};

use taffy::NodeId;

use crate::{node_data::NodeData, util::slab::Slab};

/// The nodes of an engine and the links between them.
#[derive(Default)]
pub(crate) struct NodeTree {
    nodes: Slab<NodeData>,
}

impl NodeTree {
    pub(crate) fn len(&self) -> usize {
        self.nodes.len()
    }

    pub(crate) fn insert(&mut self, data: NodeData) -> NodeId {
        self.nodes.insert(data).into()
    }

    /// Removes a node and detaches it from its parent and its children.
    pub(crate) fn remove(&mut self, node: NodeId) {
        let Some(removed) = self.nodes.remove(node.into()) else {
            return;
        };
        for child in removed.children {
            self[child].parent = None;
        }
        if let Some(parent) = removed.parent {
            self.detach_child(parent, node);
        }
    }

    /// Replaces the children of `parent`. A child that has another parent moves.
    pub(crate) fn set_children(&mut self, parent: NodeId, children: Vec<NodeId>) {
        for previous in std::mem::take(&mut self[parent].children) {
            self[previous].parent = None;
        }
        for &child in &children {
            if let Some(previous_parent) = self[child].parent.replace(parent) {
                self.detach_child(previous_parent, child);
            }
        }
        self[parent].children = children;
        self.mark_dirty(parent);
    }

    /// Forgets the results of `node` and of each ancestor that can depend on them.
    ///
    /// An ancestor without results is dirty already, and so are the nodes above it.
    pub(crate) fn mark_dirty(&mut self, node: NodeId) {
        let mut next = Some(node);
        while let Some(current) = next {
            let data = &mut self[current];
            if data.cache.is_empty() {
                break;
            }
            data.cache.clear();
            next = data.parent;
        }
    }

    fn detach_child(&mut self, parent: NodeId, child: NodeId) {
        self[parent].children.retain(|&other| other != child);
        self.mark_dirty(parent);
    }
}

impl Index<NodeId> for NodeTree {
    type Output = NodeData;

    fn index(&self, node: NodeId) -> &NodeData {
        &self.nodes[node.into()]
    }
}

impl IndexMut<NodeId> for NodeTree {
    fn index_mut(&mut self, node: NodeId) -> &mut NodeData {
        &mut self.nodes[node.into()]
    }
}
