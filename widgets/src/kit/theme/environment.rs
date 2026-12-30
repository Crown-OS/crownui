use reactive::Signal;
use view::{ColorScheme, Cx};
use windowing::HostPlatform;

use super::{GradientStops, Theme, ThemeMode};
use crate::kit::{ControlContext, ControlStyle, use_control_style};

struct ImplicitTheme {
    context: ControlContext,
    palette: Signal<Theme>,
}

/// Provides a palette override for this scope and all its descendants.
pub fn provide_theme(cx: &mut Cx, theme: Theme) -> Signal<Theme> {
    cx.provide(theme)
}

fn host_theme(style: ControlStyle, scheme: ColorScheme, host: HostPlatform) -> Theme {
    if style == ControlStyle::Crown && matches!(host, HostPlatform::Headless | HostPlatform::Crown)
    {
        return Theme::DEFAULT;
    }
    let mode = ThemeMode::from_dark_mode(scheme == ColorScheme::Dark);
    let accent = match style {
        ControlStyle::Windows => 0x0067c0,
        ControlStyle::Mac => 0x007aff,
        ControlStyle::Material => 0x6750a4,
        ControlStyle::Linux => 0x1c71d8,
        _ => return Theme::for_mode(mode, crownconfig::AccentColor::Purple),
    };
    Theme::with_stops(mode, GradientStops::flat(geometry::rgb(accent)))
}

/// Uses the nearest provided palette. The implicit palette tracks host appearance.
pub fn use_theme(cx: &mut Cx) -> Signal<Theme> {
    if let Some(theme) = cx.environment::<Theme>() {
        return theme;
    }
    let style = use_control_style(cx);
    if let Some(defaults) = cx.environment::<ImplicitTheme>()
        && let Some(theme) = defaults.with_untracked(cx, |defaults| {
            (defaults.context == style).then_some(defaults.palette)
        })
    {
        return theme;
    }
    let scheme = cx.color_scheme();
    let resolve = move |runtime: &mut reactive::Runtime| {
        host_theme(style.get(runtime), scheme.get(runtime), style.host)
    };
    let initial = resolve(cx);
    let theme = cx.signal(initial);
    cx.provide(ImplicitTheme {
        context: style,
        palette: theme,
    });
    cx.effect(move |runtime| {
        let next = resolve(runtime);
        if theme.with_untracked(runtime, |current| *current != next) {
            theme.set(runtime, next);
        }
    });
    theme
}
