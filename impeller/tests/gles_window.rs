#![cfg(target_os = "linux")]

//! OpenGL ES windows on a real compositor.

mod window;

use anyhow::{Context as _, Result};
use geometry::WHITE;
use graphics::{Composition, Renderer};
use impeller::RenderApi;
use khronos_egl as egl;

use window::{SIZE, with_window};

/// The size of the buffers the window presents.
fn buffer_size() -> Result<(u32, u32)> {
    let api = &egl::API;
    let display = api.get_current_display().context("EGL is in use")?;
    let surface = api
        .get_current_surface(egl::DRAW)
        .context("the window is current")?;
    let length = |attribute| -> Result<u32> {
        Ok(api.query_surface(display, surface, attribute)?.try_into()?)
    };
    Ok((length(egl::WIDTH)?, length(egl::HEIGHT)?))
}

#[test]
#[ignore = "needs a Wayland compositor and CROWNUI_RENDERER=gles"]
fn the_first_frame_fills_the_window() -> Result<()> {
    with_window(|renderer| {
        anyhow::ensure!(renderer.api() == RenderApi::Gles, "GLES is not in use");
        renderer.set_viewport(SIZE.0, SIZE.1, 1.0);
        renderer.render(&Composition {
            clear_color: WHITE,
            ..Composition::default()
        })?;
        let presented = buffer_size()?;
        anyhow::ensure!(presented == SIZE, "the window shows {presented:?}");
        Ok(())
    })
}
