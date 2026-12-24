use std::ops::Range;

/// The character of a shaped text under, or nearest to, a point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextHit {
    /// The bytes of the character's cluster.
    pub cluster: Range<usize>,
    /// Whether the point is nearer the cluster's end than its start, in reading order.
    pub trailing: bool,
}

impl TextHit {
    /// Where a click there places the caret.
    pub fn caret(&self) -> usize {
        if self.trailing {
            self.cluster.end
        } else {
            self.cluster.start
        }
    }
}
