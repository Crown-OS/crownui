#[cfg(target_os = "linux")]
mod wayland;

fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "linux")]
    {
        wayland::run()
    }

    #[cfg(not(target_os = "linux"))]
    anyhow::bail!("This example requires a Linux Wayland session")
}
