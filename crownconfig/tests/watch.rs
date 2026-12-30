#![cfg(target_os = "linux")]

use std::{fs, time::Duration};

use crownconfig::{AccentColor, Appearance, ThemeSettings, watch_theme_settings};

#[tokio::test]
async fn editing_either_file_updates_the_watched_settings() -> Result<(), Box<dyn std::error::Error>>
{
    let directory = std::env::temp_dir().join(format!("crownconfig-watch-{}", std::process::id()));
    fs::create_dir_all(&directory)?;
    // SAFETY: this binary holds a single test, so no other thread reads the environment.
    unsafe {
        std::env::set_var("CROWN_CONFIG_DIR", &directory);
        std::env::set_var("CROWN_CONFIG_LAYERS", "");
        std::env::set_var("CROWN_CONFIG_HISTORY", directory.join("history"));
    }

    let mut watch = watch_theme_settings(ThemeSettings::default());
    assert_eq!(watch.current(), ThemeSettings::default());

    fs::write(
        directory.join("appearance.ron"),
        "(dark_mode: false, accent: Pink)",
    )?;
    let after_appearance = tokio::time::timeout(Duration::from_secs(5), watch.changed()).await?;
    assert_eq!(
        after_appearance.appearance,
        Appearance {
            dark_mode: false,
            accent: AccentColor::Pink,
            ..Appearance::default()
        }
    );

    let mut loaded = ThemeSettings::watch();
    assert_eq!(loaded.current(), after_appearance);
    fs::write(
        directory.join("theme.ron"),
        r##"(dark: {"surface.bg": "#000000"})"##,
    )?;
    let after_theme = tokio::time::timeout(Duration::from_secs(5), watch.changed()).await?;
    assert_eq!(after_theme.overrides.dark["surface.bg"], "#000000");
    assert_eq!(after_theme.appearance.accent, AccentColor::Pink);

    let updated = tokio::time::timeout(Duration::from_secs(5), loaded.changed()).await?;
    assert_eq!(updated, after_theme);
    drop(loaded);
    drop(watch);
    fs::remove_dir_all(&directory)?;
    Ok(())
}
