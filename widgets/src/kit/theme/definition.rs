use crownconfig::AccentColor;
use geometry::{Color, rgb};

use super::{
    accent::{DEFAULT_ACCENT, GradientStops, accent_stops},
    dark,
    mode::ThemeMode,
    palette::{
        ControlColors, MenuColors, PopoverColors, RadioColors, SidebarColors, StatusColors,
        SurfaceColors, TextColors, TitleBarColors,
    },
};

/// The compositor's light title bar, so the sidebar layout reads as one with other windows.
const LIGHT_TITLE_BAR: Color = rgb(0xebebed);
/// The tint of the compositor's light title bar glass, for the sidebar on the frame glass.
const LIGHT_FRAME_GLASS: Color = tint(0xebebed, 0xba);

/// A color from `0xRRGGBB` and an explicit 8-bit alpha.
const fn tint(hex: u32, alpha: u8) -> Color {
    Color::from_rgba8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8, alpha)
}

/// The kit's complete palette: every color any widget paints, in one value.
///
/// Spread over a base to override slots:
/// `Theme { sidebar: SidebarColors { bg, ..base.sidebar }, ..base }`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Which palette this is; read only for the direction of a shadow or tint.
    pub mode: ThemeMode,
    /// The accent gradient: toggle on state, slider fill, selected radio, focus rings, menu bar.
    pub accent: GradientStops,
    /// Backgrounds and the lines between them.
    pub surface: SurfaceColors,
    /// Foregrounds.
    pub text: TextColors,
    /// Toggle knob, slider track and thumb.
    pub control: ControlColors,
    /// Off-state background of pill toggles, top to bottom; travels to `accent` as the toggle
    /// turns on.
    pub toggle_off: GradientStops,
    /// Semantic state colors; the one group that does not follow the accent.
    pub status: StatusColors,
    /// Field-like triggers and the surfaces that are not glass.
    pub popover: PopoverColors,
    /// Radio groups.
    pub radio: RadioColors,
    /// Menus and every frosted-glass surface: context and popup menus, select and search
    /// panels, tooltips, toasts and dialogs.
    pub menu: MenuColors,
    /// The sidebar layout.
    pub sidebar: SidebarColors,
    /// Client-drawn title bars and their window controls.
    pub title_bar: TitleBarColors,
}

impl Theme {
    pub(crate) const fn knob_rim(&self) -> Color {
        rgb(0xf5deb3)
    }

    /// The palette in force before anything is loaded: dark, purple, what `Appearance::default`
    /// describes.
    pub const DEFAULT: Self = Self::dark();

    /// The palette for `mode` with a named `accent`.
    pub const fn for_mode(mode: ThemeMode, accent: AccentColor) -> Self {
        match (mode, accent) {
            (ThemeMode::Dark, AccentColor::Purple) => Self::dark(),
            _ => Self::with_stops(mode, accent_stops(accent)),
        }
    }

    /// The palette for `mode` with the accent given directly as gradient stops.
    pub const fn with_stops(mode: ThemeMode, accent: GradientStops) -> Self {
        match mode {
            ThemeMode::Light => Self::light_with(accent),
            ThemeMode::Dark => Self::dark_with(accent),
        }
    }

    /// The light palette with the default accent.
    pub const fn light() -> Self {
        Self::light_with(accent_stops(AccentColor::Purple))
    }

    /// The dark palette with the default accent.
    pub const fn dark() -> Self {
        Self::dark_with(DEFAULT_ACCENT)
    }

