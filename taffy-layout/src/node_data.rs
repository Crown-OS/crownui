use layouting::{LayoutStyle, NodeLayout};
use taffy::{NodeId, Style};

use crate::{convert::taffy_style, layout_cache::LayoutCache};

/// One node of the layout tree.
pub(crate) struct NodeData {
    pub(crate) style: Style,
    /// Whether the size of the node comes from the measure closure.
    pub(crate) measured: bool,
    /// Whether the node keeps its content size across the cross axis of a column parent.
    pub(crate) fit_cross: bool,
    pub(crate) parent: Option<NodeId>,
    pub(crate) children: Vec<NodeId>,
    pub(crate) cache: LayoutCache,
    pub(crate) layout: NodeLayout,
}

impl NodeData {
    pub(crate) fn new(style: &LayoutStyle, measured: bool) -> Self {
        Self {
            style: taffy_style(style),
            measured,
            fit_cross: fits_cross(style),
            parent: None,
            children: Vec::new(),
            cache: LayoutCache::default(),
            layout: NodeLayout::default(),
        }
    }

    pub(crate) fn set_style(&mut self, style: &LayoutStyle) {
        self.style = taffy_style(style);
        self.fit_cross = fits_cross(style);
    }
}

fn fits_cross(style: &LayoutStyle) -> bool {
    style.fit_cross && style.align_self.is_none()
}
