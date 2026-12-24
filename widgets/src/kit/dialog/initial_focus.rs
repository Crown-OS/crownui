use view::{ElementTree, NodeId};

/// The first control inside `panel` that can take focus, in document order.
pub(super) fn first_focusable(tree: &ElementTree, panel: NodeId) -> Option<NodeId> {
    let mut stack = vec![panel];
    while let Some(id) = stack.pop() {
        let Some(node) = tree.get(id).filter(|node| !node.visual().hidden) else {
            continue;
        };
        if id != panel && node.is_focusable() {
            return Some(id);
        }
        stack.extend(node.children().iter().rev().copied());
    }
    None
}
