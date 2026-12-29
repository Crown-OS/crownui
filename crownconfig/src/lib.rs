#![doc = include_str!("../README.md")]
#![deny(missing_docs)]

#[cfg(target_os = "linux")]
mod appearance;
#[cfg(target_os = "linux")]
mod error;
#[cfg(target_os = "linux")]
mod files;
#[cfg(target_os = "linux")]
mod keybind;
#[cfg(target_os = "linux")]
mod section;
#[cfg(target_os = "linux")]
mod theme_overrides;
#[cfg(target_os = "linux")]
mod theme_settings;
#[cfg(target_os = "linux")]
mod watch;

#[cfg(target_os = "linux")]
pub use appearance::{AccentColor, AnimationProfile, Appearance, load_appearance, save_appearance};
#[cfg(target_os = "linux")]
pub use error::ConfigError;
#[cfg(target_os = "linux")]
pub use files::{
    Files, FilesKey, SortKey, TagColor, ViewMode, load_files, save_files, watch_files,
};
#[cfg(target_os = "linux")]
pub use keybind::{KeyCode, Keybind, Mods};
#[cfg(target_os = "linux")]
pub use section::{load_section, save_section, watch_section};
#[cfg(target_os = "linux")]
pub use theme_overrides::{
    AccentOverride, COLOR_TOKENS, Font, Radii, ThemeOverrides, is_color_token, load_theme_overrides,
};
#[cfg(target_os = "linux")]
pub use theme_settings::{ThemeSettings, watch_theme_settings};
#[cfg(target_os = "linux")]
pub use watch::SectionWatch;

#[cfg(not(target_os = "linux"))]
mod portable;
#[cfg(not(target_os = "linux"))]
pub use portable::AccentColor;
