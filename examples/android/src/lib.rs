//! The same preferences view as the desktop sample, hosted in Android's NativeActivity.
#![cfg(target_os = "android")]

#[path = "../../../crownui/examples/preferences.rs"]
mod preferences;

#[unsafe(no_mangle)]
fn android_main(app: crownui::AndroidApp) {
    if let Err(error) = crownui::run_android(app, preferences::preferences(), preferences::config())
    {
        eprintln!("CrownUI failed to run preferences: {error}");
    }
}