    const fn light_with(accent: GradientStops) -> Self {
        Self {
            mode: ThemeMode::Light,
            accent,
            surface: SurfaceColors {
                bg: tint(0xf3f3f3, 0xee),
                raised: rgb(0xffffff),
                sunken: rgb(0xf2f2f6),
                border: tint(0x1b1b2a, 18),
                hairline: tint(0x1b1b2a, 12),
                hover: tint(0x2a1f45, 12),
                shadow: tint(0x14141f, 13),
            },
            text: TextColors {
                primary: rgb(0x17151f),
                body: rgb(0x403e4a),
                muted: rgb(0x696774),
                disabled: rgb(0xc2c0cb),
                on_accent: rgb(0xffffff),
                icon: rgb(0x3d3b47),
                icon_muted: rgb(0x78768a),
            },
            control: ControlColors {
                track: rgb(0xe7e5f1),
                knob: rgb(0xffffff),
                knob_shadow: tint(0x000000, 13),
            },
            toggle_off: GradientStops::new(rgb(0xedebf6), rgb(0xd9d6e8)),
            status: StatusColors {
                success: rgb(0x10793d),
                warning: rgb(0xaa4f09),
                danger: rgb(0xc22727),
                neutral: rgb(0x84848a),
                danger_bg: rgb(0xdc2a2a),
                on_danger: rgb(0xffffff),
            },
            popover: PopoverColors {
                bg: rgb(0xffffff),
                border: rgb(0xe7e5f1),
                text: rgb(0x1b1926),
                muted_text: rgb(0x6c6a7d),
                hover_bg: rgb(0xf1f0f7),
                trigger_bg: rgb(0xffffff),
                ring: accent,
            },
            radio: RadioColors {
                accent,
                unselected_bg: rgb(0xffffff),
                unselected_border: rgb(0xd9d6e8),
                hole: rgb(0xffffff),
                text: rgb(0x1b1926),
            },
            menu: MenuColors {
                bg: tint(0xffffff, 0x99),
                border: tint(0x000000, 0x1a),
                text: tint(0x000000, 0xd9),
                shortcut_text: tint(0x000000, 0x80),
                disabled_text: tint(0x000000, 0x40),
                header_text: tint(0x000000, 0x80),
                separator: tint(0x000000, 0x1f),
                selected_bg: accent.end,
                selected_border: accent.start,
                selected_text: rgb(0xffffff),
            },
            sidebar: SidebarColors {
                bg: LIGHT_FRAME_GLASS,
                separator: rgb(0xeae8f2),
                text: rgb(0x646464),
                selected_text: rgb(0x545454),
                subitem_text: rgb(0x676473),
                brand_text: rgb(0x17151f),
                icon: rgb(0x646464),
                selected_icon: rgb(0x545454),
                hover_bg: tint(0x2a1f45, 8),
                selected_bg: tint(0xb0b0b0, 0x80),
                selected_border: tint(0x2a1f45, 0),
            },
            title_bar: TitleBarColors {
                bg: LIGHT_TITLE_BAR,
                control: tint(0xc9c9cf, 235),
                control_hover: rgb(0xc9c9cf),
                control_glyph: rgb(0x38383d),
            },
        }
    }

