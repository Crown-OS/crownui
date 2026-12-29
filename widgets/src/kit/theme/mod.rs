mod accent;
pub(super) mod dark;
mod definition;
mod environment;
#[cfg(target_os = "linux")]
mod follow;
mod mode;
mod overrides;
mod palette;
#[cfg(target_os = "linux")]
mod settings;

pub use accent::{DEFAULT_ACCENT, GradientStops, accent_stops};
pub use definition::Theme;
pub use environment::{provide_theme, use_theme};
#[cfg(target_os = "linux")]
pub use follow::provide_configured_theme;
pub use mode::ThemeMode;
pub use palette::{
    ControlColors, MenuColors, PopoverColors, RadioColors, SidebarColors, StatusColors,
    SurfaceColors, TextColors, TitleBarColors,
};
