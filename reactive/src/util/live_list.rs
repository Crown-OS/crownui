use smallvec::{Array, SmallVec};

/// Appends `item`, first dropping dead entries when the list is full. Disposed nodes stay listed
/// until then, so freeing many of them never searches a shared list once per node.
pub(crate) fn push_live<A: Array<Item: Copy>>(
    list: &mut SmallVec<A>,
    item: A::Item,
    is_live: impl Fn(A::Item) -> bool,
) {
    if list.len() == list.capacity() {
        list.retain(|entry| is_live(*entry));
        if list.len() > list.capacity() / 2 {
            list.reserve(list.len());
        }
    }
    list.push(item);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_entries_forever_does_not_grow_the_list() {
        let mut list: SmallVec<[u32; 4]> = SmallVec::new();
        for item in 0..10_000 {
            push_live(&mut list, item, |entry| entry + 10 > item);
        }
        assert!(list.capacity() <= 32, "{}", list.capacity());
        assert!((9_990..10_000).all(|item| list.contains(&item)));
    }
}
