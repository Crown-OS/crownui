use semantics::Role;
use view::{Cx, Kind, NodeId, Semantic, Styled, ViewSeq};

use crate::{
    kit::{card, use_control_style, use_theme},
    text::text,
    util::themed::themed,
};

pub(super) const HEADING_GAP: f32 = 8.0;
const HEADING_INSET: f32 = 4.0;

/// The kind behind [`section`](super::section).
pub struct SectionKind<C> {
    pub(super) title: String,
    pub(super) children: C,
}

impl<C: ViewSeq> Kind for SectionKind<C> {
    const NAME: &'static str = "kit_section";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let style = use_control_style(cx);
        style.bind_family(cx, node);
        let heading = text(self.title)
            .role(Role::Heading)
            .text_size(view::bind(move |runtime| {
                style.metrics(runtime).text_size - 2.0
            }))
            .font_semibold()
            .px(HEADING_INSET)
            .text_color(themed(theme, |theme| theme.text.muted));
        let rows = card(self.children).self_stretch().overflow_hidden();
        cx.set_children(node, (heading, rows));
    }
}
