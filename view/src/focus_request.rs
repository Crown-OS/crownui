use crate::NodeId;

/// Keyboard focus that was asked for and not given yet.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FocusRequest {
    pub(crate) node: NodeId,
    /// Whether the node is scrolled into view.
    pub(crate) scrolls: bool,
}
