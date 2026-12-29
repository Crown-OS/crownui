use view::{Cx, Edges, Kind, NodeId, StyleProp, Styled, View};

use crate::{
    kit::{use_control_style, use_theme},
    text::text,
    util::themed::themed,
};

pub(super) const PADDING_VERTICAL: f32 = 14.0;
pub(super) const GAP: f32 = 12.0;

/// The kind behind [`setting_row`](super::setting_row).
pub struct SettingRowKind<C> {
    pub(super) label: String,
    pub(super) control: C,
}

impl<C: View> Kind for SettingRowKind<C> {
    const NAME: &'static str = "kit_setting_row";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let style = use_control_style(cx);
        style.bind_family(cx, node);
        let viewport = cx.window_size();
        let bounds = cx.observe_size(node);
        let compact = move |runtime: &mut reactive::Runtime| {
            let measured = bounds.get(runtime).width;
            let width = if measured > 0.0 {
                measured
            } else {
                viewport.get(runtime).width
            };
            width > 0.0 && width < 356.0
        };
        cx.bind_style(node, move |runtime| {
            StyleProp::FlexDirection(if compact(runtime) {
                layouting::FlexDirection::Column
            } else {
                layouting::FlexDirection::Row
            })
        });
        cx.bind_style(node, move |runtime| {
            StyleProp::AlignItems(if compact(runtime) {
                layouting::Align::Start
            } else {
                layouting::Align::Center
            })
        });
        cx.bind_style(node, move |runtime| {
            StyleProp::Padding(Edges::Horizontal, style.metrics(runtime).row_inset)
        });
        let label = text(self.label)
            .text_size(view::bind(move |runtime| style.metrics(runtime).text_size))
            .grow(1.0)
            .text_color(themed(theme, |theme| theme.text.body));
        cx.set_children(node, (label, self.control));
    }
}
