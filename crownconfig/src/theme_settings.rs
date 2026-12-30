use tokio::sync::watch;

use crate::{
    Appearance, ThemeOverrides, load_appearance, load_theme_overrides, watch::SectionWatch,
};

/// Everything the theme is derived from: `appearance.ron` and `theme.ron`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ThemeSettings {
    /// Mode, accent and animation profile.
    pub appearance: Appearance,
    /// Sparse palette edits.
    pub overrides: ThemeOverrides,
}

impl ThemeSettings {
    /// Reads both sections, writing the defaults of whichever is missing.
    pub fn load() -> Self {
        Self {
            appearance: load_appearance(),
            overrides: load_theme_overrides(),
        }
    }

    /// Subscribes to both files before reading their initial values.
    pub fn watch() -> SectionWatch<Self> {
        subscribe(None)
    }
}

/// Follows edits to either section, starting from `initial`.
pub fn watch_theme_settings(initial: ThemeSettings) -> SectionWatch<ThemeSettings> {
    subscribe(Some(initial))
}

fn subscribe(initial: Option<ThemeSettings>) -> SectionWatch<ThemeSettings> {
    let load_after_subscribing = initial.is_none();
    let (sender, mut receiver) = watch::channel(initial.unwrap_or_default());
    let appearance_sender = sender.clone();
    let appearance =
        crownos_config::subscribe_typed::<Appearance, _>(Appearance::SECTION, move |appearance| {
            appearance_sender.send_modify(|settings| settings.appearance = appearance);
        });
    let overrides_sender = sender.clone();
    let overrides = crownos_config::subscribe_typed::<ThemeOverrides, _>(
        ThemeOverrides::SECTION,
        move |overrides| {
            overrides_sender.send_modify(|settings| settings.overrides = overrides);
        },
    );
    if load_after_subscribing {
        sender.send_modify(|settings| *settings = ThemeSettings::load());
        receiver.mark_unchanged();
    }
    SectionWatch::from_parts(receiver, vec![appearance, overrides])
}
