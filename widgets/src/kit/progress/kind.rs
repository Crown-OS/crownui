use geometry::{CornerRadii, Point, Rect, Size};
use graphics::DrawList;
use semantics::Role;
use view::{Cx, Kind, NodeId, Prop, StyleProp, Styled};

use crate::{
    canvas::canvas,
    kit::{GradientStops, use_theme},
    util::{shared_prop::shared_prop, themed::bind_themed_style},
};

pub(super) const HEIGHT: f32 = 8.0;
pub(super) const DEFAULT_WIDTH: f32 = 240.0;

fn clamp_fraction(fraction: f32) -> f32 {
    if fraction.is_nan() {
        0.0
    } else {
        fraction.clamp(0.0, 1.0)
    }
}

fn paint_fill(list: &mut DrawList, bounds: Size, filled_width: f32, accent: GradientStops) {
    if !filled_width.is_finite()
        || !bounds.width.is_finite()
        || !bounds.height.is_finite()
        || filled_width <= 0.0
        || bounds.width <= 0.0
        || bounds.height <= 0.0
    {
        return;
    }
    let filled_width = filled_width.min(bounds.width);
    let track_radius = (HEIGHT / 2.0)
        .min(bounds.width / 2.0)
        .min(bounds.height / 2.0);
    let fill_radius = track_radius.min(filled_width / 2.0);
    let fill_rect = Rect::new(Point::ZERO, Size::new(filled_width, bounds.height));
    let fill_radii = CornerRadii::uniform(fill_radius);
    let brush = accent.horizontal(0.0, bounds.width);
    // A fill narrower than the track's rounded leading corners would spill past them unless
    // clipped to the track capsule.
    if fill_radius < track_radius {
        list.save();
        list.clip(
            Rect::new(Point::ZERO, bounds),
            CornerRadii::uniform(track_radius),
        );
        list.fill(fill_rect, fill_radii, brush);
        list.restore();
    } else {
        list.fill(fill_rect, fill_radii, brush);
    }
}

/// The kind behind [`progress`](super::progress).
pub struct ProgressKind {
    pub(super) fraction: Prop<f32>,
}

impl Kind for ProgressKind {
    const NAME: &'static str = "kit_progress";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let fraction = shared_prop(cx, self.fraction.map(clamp_fraction));
        cx.set_role(node, Role::ProgressBar);
        cx.bind_value(node, move |runtime| {
            format!("{}%", (fraction.get(runtime) * 100.0).round())
        });
        bind_themed_style(cx, node, theme, |theme| {
            StyleProp::Background(Some(theme.control.track))
        });

        let fill = canvas(move |runtime, bounds, list| {
            let filled_width = fraction.get(runtime) * bounds.width;
            let accent = theme.with(runtime, |theme| theme.accent);
            paint_fill(list, bounds, filled_width, accent);
        })
        .absolute()
        .inset(0.0);
        cx.set_children(node, fill);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::Theme;
    use graphics::DrawCommand;

    #[test]
    fn small_positive_widths_draw_clipped_with_clamped_corner_radius() {
        let accent = Theme::dark().accent;
        let bounds = Size::new(240.0, 8.0);
        for fraction in [0.01, 0.02, 0.03] {
            let mut list = DrawList::new();
            let filled = clamp_fraction(fraction) * bounds.width;
            paint_fill(&mut list, bounds, filled, accent);
            assert_eq!(list.commands().len(), 4);
            assert!(matches!(
                list.commands()[1],
                DrawCommand::ClipRoundedRect(rect, radii)
                    if rect == Rect::new(Point::ZERO, bounds) && radii == CornerRadii::uniform(4.0)
            ));
            assert!(matches!(
                list.commands()[2],
                DrawCommand::FillRoundedRect(rect, radii, _)
                    if (rect.size.width - filled).abs() < 1e-4
                        && rect.size.height == 8.0
                        && (radii.top_left - filled / 2.0).abs() < 1e-4
            ));
        }
    }

    #[test]
    fn zero_nonpositive_and_empty_bounds_skip_drawing() {
        let accent = Theme::dark().accent;
        for (bounds, filled) in [
            (Size::new(240.0, 8.0), 0.0),
            (Size::new(240.0, 8.0), -1.0),
            (Size::new(240.0, 8.0), f32::NAN),
            (Size::new(0.0, 8.0), 1.0),
            (Size::new(240.0, 0.0), 1.0),
        ] {
            let mut list = DrawList::new();
            paint_fill(&mut list, bounds, filled, accent);
            assert!(list.commands().is_empty(), "{bounds:?} {filled}");
        }
    }

    #[test]
    fn narrow_full_bars_match_track_pill_without_extra_clip() {
        let accent = Theme::dark().accent;
        let bounds = Size::new(4.0, 8.0);
        let mut list = DrawList::new();
        paint_fill(&mut list, bounds, 4.0, accent);
        assert_eq!(list.commands().len(), 1);
        assert!(matches!(
            list.commands()[0],
            DrawCommand::FillRoundedRect(rect, radii, _)
                if rect == Rect::new(Point::ZERO, bounds) && radii == CornerRadii::uniform(2.0)
        ));
    }

    #[test]
    fn taller_bars_keep_track_corner_radius_consistent() {
        let accent = Theme::dark().accent;
        let bounds = Size::new(240.0, 32.0);
        let mut list = DrawList::new();
        paint_fill(&mut list, bounds, bounds.width, accent);
        assert_eq!(list.commands().len(), 1);
        assert!(matches!(
            list.commands()[0],
            DrawCommand::FillRoundedRect(rect, radii, _)
                if rect == Rect::new(Point::ZERO, bounds) && radii == CornerRadii::uniform(4.0)
        ));
    }
}
