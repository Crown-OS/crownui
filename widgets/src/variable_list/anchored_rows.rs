use std::hash::Hash;

use super::height_index::HeightIndex;

/// The row at the top of the viewport and how far into it the viewport starts.
struct ScrollAnchor<K> {
    key: K,
    into_row: f32,
}

/// Row positions together with the scroll anchor that survives changes to them.
pub(super) struct AnchoredRows<K> {
    pub(super) rows: HeightIndex<K>,
    anchor: Option<ScrollAnchor<K>>,
    /// The offset this list last agreed on; any other offset means someone scrolled.
    settled_offset: f32,
}

impl<K: Hash + Eq + Clone> AnchoredRows<K> {
    pub(super) fn new(estimate: f32) -> Self {
        Self {
            rows: HeightIndex::new(estimate),
            anchor: None,
            settled_offset: 0.0,
        }
    }

    /// Moves the anchor if the list was scrolled. Call before changing any row, so the offset is
    /// read against the positions it was scrolled over.
    pub(super) fn follow_scroll(&mut self, offset: f32) {
        if offset != self.settled_offset {
            self.anchor = self.anchor_at(offset);
        }
    }

    /// Takes a new order of rows. When the anchor row is removed, the next surviving row takes
    /// the top of the viewport, or else the previous one.
    pub(super) fn replace_keys(&mut self, keys: Vec<K>) {
        let removed_at = self
            .anchor
            .as_ref()
            .filter(|anchor| !keys.contains(&anchor.key))
            .and_then(|anchor| self.rows.position(&anchor.key));
        let previous = removed_at.map(|position| (position, self.rows.keys().to_vec()));
        self.rows.replace_keys(keys);
        let Some((position, previous)) = previous else {
            return;
        };
        let (before, after) = previous.split_at(position.min(previous.len()));
        self.anchor = after
            .iter()
            .chain(before.iter().rev())
            .find(|key| self.rows.position(key).is_some())
            .map(|key| ScrollAnchor {
                key: key.clone(),
                into_row: 0.0,
            });
    }

    /// The offset that keeps the anchor where it was, inside the content once the viewport has a
    /// height. `current` stands when there is nothing to anchor to.
    pub(super) fn settle(&mut self, current: f32, viewport_height: f32) -> f32 {
        let anchored = self.anchor.as_ref().and_then(|anchor| {
            let position = self.rows.position(&anchor.key)?;
            let top = self.rows.top(position);
            let bottom = top + self.rows.height(position);
            // Keep at least one logical pixel of a collapsed row visible.
            Some((top + anchor.into_row).min((bottom - 1.0).max(top)))
        });
        let mut offset = anchored.unwrap_or(current);
        if viewport_height > 0.0 {
            let limit = (self.rows.total_height() - viewport_height).max(0.0);
            offset = offset.clamp(0.0, limit);
        }
        self.anchor = self.anchor_at(offset);
        self.settled_offset = offset;
        offset
    }

    fn anchor_at(&self, offset: f32) -> Option<ScrollAnchor<K>> {
        let position = self.rows.row_at(offset)?;
        let key = self.rows.keys().get(position)?.clone();
        Some(ScrollAnchor {
            key,
            into_row: offset - self.rows.top(position),
        })
    }
}

#[test]
fn collapse_and_expansion_keep_the_same_key() {
    let mut feed = AnchoredRows::new(100.0);
    feed.replace_keys(vec![1, 2, 3, 4]);
    feed.follow_scroll(180.0);
    feed.rows.measure(vec![(2, 40.0)]);
    let collapsed = feed.settle(180.0, 100.0);
    assert_eq!(collapsed, 139.0);
    feed.rows.measure(vec![(2, 100.0)]);
    assert_eq!(feed.settle(collapsed, 100.0), 139.0);
}
