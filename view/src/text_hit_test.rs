use geometry::Point;
use graphics::TextHit;

use crate::{
    Cx, NodeId,
    node::{HitTesting, NodeContent},
};

impl Cx {
    /// Keeps the drawn layout of the text node `node` for [`Cx::hit_test_text`].
    pub fn keep_text_layout(&mut self, node: NodeId) {
        if let Some(element) = self.tree.get_mut(node)
            && let NodeContent::Text(content) = &mut element.content
        {
            content.hit_testing = HitTesting::On(None);
        }
    }

    /// The character of the text node `node` nearest to `position`, relative to where its text
    /// starts. `None` before the first layout after [`Cx::keep_text_layout`].
    pub fn hit_test_text(&self, node: NodeId, position: Point) -> Option<TextHit> {
        let NodeContent::Text(content) = &self.tree.get(node)?.content else {
            return None;
        };
        let HitTesting::On(Some(layout)) = &content.hit_testing else {
            return None;
        };
        Some(layout.hit_test(&content.text, position))
    }
}
