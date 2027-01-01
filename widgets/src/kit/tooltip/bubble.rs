use geometry::Size;
use reactive::{Memo, Signal};
use semantics::Role;
use view::{Cx, Edges, Element, Kind, NodeId, Semantic, StyleProp, Styled, bind};

use super::{attach::TooltipSide, hover::AnchorFrame, metrics::*};
use crate::{
    kit::{INTER_FAMILY, use_theme},
    text::text,
    util::{glass::glass_surface, spring, themed::bind_themed_style},
};

/// The kind behind the small label a [`tooltip`](super::tooltip) shows.
pub struct TooltipBubbleKind {
    label: Memo<String>,
    frame: Signal<AnchorFrame>,
    bubble_size: Signal<Size>,
    side: TooltipSide,
}

impl Kind for TooltipBubbleKind {
    const NAME: &'static str = "kit_tooltip_bubble";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let label = self.label;
        let frame = self.frame;
        let bubble_size = self.bubble_size;
        let side = self.side;
        cx.set_role(node, Role::Tooltip);
        let size = cx.observe_size(node);
        cx.effect(move |runtime| {
            let measured = size.get(runtime);
            if bubble_size.with_untracked(runtime, |current| *current != measured) {
                bubble_size.set(runtime, measured);
            }
        });
        if side == TooltipSide::Below {
            cx.bind_style(node, move |runtime| {
                let left = frame.get(runtime).label_left(size.get(runtime).width);
                StyleProp::Margin(Edges::Left, left)
            });
        }
        let plate = glass_surface(cx, node, theme, RADIUS);
        bind_themed_style(cx, node, theme, |theme| {
            StyleProp::TextColor(theme.menu.text)
        });
        cx.set_children(node, (plate, text(bind(move |runtime| label.get(runtime)))));
    }
}

pub(super) fn tooltip_bubble(
    label: Memo<String>,
    frame: Signal<AnchorFrame>,
    bubble_size: Signal<Size>,
    flipped: bool,
    side: TooltipSide,
) -> Element<TooltipBubbleKind> {
    let slide = match (side, flipped) {
        (TooltipSide::Right, _) => 0.0,
        (_, true) => 4.0,
        (_, false) => -4.0,
    };
    let origin_y = match (side, flipped) {
        (TooltipSide::Right, _) => 0.5,
        (_, true) => 1.0,
        (_, false) => 0.0,
    };
    Element::new(TooltipBubbleKind {
        label,
        frame,
        bubble_size,
        side,
    })
    .label(bind(move |runtime| label.get(runtime)))
    .shrink(0.0)
    .max_w(bind(move |runtime| {
        frame.get(runtime).max_bubble_width(side)
    }))
    .px(H_PADDING)
    .py(V_PADDING)
    .border(BORDER_WIDTH)
    .rounded(RADIUS)
    .text_size(TEXT_SIZE)
    .leading(LINE_HEIGHT)
    .font_family(INTER_FAMILY)
    .pointer_events_none()
    .origin(if side == TooltipSide::Right { 0.0 } else { 0.5 }, origin_y)
    .enter(|style| style.opacity(0.0).scale(APPEAR_SCALE).translate_y(slide))
    .exit(|style| style.opacity(0.0).scale(APPEAR_SCALE))
    .transition(spring::crisp())
}
