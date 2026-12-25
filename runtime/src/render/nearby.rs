use geometry::{Insets, Rect, Size};
use view::NodeKey;

use super::Painted;

/// The children of a node that are near what its ancestors' clips show, in paint order. Until
/// another child changes, a frame goes through these alone, so a long list costs as much as the
/// rows around its viewport.
pub(crate) struct Nearby {
    pub(crate) children: Vec<NodeKey>,
    /// Where the other children draw, in their parent's content coordinates.
    pub(crate) others: Painted,
    /// The other children draw nothing in here.
    area: Rect,
}

impl Nearby {
    /// No children yet, around content of which `visible` shows. A viewport's size on every side
    /// can scroll in before the others have to be looked at.
    pub(crate) fn around(visible: Rect) -> Self {
        let Size { width, height } = visible.size;
        Self {
            children: Vec::new(),
            others: Painted::Nothing,
            area: visible.inset(Insets::symmetric(-width, -height)),
        }
    }

    pub(crate) fn covers(&self, visible: Rect) -> bool {
        self.area.min_x() <= visible.min_x()
            && self.area.min_y() <= visible.min_y()
            && self.area.max_x() >= visible.max_x()
            && self.area.max_y() >= visible.max_y()
    }

    /// Adds a child that draws at `painted`, `None` when a top-layer descendant draws elsewhere.
    pub(crate) fn add(&mut self, child: NodeKey, painted: Option<Painted>) {
        match painted.filter(|painted| painted.clipped(self.area) == Painted::Nothing) {
            Some(painted) => self.others = self.others.union(painted),
            None => self.children.push(child),
        }
    }
}
