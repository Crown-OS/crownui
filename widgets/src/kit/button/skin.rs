use geometry::{Color, TRANSPARENT};

use crate::{
    kit::{GradientStops, TEXT_SIZE, Theme, theme::dark},
    util::color::{mix, scale_alpha},
};

pub(super) const ICON_STROKE: f32 = 1.8;
const ICON_RADIUS: f32 = 10.0;
const TINT_LIGHT: f32 = 0.18;
const TINT_DARK: f32 = 0.26;
const DISABLED_FILL: f32 = 0.4;
const DISABLED_BORDER: f32 = 0.6;

/// Which slot of the palette fills a button; geometry is [`ButtonSize`]'s business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// A high-contrast pill with the surface and text colors reversed.
    Primary,
    /// A raised pill with a fine border for everyday actions.
    #[default]
    Secondary,
    /// No fill until hovered, for toolbars and tertiary actions.
    Ghost,
    /// A red fill for actions that destroy something.
    Destructive,
    /// A wash of the accent lettered in the accent itself.
    Tinted,
}

/// A button's geometry: height, padding, corner and text size, as one choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    /// 32px tall.
    Small,
    /// 40px tall.
    #[default]
    Medium,
    /// A 32px rounded square showing only its icon.
    Icon,
}

impl ButtonSize {
    /// The button's height in logical pixels.
    pub const fn height(self) -> f32 {
        match self {
            Self::Small | Self::Icon => 32.0,
            Self::Medium => 40.0,
        }
    }

    pub(super) const fn horizontal_padding(self, variant: ButtonVariant) -> f32 {
        let border = match variant {
            ButtonVariant::Primary => 1.0,
            _ => 0.0,
        };
        match self {
            Self::Small => 12.0 + border,
            Self::Medium => 16.0 + border,
            Self::Icon => (Self::Icon.height() - Self::Icon.icon_size()) / 2.0,
        }
    }

    pub(super) const fn radius(self, height: f32) -> f32 {
        match self {
            Self::Icon => ICON_RADIUS,
            Self::Small | Self::Medium => height / 2.0,
        }
    }

    pub(super) const fn text_size(self) -> f32 {
        match self {
            Self::Small | Self::Icon => TEXT_SIZE - 1.0,
            Self::Medium => TEXT_SIZE + 1.0,
        }
    }

    pub(super) const fn icon_size(self) -> f32 {
        match self {
            Self::Small | Self::Icon => 16.0,
            Self::Medium => 18.0,
        }
    }

    pub(super) const fn icon_gap(self) -> f32 {
        match self {
            Self::Small => 8.0,
            Self::Medium | Self::Icon => 6.0,
        }
    }
}

/// The colors one variant resolves to.
pub(super) struct Skin {
    pub(super) fill: GradientStops,
    pub(super) border: Option<Color>,
    pub(super) content: Color,
}

impl ButtonVariant {
    pub(super) fn wash(self, theme: &Theme) -> Color {
        match self {
            Self::Primary if theme.mode.is_dark() => theme.text.on_accent,
            Self::Primary => theme.text.body,
            Self::Secondary if theme.mode.is_dark() => dark::BG_LEVEL_3,
            _ => theme.surface.hover,
        }
    }
}

impl Skin {
    pub(super) fn resolve(variant: ButtonVariant, theme: &Theme, disabled: bool) -> Self {
        let skin = match variant {
            ButtonVariant::Primary => Self {
                fill: GradientStops::flat(if theme.mode.is_dark() {
                    dark::BUTTON_INVERT_BG
                } else {
                    theme.text.primary
                }),
                border: None,
                content: if theme.mode.is_dark() {
                    theme.surface.bg
                } else {
                    theme.surface.raised
                },
            },
            ButtonVariant::Secondary => Self {
                fill: if theme.mode.is_dark() {
                    GradientStops::flat(dark::BORDER_TRANSLUCENT)
                } else {
                    GradientStops::new(
                        theme.surface.raised,
                        mix(theme.surface.raised, theme.surface.sunken, 0.35),
                    )
                },
                border: Some(if theme.mode.is_dark() {
                    Color {
                        a: 0.6,
                        ..theme.surface.shadow
                    }
                } else {
                    theme.surface.border
                }),
                content: theme.text.primary,
            },
            ButtonVariant::Ghost => Self {
                fill: GradientStops::flat(TRANSPARENT),
                border: None,
                content: theme.text.body,
            },
            ButtonVariant::Tinted => {
                let (strength, content) = if theme.mode.is_dark() {
                    (TINT_DARK, theme.accent.start)
                } else {
                    (TINT_LIGHT, theme.accent.end)
                };
                Self {
                    fill: theme.accent.fade(strength),
                    border: None,
                    content,
                }
            }
            ButtonVariant::Destructive => Self {
                fill: GradientStops::new(
                    mix(theme.status.danger_bg, theme.text.on_accent, 0.08),
                    theme.status.danger_bg,
                ),
                border: None,
                content: theme.status.on_danger,
            },
        };
        if !disabled {
            return skin;
        }
        Self {
            fill: skin.fill.fade(DISABLED_FILL),
            border: skin.border.map(|color| scale_alpha(color, DISABLED_BORDER)),
            content: if variant == ButtonVariant::Primary {
                skin.content
            } else {
                theme.text.disabled
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_primary_buttons_keep_their_contrasting_label() {
        let theme = Theme::dark();
        let enabled = Skin::resolve(ButtonVariant::Primary, &theme, false);
        let disabled = Skin::resolve(ButtonVariant::Primary, &theme, true);
        assert!(disabled.fill.start.a < enabled.fill.start.a);
        assert_eq!(disabled.content, enabled.content);
    }

    #[test]
    fn only_the_secondary_variant_has_a_border() {
        let theme = Theme::light();
        for variant in [
            ButtonVariant::Primary,
            ButtonVariant::Ghost,
            ButtonVariant::Destructive,
            ButtonVariant::Tinted,
        ] {
            assert!(Skin::resolve(variant, &theme, false).border.is_none());
        }
        assert!(
            Skin::resolve(ButtonVariant::Secondary, &theme, false)
                .border
                .is_some()
        );
    }

    #[test]
    fn tint_strength_follows_the_mode() {
        let light = Skin::resolve(ButtonVariant::Tinted, &Theme::light(), false);
        let dark = Skin::resolve(ButtonVariant::Tinted, &Theme::dark(), false);
        assert!(dark.fill.end.a > light.fill.end.a);
    }
}
