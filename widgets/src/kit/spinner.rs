use std::f32::consts::FRAC_PI_2;

use geometry::{CornerRadii, Point, Rect, Size};
use graphics::{DrawCommand, Paint, Stroke};
use motion::Curve;
use semantics::Role;
use view::{Cx, Element, Kind, NodeId, Styled};

use super::theme::use_theme;
use crate::{
    canvas::canvas,
    util::{arc::arc_path, color::scale_alpha, spring},
};

const DEFAULT_DIAMETER: f32 = 15.0;
const STROKE_RATIO: f32 = 0.14;
const TURNS_PER_SECOND: f32 = 0.85;
const ARC_SWEEP: f32 = FRAC_PI_2;
const TRACK_ALPHA: f32 = 0.55;
const FULL_TURN_DEGREES: f32 = 360.0;
const TURN_MILLIS: u64 = (1000.0 / TURNS_PER_SECOND) as u64;

#[derive(Debug, Clone, Copy, PartialEq)]
struct RingGeometry {
    center: Point,
    diameter: f32,
    stroke_width: f32,
    bounds: Size,
}

impl RingGeometry {
    fn new(bounds: Size) -> Self {
        let span = bounds.width.min(bounds.height).max(0.0);
        let stroke_width = (span * STROKE_RATIO).max(1.0);
        Self {
            center: Point::new(bounds.width / 2.0, bounds.height / 2.0),
            diameter: (span - stroke_width).max(0.0),
            stroke_width,
            bounds,
        }
    }

    fn radius(self) -> f32 {
        self.diameter / 2.0
    }

    fn track_rect(self) -> Rect {
        Rect::from_xywh(
            (self.bounds.width - self.diameter) / 2.0,
            (self.bounds.height - self.diameter) / 2.0,
            self.diameter,
            self.diameter,
        )
    }
}

/// The kind behind [`spinner`].
pub struct SpinnerKind;

impl Kind for SpinnerKind {
    const NAME: &'static str = "kit_spinner";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        cx.set_role(node, Role::ProgressBar);

        let track = canvas(move |runtime, bounds, list| {
            let ring = RingGeometry::new(bounds);
            let rect = ring.track_rect();
            let color = theme.with(runtime, |theme| theme.control.track);
            list.stroke(
                rect,
                CornerRadii::uniform(ring.radius()),
                ring.stroke_width,
                scale_alpha(color, TRACK_ALPHA),
            );
        })
        .absolute()
        .inset(0.0);

        let head = canvas(move |runtime, bounds, list| {
            let ring = RingGeometry::new(bounds);
            let color = theme.with(runtime, |theme| theme.accent.end);
            list.push(DrawCommand::StrokePath(
                arc_path(ring.center, ring.radius(), 0.0, ARC_SWEEP),
                Stroke::rounded(ring.stroke_width),
                Paint::solid(color),
            ));
        })
        .absolute()
        .inset(0.0)
        .rotate(FULL_TURN_DEGREES)
        .enter(|style| style.rotate(0.0))
        .transition(Curve::linear(TURN_MILLIS).repeating());

        let layers = vec![cx.build(track), cx.build(head)];
        cx.adopt_children(node, layers);
    }
}

/// An indeterminate activity indicator: a ring with a rotating accent arc, 15px across; resize it
/// with `.size(..)` and the stroke scales with it. Mount it only while work is in flight.
pub fn spinner() -> Element<SpinnerKind> {
    Element::new(SpinnerKind)
        .size(DEFAULT_DIAMETER)
        .shrink(0.0)
        .transition(spring::snappy())
        .enter(|style| style.opacity(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_and_arc_share_center_and_radius_across_square_and_rectangular_bounds() {
        for (width, height) in [
            (15.0, 15.0),
            (30.0, 30.0),
            (32.0, 16.0),
            (16.0, 32.0),
            (100.0, 8.0),
            (8.0, 100.0),
            (0.5, 10.0),
        ] {
            let geometry = RingGeometry::new(Size::new(width, height));
            let rect = geometry.track_rect();
            let rect_center = rect.center();
            assert!((rect_center.x - geometry.center.x).abs() < 1e-5);
            assert!((rect_center.y - geometry.center.y).abs() < 1e-5);
            assert!((rect.size.width / 2.0 - geometry.radius()).abs() < 1e-5);
            assert_eq!(rect.size.width, rect.size.height);
            assert!(rect.size.width >= 0.0);
        }
    }
}
