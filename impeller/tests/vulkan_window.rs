#![cfg(target_os = "linux")]

//! Vulkan windows on a real compositor.

mod window;

use anyhow::Result;
use geometry::WHITE;
use graphics::{Composition, Renderer};
use impeller::RenderApi;

use window::{SIZE, with_window};

const TOO_LARGE: (u32, u32) = (1_000_000, 1_000_000);

#[test]
#[ignore = "needs a Wayland compositor and a Vulkan driver"]
fn a_window_draws_again_after_its_swapchain_could_not_be_recreated() -> Result<()> {
    with_window(|renderer| {
        anyhow::ensure!(renderer.api() == RenderApi::Vulkan, "Vulkan is not in use");
        let frame = Composition {
            clear_color: WHITE,
            ..Composition::default()
        };
        renderer.set_viewport(SIZE.0, SIZE.1, 1.0);
        renderer.render(&frame)?;
        renderer.set_viewport(TOO_LARGE.0, TOO_LARGE.1, 1.0);
        anyhow::ensure!(renderer.render(&frame).is_err(), "no driver allows this");
        renderer.set_viewport(SIZE.0, SIZE.1, 1.0);
        renderer.render(&frame)?;
        anyhow::ensure!(renderer.presented_size() == Some(SIZE));
        Ok(())
    })
}
