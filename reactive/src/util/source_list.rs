use rustc_hash::FxHashSet;
use smallvec::SmallVec;

use crate::handles::SignalId;

/// Up to this length, a search from the front costs less than a hash lookup.
const LONGEST_SEARCH: usize = 32;

/// The distinct signals an observer read in one run, in the order of the first read.
#[derive(Default)]
pub(crate) struct SourceList {
    signals: SmallVec<[SignalId; 4]>,
    /// Every signal again, once the list is longer than [`LONGEST_SEARCH`].
    index: Option<Box<FxHashSet<SignalId>>>,
}

impl SourceList {
    pub(crate) fn as_slice(&self) -> &[SignalId] {
        &self.signals
    }

    pub(crate) fn contains(&self, signal: &SignalId) -> bool {
        match &self.index {
            Some(index) => index.contains(signal),
            None => self.signals.contains(signal),
        }
    }

    /// Appends a signal that is not in the list yet.
    pub(crate) fn push(&mut self, signal: SignalId) {
        self.signals.push(signal);
        if self.signals.len() > LONGEST_SEARCH {
            let index = self.index.get_or_insert_default();
            index.extend(&self.signals[index.len()..]);
        }
    }
}
