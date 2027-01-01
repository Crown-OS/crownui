use geometry::{Rect, Size};
use reactive::{ScopeId, Signal};
use view::{Cx, NodeId};

use super::{
    attach::TooltipSide,
    metrics::{BUBBLE_HEIGHT, DELAY, EDGE_MARGIN, GAP, MAX_WIDTH, MIN_BUBBLE_WIDTH},
};
use crate::util::{delays::Delays, scoped_frame::request_frame_in};

/// Where the anchor sits in the window when the tooltip is revealed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct AnchorFrame {
    /// The anchor's left edge, in window coordinates.
    pub(super) left: f32,
    /// The anchor's top edge, in window coordinates.
    pub(super) top: f32,
    /// The anchor's right edge, in window coordinates.
    pub(super) right: f32,
    /// The anchor's bottom edge, in window coordinates.
    pub(super) bottom: f32,
    /// The anchor's horizontal center, in window coordinates.
    pub(super) center: f32,
    /// The window's width.
    pub(super) window_width: f32,
    /// The window's height.
    pub(super) window_height: f32,
    /// Whether the label goes above the anchor.
    pub(super) flipped: bool,
}

impl AnchorFrame {
    pub(super) fn effective_bubble_height(measured_height: f32) -> f32 {
        if measured_height > 0.0 && measured_height.is_finite() {
            measured_height
        } else {
            BUBBLE_HEIGHT
        }
    }

    pub(super) fn place(anchor: Rect, window: Size, measured_height: f32) -> Self {
        let bubble_height = Self::effective_bubble_height(measured_height);
        let room_below = window.height - (anchor.max_y() + GAP);
        let room_above = anchor.min_y() - GAP;
        Self {
            left: anchor.min_x(),
            top: anchor.min_y(),
            right: anchor.max_x(),
            bottom: anchor.max_y(),
            center: anchor.center().x,
            window_width: window.width,
            window_height: window.height,
            flipped: room_below < bubble_height && room_above > room_below,
        }
    }

    /// The label's left edge in window coordinates: centered under the anchor, kept inside the
    /// window.
    pub(super) fn label_left(self, width: f32) -> f32 {
        let centered = self.center - width / 2.0;
        let limit = (self.window_width - EDGE_MARGIN - width).max(EDGE_MARGIN);
        centered.clamp(EDGE_MARGIN, limit)
    }

    pub(super) fn max_bubble_width(self, side: TooltipSide) -> f32 {
        if self.window_width <= 0.0 {
            return MAX_WIDTH;
        }
        let available = match side {
            TooltipSide::Below => self.window_width - 2.0 * EDGE_MARGIN,
            TooltipSide::Right => self.window_width - (self.right + GAP) - EDGE_MARGIN,
        };
        MAX_WIDTH.min(available.max(MIN_BUBBLE_WIDTH))
    }

    pub(super) fn top_offset(
        self,
        side: TooltipSide,
        anchor_height: f32,
        measured_height: f32,
    ) -> f32 {
        let bubble_height = Self::effective_bubble_height(measured_height);
        if self.window_height <= 0.0 {
            return match side {
                TooltipSide::Below => anchor_height + GAP,
                TooltipSide::Right => (anchor_height - bubble_height) / 2.0,
            };
        }
        let desired_y = match side {
            TooltipSide::Below if self.flipped => self.top - GAP - bubble_height,
            TooltipSide::Below => self.bottom + GAP,
            TooltipSide::Right => self.top + (anchor_height - bubble_height) / 2.0,
        };
        let max_y = (self.window_height - bubble_height).max(0.0);
        desired_y.clamp(0.0, max_y) - self.top
    }
}

/// Whether a tooltip shows and where, driven by the pointer resting on its anchor.
#[derive(Clone, Copy)]
pub(super) struct HoverReveal {
    pub(super) visible: Signal<bool>,
    pub(super) frame: Signal<AnchorFrame>,
    pub(super) bubble_size: Signal<Size>,
    delay: Delays,
    anchor: NodeId,
    scope: ScopeId,
}

impl HoverReveal {
    pub(super) fn new(cx: &mut Cx, anchor: NodeId, visible: bool) -> Self {
        let reveal = Self {
            visible: cx.signal(false),
            frame: cx.signal(AnchorFrame::default()),
            bubble_size: cx.signal(Size::ZERO),
            delay: Delays::new(cx),
            anchor,
            scope: cx.current_scope(),
        };
        if visible {
            cx.request_animation_frame(move |cx, _| reveal.reveal(cx));
        }
        reveal
    }

