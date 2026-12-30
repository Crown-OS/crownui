use geometry::{Rect, Size, Vector};
use motion::Curve;
use reactive::{Runtime, Signal};
use view::{Cx, Element, Kind, NodeId, ScrollHandle, Styled};

use super::spring;

pub(crate) const PANEL_GAP: f32 = 5.0;
pub(crate) const PANEL_PADDING: f32 = 5.0;
const APPEAR_SCALE: f32 = 0.95;
const APPEAR_SLIDE: f32 = 8.0;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Placement {
    left: f32,
    width: f32,
    top: f32,
    height: f32,
    flipped: bool,
    lane_left: f32,
    lane_width: f32,
}

fn place_panel(
    anchor: Rect,
    anchor_size: Size,
    window_height: f32,
    panel_height: f32,
) -> Placement {
    let laid_out = !anchor.size.is_empty();
    let below = anchor.min_y() + anchor_size.height + PANEL_GAP;
    let room_below = window_height - below;
    let room_above = anchor.min_y() - PANEL_GAP;
    let flipped = laid_out && panel_height > room_below && room_above > room_below;
    let height = match (laid_out, flipped) {
        (false, _) => panel_height,
        (true, true) => panel_height.min(room_above),
        (true, false) => panel_height.min(room_below.max(0.0)),
    };
    Placement {
        left: 0.0,
        width: anchor_size.width,
        top: if flipped {
            -(height + PANEL_GAP)
        } else {
            anchor_size.height + PANEL_GAP
        },
        height,
        flipped,
        lane_left: if laid_out { -anchor.min_x() } else { 0.0 },
        lane_width: if laid_out {
            anchor.max_x()
        } else {
            anchor_size.width
        },
    }
}

/// A curve that settles in a single frame, for descendants that must not follow an ancestor's spring.
pub(crate) fn instant() -> Curve {
    Curve::linear(0)
}

/// Open state and placement of a panel that unfolds from an anchor node, flipping above it when
/// there is more room there. A panel taller than its side of the window is cut to fit, and its
/// rows scroll.
#[derive(Clone, Copy)]
pub(crate) struct AnchoredPopup {
    anchor: NodeId,
    anchor_size: Size,
    open: Signal<bool>,
    placement: Signal<Placement>,
    scroll: ScrollHandle,
}

impl AnchoredPopup {
    pub(crate) fn new(cx: &mut Cx, anchor: NodeId, anchor_size: Size) -> Self {
        Self {
            anchor,
            anchor_size,
            open: cx.signal(false),
            placement: cx.signal(Placement::default()),
            scroll: ScrollHandle::new(cx),
        }
    }

    pub(crate) fn open_signal(self) -> Signal<bool> {
        self.open
    }

    pub(crate) fn is_open(self, runtime: &mut Runtime) -> bool {
        self.open.get(runtime)
    }

    pub(crate) fn width(self, runtime: &mut Runtime) -> f32 {
        self.placement.with(runtime, |placement| placement.width)
    }

    pub(crate) fn left(self, runtime: &mut Runtime) -> f32 {
        self.placement.with(runtime, |placement| placement.left)
    }

    pub(crate) fn reposition(
        self,
        runtime: &mut Runtime,
        anchor: Rect,
        viewport: Size,
        panel_height: f32,
        sheet: bool,
    ) {
        if anchor.size.is_empty() || viewport.is_empty() {
            return;
        }
        let width = anchor.size.width.min(viewport.width);
        let mut placement = place_panel(anchor, anchor.size, viewport.height, panel_height);
        placement.width = width;
        placement.left = anchor.min_x().clamp(0.0, viewport.width - width) - anchor.min_x();
        if sheet {
            placement.height = panel_height.min(viewport.height * 0.75);
            placement.width = viewport.width;
            placement.left = -anchor.min_x();
            placement.top = viewport.height - placement.height - anchor.min_y();
            placement.flipped = false;
        }
        if self
            .placement
            .with_untracked(runtime, |current| *current != placement)
        {
            self.placement.set(runtime, placement);
        }
    }

    pub(crate) fn top(self, runtime: &mut Runtime) -> f32 {
        self.placement.with(runtime, |placement| placement.top)
    }

    /// The scroll position of the panel's rows.
    pub(crate) fn scroll(self) -> ScrollHandle {
        self.scroll
    }

    /// How much of the panel's rows shows at once.
    pub(crate) fn rows_height(self, runtime: &mut Runtime) -> f32 {
        self.placement.with(runtime, |placement| {
            (placement.height - PANEL_PADDING * 2.0).max(0.0)
        })
    }

