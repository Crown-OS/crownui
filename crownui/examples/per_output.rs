#[cfg(all(target_os = "linux", feature = "wayland", feature = "impeller"))]
#[path = "per_output/linux.rs"]
mod linux;

fn main() -> Result<(), crownui::RunError> {
    #[cfg(all(target_os = "linux", feature = "wayland", feature = "impeller"))]
    {
        linux::run()
    }
    #[cfg(not(all(target_os = "linux", feature = "wayland", feature = "impeller")))]
    Err(crownui::RunError::Platform(
        "This example requires Wayland and Impeller on Linux".into(),
    ))
}