    const fn dark_with(accent: GradientStops) -> Self {
        Self {
            mode: ThemeMode::Dark,
            accent,
            surface: SurfaceColors {
                bg: dark::BG_PRIMARY,
                raised: dark::BG_PANEL,
                sunken: dark::BG_PRIMARY,
                border: dark::BORDER_PRIMARY,
                hairline: dark::LINE_SECONDARY,
                hover: dark::BORDER_TRANSLUCENT_STRONG,
                shadow: tint(0x000000, 89),
            },
            text: TextColors {
                primary: dark::TEXT_PRIMARY,
                body: dark::TEXT_SECONDARY,
                muted: dark::TEXT_TERTIARY,
                disabled: dark::TEXT_QUATERNARY,
                on_accent: dark::WHITE,
                icon: dark::TEXT_SECONDARY,
                icon_muted: dark::TEXT_TERTIARY,
            },
            control: ControlColors {
                track: dark::BORDER_SECONDARY,
                knob: dark::TEXT_PRIMARY,
                knob_shadow: tint(0x000000, 89),
            },
            toggle_off: GradientStops::new(dark::BORDER_TERTIARY, dark::BG_QUATERNARY),
            status: StatusColors {
                success: dark::GREEN,
                warning: dark::YELLOW,
                danger: dark::RED,
                neutral: dark::TEXT_TERTIARY,
                danger_bg: dark::RED,
                on_danger: dark::BG_PRIMARY,
            },
            popover: PopoverColors {
                bg: dark::BG_TINT,
                border: dark::BORDER_PRIMARY,
                text: dark::TEXT_PRIMARY,
                muted_text: dark::TEXT_TERTIARY,
                hover_bg: dark::BG_QUATERNARY,
                trigger_bg: dark::BG_SECONDARY,
                ring: accent,
            },
            radio: RadioColors {
                accent,
                unselected_bg: dark::BG_SECONDARY,
                unselected_border: dark::BORDER_TERTIARY,
                hole: dark::BG_TINT,
                text: dark::TEXT_PRIMARY,
            },
            menu: MenuColors {
                bg: Color {
                    a: 0.65,
                    ..dark::BG_SECONDARY
                },
                border: dark::BORDER_TRANSLUCENT_STRONG,
                text: dark::TEXT_PRIMARY,
                shortcut_text: dark::TEXT_TERTIARY,
                disabled_text: dark::TEXT_QUATERNARY,
                header_text: dark::TEXT_TERTIARY,
                separator: dark::LINE_PRIMARY,
                selected_bg: accent.end,
                selected_border: accent.start,
                selected_text: dark::WHITE,
            },
            sidebar: SidebarColors {
                bg: Color {
                    a: 0.8,
                    ..dark::BG_PANEL
                },
                separator: dark::LINE_SECONDARY,
                text: dark::TEXT_SECONDARY,
                selected_text: dark::TEXT_PRIMARY,
                subitem_text: dark::TEXT_TERTIARY,
                brand_text: dark::TEXT_PRIMARY,
                icon: dark::TEXT_TERTIARY,
                selected_icon: dark::TEXT_PRIMARY,
                hover_bg: dark::BORDER_TRANSLUCENT,
                selected_bg: dark::BG_TERTIARY,
                selected_border: dark::BORDER_TRANSLUCENT_STRONG,
            },
            title_bar: TitleBarColors {
                bg: dark::BG_PANEL,
                control: dark::BORDER_SECONDARY,
                control_hover: dark::BORDER_TERTIARY,
                control_glyph: dark::TEXT_SECONDARY,
            },
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luma(color: Color) -> f32 {
        color.r + color.g + color.b
    }

    #[test]
    fn palettes_are_opposites() {
        let (light, dark) = (Theme::light(), Theme::dark());
        assert!(!light.mode.is_dark() && dark.mode.is_dark());
        assert!(luma(light.surface.raised) > luma(light.text.body));
        assert!(luma(dark.surface.raised) < luma(dark.text.body));
        assert!(luma(light.surface.bg) > luma(dark.surface.bg));
        assert!(luma(dark.status.success) > luma(light.status.success));
        assert!(luma(dark.status.danger) > luma(light.status.danger));
    }

    #[test]
    fn one_accent_reaches_every_slot_that_carries_it() {
        for theme in [Theme::light(), Theme::dark()] {
            assert_eq!(theme.popover.ring, theme.accent);
            assert_eq!(theme.radio.accent, theme.accent);
            assert_eq!(theme.menu.selected_bg, theme.accent.end);
            assert_eq!(theme.menu.selected_border, theme.accent.start);
        }
    }

    #[test]
    fn status_tones_stay_distinguishable() {
        for theme in [Theme::light(), Theme::dark()] {
            let status = theme.status;
            let tones = [
                status.success,
                status.warning,
                status.danger,
                status.neutral,
            ];
            for (index, tone) in tones.iter().enumerate() {
                assert!(tones[index + 1..].iter().all(|other| other != tone));
            }
        }
    }

    #[test]
    fn the_default_is_dark_purple() {
        assert_eq!(
            Theme::default(),
            Theme::for_mode(ThemeMode::Dark, AccentColor::Purple)
        );
    }
}