    /// Scrolls as little as needed to show the row that spans `top` to `bottom`.
    pub(crate) fn show_row(self, runtime: &mut Runtime, top: f32, bottom: f32) {
        let height = self.rows_height(runtime);
        let offset = self.scroll.offset();
        let current = offset.get(runtime);
        let y = current.y.max(bottom - height).min(top);
        if y != current.y {
            offset.set(runtime, Vector::new(current.x, y));
        }
    }

    /// The horizontal band from the window's left edge to the anchor's right edge, as an offset
    /// from the anchor and a width: a panel pushed to the band's end hangs off the anchor's
    /// trailing edge and stays inside the window.
    pub(crate) fn trailing_lane(self, runtime: &mut Runtime) -> (f32, f32) {
        self.placement.with(runtime, |placement| {
            (placement.lane_left, placement.lane_width)
        })
    }

    pub(crate) fn reveal(self, cx: &mut Cx, panel_height: f32) {
        let tree = cx.tree();
        let window_height = tree
            .root()
            .and_then(|root| tree.get(root))
            .map_or(f32::INFINITY, |root| root.geometry().rect.size.height);
        let anchor = tree
            .get(self.anchor)
            .map_or(Rect::default(), |anchor| anchor.geometry().window_rect);
        let placement = place_panel(anchor, self.anchor_size, window_height, panel_height);
        self.placement.set(cx, placement);
        self.scroll.offset().set(cx, Vector::ZERO);
        self.open.set(cx, true);
    }

    pub(crate) fn dismiss(self, runtime: &mut Runtime) {
        if self.open.with_untracked(runtime, |open| *open) {
            self.open.set(runtime, false);
        }
    }

    pub(crate) fn toggle(self, cx: &mut Cx, panel_height: f32) {
        if self.open.get(cx) {
            self.dismiss(cx);
        } else {
            self.reveal(cx, panel_height);
        }
    }

    /// Fades and zooms `panel` in from, and back into, the edge it hangs off.
    pub(crate) fn appear<K: Kind>(self, cx: &Cx, panel: Element<K>) -> Element<K> {
        let flipped = self
            .placement
            .with_untracked(cx, |placement| placement.flipped);
        let slide = if flipped { APPEAR_SLIDE } else { -APPEAR_SLIDE };
        panel
            .origin(0.5, if flipped { 1.0 } else { 0.0 })
            .enter(|style| style.opacity(0.0).scale(APPEAR_SCALE).translate_y(slide))
            .exit(|style| style.opacity(0.0).scale(APPEAR_SCALE).translate_y(slide))
            .transition(spring::crisp())
    }
}

#[cfg(test)]
mod tests {
    use geometry::Point;

    use super::*;

    const ANCHOR_SIZE: Size = Size::new(100.0, 34.0);

    fn anchor_at(x: f32, y: f32) -> Rect {
        Rect::new(Point::new(x, y), ANCHOR_SIZE)
    }

    #[test]
    fn a_panel_with_room_hangs_below_the_anchor_after_the_gap() {
        let placement = place_panel(anchor_at(10.0, 20.0), ANCHOR_SIZE, 400.0, 160.0);
        assert_eq!((placement.top, placement.flipped), (39.0, false));
    }

    #[test]
    fn a_panel_without_room_below_flips_above_when_there_is_room_above() {
        let placement = place_panel(anchor_at(10.0, 300.0), ANCHOR_SIZE, 400.0, 160.0);
        assert_eq!((placement.top, placement.flipped), (-165.0, true));
    }

    #[test]
    fn a_panel_with_no_room_either_way_is_cut_to_the_larger_side() {
        let below = place_panel(anchor_at(10.0, 20.0), ANCHOR_SIZE, 100.0, 160.0);
        assert_eq!((below.flipped, below.height), (false, 41.0));
        let above = place_panel(anchor_at(10.0, 60.0), ANCHOR_SIZE, 100.0, 160.0);
        assert_eq!(
            (above.flipped, above.top, above.height),
            (true, -60.0, 55.0)
        );
    }

    #[test]
    fn the_trailing_lane_runs_from_the_window_edge_to_the_anchors_right_edge() {
        let placement = place_panel(anchor_at(30.0, 20.0), ANCHOR_SIZE, 400.0, 160.0);
        assert_eq!((placement.lane_left, placement.lane_width), (-30.0, 130.0));
    }

    #[test]
    fn an_anchor_that_has_not_been_laid_out_gets_a_lane_as_wide_as_itself() {
        let placement = place_panel(Rect::default(), ANCHOR_SIZE, 400.0, 160.0);
        assert_eq!((placement.lane_left, placement.lane_width), (0.0, 100.0));
        assert!(!placement.flipped);
    }
}
