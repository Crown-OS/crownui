use graphics::GraphicsError;
use std::fmt::Display;

/// The GPU API a renderer presents with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RenderApi {
    /// Metal on macOS.
    Metal,
    /// Vulkan swapchain on Wayland.
    Vulkan,
    /// OpenGL ES through EGL, including ANGLE on Windows.
    Gles,
    /// Offscreen OpenGL ES on the EGL surfaceless platform.
    GlesSurfaceless,
    /// Offscreen OpenGL ES kept current by a pbuffer (no surfaceless platform).
    GlesPbuffer,
}

pub(crate) fn frame_error(error: impl Display) -> GraphicsError {
    GraphicsError::Frame(error.to_string())
}
