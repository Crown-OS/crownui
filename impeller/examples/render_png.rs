#[cfg(target_os = "linux")]
#[path = "linux/render_png.rs"]
mod linux;

#[cfg(target_os = "linux")]
fn main() -> anyhow::Result<()> {
    linux::run()
}

#[cfg(not(target_os = "linux"))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("render_png requires offscreen EGL on Linux")
}
