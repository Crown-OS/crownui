use std::{collections::HashMap, hash::Hash};

use layouting::{FlexDirection, Position};
use reactive::Signal;
use view::{Cx, Edges, Kind, NodeId, StyleProp, View};

/// Places one row at the top its list gives it and reports the height it lays out to.
pub(super) struct VariableRowKind<K, V> {
    pub(super) key: K,
    pub(super) tops: Signal<HashMap<K, f32>>,
    pub(super) heights: Signal<Vec<(K, f32)>>,
    pub(super) content: V,
}

impl<K, V> Kind for VariableRowKind<K, V>
where
    K: Hash + Eq + Clone + 'static,
    V: View,
{
    const NAME: &'static str = "variable_row";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let Self {
            key,
            tops,
            heights,
            content,
        } = self;
        cx.set_default_style(node, StyleProp::Position(Position::Absolute));
        cx.set_default_style(node, StyleProp::Inset(Edges::Horizontal, 0.0));
        cx.set_default_style(node, StyleProp::FlexDirection(FlexDirection::Column));
        let top_key = key.clone();
        cx.bind_style(node, move |runtime| {
            let top = tops.with(runtime, |tops| tops.get(&top_key).copied());
            StyleProp::Inset(Edges::Top, top.unwrap_or_default())
        });
        let child = cx.build(content);
        cx.adopt_children(node, vec![child]);
        let size = cx.observe_size(node);
        cx.effect(move |runtime| {
            let size = size.get(runtime);
            // A row that has not been laid out yet has no width.
            if size.width > 0.0 {
                heights.update(runtime, |heights| heights.push((key.clone(), size.height)));
            }
        });
    }
}
