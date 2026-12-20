use geometry::{CornerRadii, Insets, Point, Rect, Size, Vector};
use graphics::DrawList;

use super::skin::{ButtonVariant, Skin};
use crate::kit::{GradientStops, Theme};

pub(super) fn background(
    list: &mut DrawList,
    bounds: Size,
    radius: f32,
    variant: ButtonVariant,
    theme: &Theme,
    disabled: bool,
) {
    let skin = Skin::resolve(variant, theme, disabled);
    let rect = Rect::new(Point::ZERO, bounds);
    let radii = CornerRadii::uniform(radius);
    if !disabled {
        let shadow = theme.surface.shadow;
        let shadow_at =
            |alpha: f32| shadow.with_alpha_factor(alpha / Theme::DEFAULT.surface.shadow.a);
        match variant {
            ButtonVariant::Primary | ButtonVariant::Destructive => {
                for (offset, blur, opacity) in [
                    (5.0, 2.0, 0.01),
                    (3.0, 2.0, 0.04),
                    (1.0, 1.0, 0.07),
                    (0.0, 1.0, 0.08),
                ] {
                    list.shadow(
                        rect,
                        radii,
                        shadow_at(opacity),
                        blur,
                        Vector::new(0.0, offset),
                    );
                }
            }
            ButtonVariant::Secondary => {
                let color = if theme.mode.is_dark() {
                    shadow_at(0.1)
                } else {
                    shadow
                };
                list.shadow(rect, radii, color, 4.0, Vector::new(0.0, 4.0));
            }
            ButtonVariant::Ghost | ButtonVariant::Tinted => {}
        }
    }

    list.fill(rect, radii, skin.fill.vertical(0.0, bounds.height));
    if let Some(border) = skin.border {
        list.stroke(
            rect.inset(Insets::uniform(-0.5)),
            CornerRadii::uniform(radius + 0.5),
            1.0,
            border,
        );
        if theme.mode.is_dark() && !disabled {
            let highlight = GradientStops::new(
                theme.text.on_accent.with_alpha_factor(0.07),
                theme.text.on_accent.with_alpha_factor(0.03),
            );
            list.stroke(
                rect.inset(Insets::uniform(0.5)),
                CornerRadii::uniform((radius - 0.5).max(0.0)),
                1.0,
                highlight.vertical(0.0, bounds.height),
            );
        }
    }
}
