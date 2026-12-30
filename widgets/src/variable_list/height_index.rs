use std::{collections::HashMap, hash::Hash, ops::Range};

/// Where every row of a list sits, from measured heights and an estimate for the rest.
pub(super) struct HeightIndex<K> {
    estimate: f32,
    keys: Vec<K>,
    positions: HashMap<K, usize>,
    measured: HashMap<K, f32>,
    /// The top of every row, followed by the height of the whole list.
    edges: Vec<f32>,
}

impl<K: Hash + Eq + Clone> HeightIndex<K> {
    pub(super) fn new(estimate: f32) -> Self {
        let estimate = if estimate.is_finite() {
            estimate.max(1.0)
        } else {
            1.0
        };
        Self {
            estimate,
            keys: Vec::new(),
            positions: HashMap::new(),
            measured: HashMap::new(),
            edges: vec![0.0],
        }
    }

    pub(super) fn keys(&self) -> &[K] {
        &self.keys
    }

    pub(super) fn position(&self, key: &K) -> Option<usize> {
        self.positions.get(key).copied()
    }

    /// Takes the new order of rows, forgetting the heights of rows that are gone.
    pub(super) fn replace_keys(&mut self, keys: Vec<K>) {
        self.positions = keys.iter().cloned().zip(0..).collect();
        self.measured
            .retain(|key, _| self.positions.contains_key(key));
        self.keys = keys;
        self.stack_rows();
    }

    /// Records laid-out heights; rows that are no longer listed are ignored.
    pub(super) fn measure(&mut self, heights: Vec<(K, f32)>) {
        let mut changed = false;
        for (key, height) in heights {
            if self.positions.contains_key(&key) {
                let previous = self.measured.insert(key, height);
                changed |= previous.unwrap_or(self.estimate) != height;
            }
        }
        if changed {
            self.stack_rows();
        }
    }

    fn stack_rows(&mut self) {
        let mut bottom = 0.0;
        self.edges.clear();
        self.edges.push(bottom);
        for key in &self.keys {
            bottom += self.measured.get(key).copied().unwrap_or(self.estimate);
            self.edges.push(bottom);
        }
    }

    pub(super) fn total_height(&self) -> f32 {
        self.edges.last().copied().unwrap_or_default()
    }

    pub(super) fn top(&self, position: usize) -> f32 {
        self.edges.get(position).copied().unwrap_or_default()
    }

    pub(super) fn height(&self, position: usize) -> f32 {
        (self.top(position + 1) - self.top(position)).max(0.0)
    }

    /// The row covering `offset`, or the nearest one when `offset` is outside the list.
    pub(super) fn row_at(&self, offset: f32) -> Option<usize> {
        let last = self.keys.len().checked_sub(1)?;
        let after = self.edges.partition_point(|top| *top <= offset);
        Some(after.saturating_sub(1).min(last))
    }

    /// The rows in view, with `overscan` more on each side.
    pub(super) fn window(&self, offset: f32, extent: f32, overscan: usize) -> Range<usize> {
        let Some(first) = self.row_at(offset) else {
            return 0..0;
        };
        let end = self
            .edges
            .partition_point(|top| *top < offset + extent.max(0.0));
        let end = end.max(first + 1);
        first.saturating_sub(overscan)..(end + overscan).min(self.keys.len())
    }
}
