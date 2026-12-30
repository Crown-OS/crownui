use std::{collections::HashMap, hash::Hash};

use geometry::Vector;
use layouting::{Dimension, FlexDirection, Position};
use reactive::{Memo, Signal};
use view::{
    Cx, Element, Kind, NodeId, ScrollHandle, SizeProperty, StyleProp, Styled, View, for_each,
};

use super::{anchored_rows::AnchoredRows, row::VariableRowKind};
use crate::{scroll_options::ScrollOptions, scroll_view::scroll_view};

const OVERSCAN_ROWS: usize = 4;

/// The kind behind [`variable_list`].
pub struct VariableListKind<T, K, F> {
    items: Signal<Vec<T>>,
    key: fn(&T) -> K,
    estimated_height: f32,
    handle: Option<ScrollHandle>,
    row: F,
}

/// The keys of all items. Equality ignores `revision`, so the memo holding this changes, and
/// the revision with it, only when keys are added, removed or moved.
struct ListKeys<K> {
    revision: u64,
    keys: Vec<K>,
}

impl<K: PartialEq> PartialEq for ListKeys<K> {
    fn eq(&self, other: &Self) -> bool {
        self.keys == other.keys
    }
}

/// What the list and its mounted rows share.
struct ListSignals<T, K> {
    window: Signal<Vec<T>>,
    tops: Signal<HashMap<K, f32>>,
    total_height: Signal<f32>,
    /// Heights the rows laid out to, waiting for the list to take them.
    heights: Signal<Vec<(K, f32)>>,
}

impl<T, K> Clone for ListSignals<T, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, K> Copy for ListSignals<T, K> {}

impl<T, K, F, V> Kind for VariableListKind<T, K, F>
where
    T: Clone + PartialEq + 'static,
    K: Hash + Eq + Clone + 'static,
    F: FnMut(&mut Cx, Signal<T>) -> V + 'static,
    V: View,
{
    const NAME: &'static str = "variable_list";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let Self {
            items,
            key,
            estimated_height,
            handle,
            mut row,
        } = self;
        let handle = handle.unwrap_or_else(|| ScrollHandle::new(cx));
        let signals = ListSignals {
            window: cx.signal(Vec::new()),
            tops: cx.signal(HashMap::new()),
            total_height: cx.signal(0.0),
            heights: cx.signal(Vec::new()),
        };
        keep_window(cx, items, key, estimated_height, handle, signals);
        let rows = for_each(signals.window, key, move |cx, item: Signal<T>| {
            let row_key = item.with_untracked(cx, key);
            Element::new(VariableRowKind {
                key: row_key,
                tops: signals.tops,
                heights: signals.heights,
                content: row(cx, item),
            })
        });
        let content = Element::new(VariableContentKind {
            total_height: signals.total_height,
            rows,
        });
        let scroller = scroll_view(content).scroll_handle(handle).flex_1();
        cx.set_default_style(node, StyleProp::FlexDirection(FlexDirection::Column));
        cx.set_default_style(
            node,
            StyleProp::Size(SizeProperty::MinHeight, Dimension::Length(0.0)),
        );
        cx.set_children(node, scroller);
    }
}

