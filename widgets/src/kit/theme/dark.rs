//! Dark color tokens from https://linear.app/. Selection colors use 8-bit sRGB.

use geometry::{Color, rgb, rgba};

pub(super) const ACCENT: Color = rgb(0x7170ff);
pub(super) const ACCENT_HOVER: Color = rgb(0x828fff);
pub(super) const ACCENT_TINT: Color = rgb(0x18182f);
pub(in crate::kit) const BG_LEVEL_3: Color = rgb(0x191a1b);
pub(super) const BG_MARKETING: Color = rgb(0x010102);
pub(super) const BG_PANEL: Color = rgb(0x0f1011);
pub(super) const BG_PRIMARY: Color = rgb(0x08090a);
pub(super) const BG_QUATERNARY: Color = rgb(0x28282c);
pub(super) const BG_QUINARY: Color = rgb(0x282828);
pub(super) const BG_SECONDARY: Color = rgb(0x1c1c1f);
pub(super) const BG_TERTIARY: Color = rgb(0x232326);
pub(super) const BG_TINT: Color = rgb(0x141516);
pub(super) const BLACK: Color = rgb(0x000000);
pub(super) const BLUE: Color = rgb(0x4ea7fc);
pub(super) const BORDER_PRIMARY: Color = rgb(0x23252a);
pub(super) const BORDER_SECONDARY: Color = rgb(0x34343a);
pub(super) const BORDER_TERTIARY: Color = rgb(0x3e3e44);
pub(in crate::kit) const BORDER_TRANSLUCENT: Color = rgba(0xffffff0d);
pub(super) const BORDER_TRANSLUCENT_STRONG: Color = rgba(0xffffff14);
pub(super) const BRAND_BG: Color = rgb(0x5e6ad2);
pub(in crate::kit) const BUTTON_INVERT_BG: Color = rgb(0xe5e5e6);
pub(super) const GREEN: Color = rgb(0x27a644);
pub(super) const LINEAR_BUILD: Color = rgb(0xd4b144);
pub(super) const LINEAR_PLAN: Color = rgb(0x68cc58);
pub(super) const LINEAR_SECURITY: Color = rgb(0x7a7fad);
pub(super) const LINE_PRIMARY: Color = rgb(0x37393a);
pub(super) const LINE_QUATERNARY: Color = rgb(0x141515);
pub(super) const LINE_SECONDARY: Color = rgb(0x202122);
pub(super) const LINE_TERTIARY: Color = rgb(0x18191a);
pub(super) const ORANGE: Color = rgb(0xfc7840);
pub(super) const OVERLAY_PRIMARY: Color = rgba(0x000000d9);
pub(super) const RED: Color = rgb(0xeb5757);
pub(super) const SELECTION_BG: Color = rgb(0x555fbb);
pub(super) const SELECTION_DIM: Color = rgba(0x5e6ad233);
pub(super) const TEAL: Color = rgb(0x00b8cc);
pub(super) const TEXT_PRIMARY: Color = rgb(0xf7f8f8);
pub(super) const TEXT_QUATERNARY: Color = rgb(0x62666d);
pub(super) const TEXT_SECONDARY: Color = rgb(0xd0d6e0);
pub(super) const TEXT_TERTIARY: Color = rgb(0x8a8f98);
pub(super) const WHITE: Color = rgb(0xffffff);
pub(super) const YELLOW: Color = rgb(0xf0bf00);

pub(super) fn token(name: &str) -> Option<Color> {
    Some(match name {
        "--color-accent" => ACCENT,
        "--color-accent-hover" | "--color-link-primary" => ACCENT_HOVER,
        "--color-accent-tint" => ACCENT_TINT,
        "--color-bg-level-0" | "--color-bg-primary" => BG_PRIMARY,
        "--color-bg-level-1" | "--color-bg-panel" => BG_PANEL,
        "--color-bg-level-2" | "--color-bg-tint" | "--color-line-tint" => BG_TINT,
        "--color-bg-level-3" => BG_LEVEL_3,
        "--color-bg-marketing" => BG_MARKETING,
        "--color-bg-quaternary" => BG_QUATERNARY,
        "--color-bg-quinary" => BG_QUINARY,
        "--color-bg-secondary" => BG_SECONDARY,
        "--color-bg-tertiary" => BG_TERTIARY,
        "--color-bg-translucent" | "--color-border-translucent" => BORDER_TRANSLUCENT,
        "--color-black" => BLACK,
        "--color-blue" => BLUE,
        "--color-border-primary" => BORDER_PRIMARY,
        "--color-border-secondary" => BORDER_SECONDARY,
        "--color-border-tertiary" => BORDER_TERTIARY,
        "--color-border-translucent-strong" => BORDER_TRANSLUCENT_STRONG,
        "--color-brand-bg" | "--color-indigo" => BRAND_BG,
        "--color-brand-text"
        | "--color-button-invert-bg-hover"
        | "--color-link-hover"
        | "--color-selection-text"
        | "--color-white" => WHITE,
        "--color-button-invert-bg" => BUTTON_INVERT_BG,
        "--color-fg-primary" | "--color-text-primary" => TEXT_PRIMARY,
        "--color-fg-quaternary" | "--color-text-quaternary" => TEXT_QUATERNARY,
        "--color-fg-secondary" | "--color-text-secondary" => TEXT_SECONDARY,
        "--color-fg-tertiary" | "--color-text-tertiary" => TEXT_TERTIARY,
        "--color-green" => GREEN,
        "--color-line-primary" => LINE_PRIMARY,
        "--color-line-quaternary" => LINE_QUATERNARY,
        "--color-line-secondary" => LINE_SECONDARY,
        "--color-line-tertiary" => LINE_TERTIARY,
        "--color-linear-build" => LINEAR_BUILD,
        "--color-linear-plan" => LINEAR_PLAN,
        "--color-linear-security" => LINEAR_SECURITY,
        "--color-orange" => ORANGE,
        "--color-overlay-primary" => OVERLAY_PRIMARY,
        "--color-red" => RED,
        "--color-selection-bg" => SELECTION_BG,
        "--color-selection-dim" => SELECTION_DIM,
        "--color-teal" => TEAL,
        "--color-yellow" => YELLOW,
        _ => return None,
    })
}
