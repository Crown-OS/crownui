use crate::{Cx, NodeId, tree::ElementTree, ui::Ui};

/// A mounted node that keeps events inside it, and the node that had focus before it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Modal {
    node: NodeId,
    opener: Option<NodeId>,
}

impl Cx {
    /// Makes `node` modal while it is mounted, as a dialog or an open menu needs. Events inside
    /// it do not bubble out of it. Tab, the arrow keys and shortcuts stay inside it, keys go to it
    /// when nothing has focus, and focus returns to where it was once `node` is gone. The last
    /// node to ask owns the keyboard.
    pub fn set_modal(&mut self, node: NodeId) {
        let opener = self
            .tree
            .iter()
            .find(|(_, element)| element.interaction.focused)
            .map(|(id, _)| id);
        self.tree.modals.push(Modal { node, opener });
    }
}

impl ElementTree {
    /// Ends a path from a node to the root at the first modal on it.
    pub(crate) fn stop_at_modal(&self, path: &mut Vec<NodeId>) {
        let modal = path
            .iter()
            .position(|node| self.modals.iter().any(|modal| modal.node == *node));
        if let Some(modal) = modal {
            path.truncate(modal + 1);
        }
    }

    /// The nodes an event at `target` reaches, deepest first.
    pub(crate) fn event_path(&self, target: NodeId) -> Vec<NodeId> {
        let mut path = self.ancestors(target).collect();
        self.stop_at_modal(&mut path);
        path
    }

    /// The node keys go to when nothing has focus: the modal on top, or the root.
    pub(crate) fn keyboard_root(&self) -> Option<NodeId> {
        self.modals.last().map(|modal| modal.node).or(self.root())
    }

    /// Whether the keyboard may reach `id`: always, unless it is behind a modal.
    pub(crate) fn takes_keys(&self, id: NodeId) -> bool {
        self.modals
            .last()
            .is_none_or(|modal| self.ancestors(id).any(|ancestor| ancestor == modal.node))
    }
}

impl Ui {
    /// Forgets the modals among `removed` and gives focus back to what opened the last of them,
    /// unless focus is or was asked to be elsewhere.
    pub(crate) fn close_modals(&mut self, removed: &[NodeId]) {
        let mut opener = None;
        self.cx.tree.modals.retain(|modal| {
            let closed = removed.contains(&modal.node);
            if closed && opener.is_none() {
                opener = modal.opener;
            }
            !closed
        });
        if let Some(opener) = opener
            && self.focused.is_none()
            && self.cx.focus_request.is_none()
        {
            self.cx.request_focus_without_scrolling(opener);
        }
    }
}
