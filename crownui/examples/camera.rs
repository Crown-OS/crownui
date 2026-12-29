#[cfg(all(
    target_os = "linux",
    feature = "video",
    feature = "impeller",
    any(feature = "native", feature = "wayland")
))]
#[path = "camera/linux.rs"]
mod linux;

fn main() -> Result<(), crownui::RunError> {
    #[cfg(all(
        target_os = "linux",
        feature = "video",
        feature = "impeller",
        any(feature = "native", feature = "wayland")
    ))]
    {
        linux::run()
    }
    #[cfg(not(all(
        target_os = "linux",
        feature = "video",
        feature = "impeller",
        any(feature = "native", feature = "wayland")
    )))]
    Err(crownui::RunError::Platform(
        "This example requires a Linux desktop with PipeWire and the video feature".into(),
    ))
}
