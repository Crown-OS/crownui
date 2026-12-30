use crownconfig::{SectionWatch, ThemeSettings, watch_theme_settings};
use reactive::Signal;
use view::Cx;

use super::{definition::Theme, environment::provide_theme};
use crate::kit::apply_motion_profile;

/// Provides the theme `appearance.ron` and `theme.ron` describe to the current scope, and keeps it
/// following edits to either file while the calling component is mounted. The window's motion
/// follows the animation profile of `appearance.ron` the same way.
pub fn provide_configured_theme(cx: &mut Cx) -> Signal<Theme> {
    let settings = ThemeSettings::load();
    let theme = provide_theme(cx, Theme::from_settings(&settings));
    apply_motion_profile(cx, settings.appearance.animations);
    follow_config(cx, theme, watch_theme_settings(settings));
    theme
}

fn follow_config(cx: &mut Cx, theme: Signal<Theme>, mut watch: SectionWatch<ThemeSettings>) {
    let next_change = async move {
        let settings = watch.changed().await;
        (watch, settings)
    };
    cx.spawn(next_change, move |cx, (watch, settings)| {
        apply_motion_profile(cx, settings.appearance.animations);
        let next = Theme::from_settings(&settings);
        if theme.with_untracked(cx, |current| *current != next) {
            theme.set(cx, next);
        }
        follow_config(cx, theme, watch);
    });
}
