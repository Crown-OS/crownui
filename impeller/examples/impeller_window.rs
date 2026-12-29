#[cfg(target_os = "linux")]
#[path = "linux/impeller_window.rs"]
mod linux;

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("impeller_window requires a Wayland session on Linux")
}
