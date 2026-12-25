use std::ops::{Index, IndexMut};

/// Boxed values with keys, for a tree whose nodes come and go.
///
/// The slots never shrink, so each one holds a box: a removed value gives its memory back. A key
/// holds the index of its slot and the generation of its value. Each removal starts a new
/// generation, so the key of a removed value never reaches the value that takes its slot.
pub(crate) struct Slab<T> {
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
}

struct Slot<T> {
    generation: u32,
    value: Option<Box<T>>,
}

impl<T> Default for Slab<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
        }
    }
}

impl<T> Slab<T> {
    pub(crate) fn len(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    pub(crate) fn insert(&mut self, value: T) -> u64 {
        let index = self.free.pop().unwrap_or_else(|| {
            self.slots.push(Slot {
                generation: 0,
                value: None,
            });
            (self.slots.len() - 1) as u32
        });
        let slot = &mut self.slots[index as usize];
        slot.value = Some(Box::new(value));
        u64::from(slot.generation) << 32 | u64::from(index)
    }

    pub(crate) fn remove(&mut self, key: u64) -> Option<Box<T>> {
        let (index, generation) = parts(key);
        let slot = self.slots.get_mut(index as usize)?;
        if slot.generation != generation {
            return None;
        }
        let removed = slot.value.take()?;
        slot.generation = slot.generation.wrapping_add(1);
        self.free.push(index);
        Some(removed)
    }
}

impl<T> Index<u64> for Slab<T> {
    type Output = T;

    fn index(&self, key: u64) -> &T {
        let (index, generation) = parts(key);
        match &self.slots[index as usize] {
            Slot {
                generation: current,
                value: Some(value),
            } if *current == generation => value,
            _ => panic!("key {key:#x} was used after its value was removed"),
        }
    }
}

impl<T> IndexMut<u64> for Slab<T> {
    fn index_mut(&mut self, key: u64) -> &mut T {
        let (index, generation) = parts(key);
        match &mut self.slots[index as usize] {
            Slot {
                generation: current,
                value: Some(value),
            } if *current == generation => value,
            _ => panic!("key {key:#x} was used after its value was removed"),
        }
    }
}

/// The slot index and the generation that a key holds.
fn parts(key: u64) -> (u32, u32) {
    (key as u32, (key >> 32) as u32)
}

#[cfg(test)]
mod tests {
    use super::Slab;

    #[test]
    fn a_freed_slot_is_used_again_under_a_new_key() {
        let mut slab = Slab::default();
        let first = slab.insert("first");
        assert_eq!(slab.remove(first).as_deref(), Some(&"first"));
        let second = slab.insert("second");
        assert_eq!((slab.slots.len(), slab.len()), (1, 1));
        assert_eq!(slab.remove(first), None);
        assert_eq!(slab[second], "second");
    }

    #[test]
    #[should_panic(expected = "after its value was removed")]
    fn a_removed_key_does_not_read_the_value_in_its_old_slot() {
        let mut slab = Slab::default();
        let first = slab.insert("first");
        slab.remove(first);
        slab.insert("second");
        let _ = slab[first];
    }
}