/// Recomputes which rows are mounted, where they are and where the list is scrolled, whenever
/// the items, a measured height, the viewport or the offset change.
fn keep_window<T, K>(
    cx: &mut Cx,
    items: Signal<Vec<T>>,
    key: fn(&T) -> K,
    estimated_height: f32,
    handle: ScrollHandle,
    signals: ListSignals<T, K>,
) where
    T: Clone + PartialEq + 'static,
    K: Hash + Eq + Clone + 'static,
{
    let mut revision = 0_u64;
    let keys: Memo<ListKeys<K>> = cx.memo(move |runtime| {
        revision += 1;
        ListKeys {
            revision,
            keys: items.with(runtime, |items| items.iter().map(key).collect()),
        }
    });
    let mut anchored = AnchoredRows::new(estimated_height);
    let mut seen_revision = 0;
    cx.effect(move |runtime| {
        let offset = handle.offset().get(runtime);
        let viewport = handle.size().get(runtime);
        anchored.follow_scroll(offset.y);

        let changed_keys = keys.with(runtime, |list| {
            (list.revision != seen_revision).then(|| (list.revision, list.keys.clone()))
        });
        if let Some((revision, keys)) = changed_keys {
            seen_revision = revision;
            anchored.replace_keys(keys);
        }
        if signals.heights.with(runtime, |heights| !heights.is_empty()) {
            let mut measured = Vec::new();
            signals
                .heights
                .update(runtime, |heights| measured = std::mem::take(heights));
            anchored.rows.measure(measured);
        }

        let settled = anchored.settle(offset.y, viewport.height);
        let range = anchored
            .rows
            .window(settled, viewport.height, OVERSCAN_ROWS);
        let tops: HashMap<K, f32> = range
            .clone()
            .filter_map(|position| {
                let key = anchored.rows.keys().get(position)?;
                Some((key.clone(), anchored.rows.top(position)))
            })
            .collect();
        let window = items.with(runtime, |items| {
            items.get(range).map(<[T]>::to_vec).unwrap_or_default()
        });

        let total_height = anchored.rows.total_height();
        if signals
            .total_height
            .with_untracked(runtime, |current| *current != total_height)
        {
            signals.total_height.set(runtime, total_height);
        }
        if signals
            .tops
            .with_untracked(runtime, |current| *current != tops)
        {
            signals.tops.set(runtime, tops);
        }
        if signals
            .window
            .with_untracked(runtime, |current| *current != window)
        {
            signals.window.set(runtime, window);
        }
        if settled != offset.y {
            handle.offset().set(runtime, Vector::new(offset.x, settled));
        }
    });
}

/// The scrolled content: as tall as all rows together, holding the mounted ones.
struct VariableContentKind<R> {
    total_height: Signal<f32>,
    rows: R,
}

impl<R: View> Kind for VariableContentKind<R> {
    const NAME: &'static str = "variable_content";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let total_height = self.total_height;
        cx.set_default_style(node, StyleProp::Position(Position::Relative));
        cx.set_default_style(node, StyleProp::FlexDirection(FlexDirection::Column));
        cx.set_default_style(node, StyleProp::Shrink(0.0));
        cx.bind_style(node, move |runtime| {
            StyleProp::Size(
                SizeProperty::Height,
                Dimension::Length(total_height.get(runtime)),
            )
        });
        let rows = cx.build(self.rows);
        cx.adopt_children(node, vec![rows]);
    }
}

impl<T, K, F, V> ScrollOptions for Element<VariableListKind<T, K, F>>
where
    T: Clone + PartialEq + 'static,
    K: Hash + Eq + Clone + 'static,
    F: FnMut(&mut Cx, Signal<T>) -> V + 'static,
    V: View,
{
    fn scroll_handle(self, handle: ScrollHandle) -> Self {
        self.configure(|kind| kind.handle = Some(handle))
    }
}

/// A vertically scrolling list that mounts only the rows in view (plus overscan), each as tall
/// as its content lays out to. Rows not yet laid out count as `estimated_height`.
///
/// The row at the top of the viewport stays where it is while items are inserted or removed
/// above it, rows change height, or the viewport is resized. `key` must be unique per item.
pub fn variable_list<T, K, V, F>(
    items: Signal<Vec<T>>,
    key: fn(&T) -> K,
    estimated_height: f32,
    row: F,
) -> Element<VariableListKind<T, K, F>>
where
    T: Clone + PartialEq + 'static,
    K: Hash + Eq + Clone + 'static,
    V: View,
    F: FnMut(&mut Cx, Signal<T>) -> V + 'static,
{
    Element::new(VariableListKind {
        items,
        key,
        estimated_height,
        handle: None,
        row,
    })
}