    /// Shows the tooltip once the pointer has rested for the delay, unless it leaves first.
    pub(super) fn arm(self, cx: &mut Cx) {
        self.delay.restart(cx, DELAY, move |cx, _| self.reveal(cx));
    }

    /// Hides the tooltip and cancels a pending reveal.
    pub(super) fn disarm(self, cx: &mut Cx) {
        self.delay.cancel(cx);
        if self.visible.with_untracked(cx, |visible| *visible) {
            self.visible.set(cx, false);
            self.bubble_size.set(cx, Size::ZERO);
        }
    }

    /// Shows the tooltip now.
    pub(super) fn reveal(self, cx: &mut Cx) {
        let tree = cx.tree();
        let window = tree
            .root()
            .and_then(|root| tree.get(root))
            .map(|root| root.geometry().rect.size)
            .unwrap_or_default();
        if window.is_empty() {
            request_frame_in(cx, self.scope, move |cx, _| self.reveal(cx));
            return;
        }
        let anchor = tree
            .get(self.anchor)
            .map(|anchor| anchor.geometry().window_rect)
            .unwrap_or_default();
        let already_visible = self.visible.with_untracked(cx, |visible| *visible);
        if !already_visible {
            self.bubble_size.set(cx, Size::ZERO);
        }
        let measured_height = self.bubble_size.with_untracked(cx, |size| size.height);
        let frame = AnchorFrame::place(anchor, window, measured_height);
        self.frame.set(cx, frame);
        self.visible.set(cx, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(center: f32) -> AnchorFrame {
        AnchorFrame {
            left: center - 14.0,
            center,
            window_width: 400.0,
            ..AnchorFrame::default()
        }
    }

    #[test]
    fn a_label_centers_under_its_anchor_when_it_fits() {
        assert_eq!(frame(200.0).label_left(100.0), 150.0);
    }

    #[test]
    fn a_label_near_an_edge_slides_back_inside_the_window() {
        assert_eq!(frame(20.0).label_left(100.0), EDGE_MARGIN);
        assert_eq!(frame(390.0).label_left(100.0), 400.0 - EDGE_MARGIN - 100.0);
    }

    #[test]
    fn wrapped_tooltip_uses_measured_height_to_flip_and_offset_above() {
        let anchor = Rect::from_xywh(20.0, 100.0, 60.0, 25.0);
        let window = Size::new(400.0, 145.0);
        let measured_height = 51.2;
        let placed = AnchorFrame::place(anchor, window, measured_height);
        assert!(placed.flipped);
        let top = placed.top_offset(TooltipSide::Below, anchor.size.height, measured_height);
        let bubble_top = anchor.min_y() + top;
        let bubble_bottom = bubble_top + measured_height;
        assert!((bubble_top - 42.8).abs() < 1e-4, "{bubble_top}");
        assert!((bubble_bottom - 94.0).abs() < 1e-4, "{bubble_bottom}");
    }

    #[test]
    fn one_line_fit_flips_once_wrapped_height_overflows_bottom() {
        let anchor = Rect::from_xywh(20.0, 100.0, 60.0, 25.0);
        let window = Size::new(400.0, 160.0);
        let initial = AnchorFrame::place(anchor, window, 0.0);
        assert!(!initial.flipped);
        let measured = AnchorFrame::place(anchor, window, 51.2);
        assert!(measured.flipped);
    }

    #[test]
    fn neither_side_fitting_picks_roomier_side_without_oscillating_and_clamps() {
        let anchor = Rect::from_xywh(20.0, 70.0, 60.0, 20.0);
        let window = Size::new(400.0, 100.0);
        let measured_height = 80.0;
        let placed = AnchorFrame::place(anchor, window, measured_height);
        assert!(placed.flipped);
        let top = placed.top_offset(TooltipSide::Below, anchor.size.height, measured_height);
        assert_eq!(anchor.min_y() + top, 0.0);
    }

    #[test]
    fn right_side_tooltip_centers_with_measured_height_and_caps_width() {
        let anchor = Rect::from_xywh(18.0, 20.0, 32.0, 36.0);
        let window = Size::new(260.0, 240.0);
        let placed = AnchorFrame::place(anchor, window, 51.2);
        assert!((placed.max_bubble_width(TooltipSide::Right) - 200.0).abs() < 1e-4);
        let top = placed.top_offset(TooltipSide::Right, anchor.size.height, 51.2);
        assert!((top - (36.0 - 51.2) / 2.0).abs() < 1e-4, "{top}");
    }
}
