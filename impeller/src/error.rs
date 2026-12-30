use graphics::GraphicsError;

/// Why creating a renderer failed.
#[derive(Debug, thiserror::Error)]
pub(crate) enum InitError {
    #[cfg(not(target_os = "macos"))]
    #[error("unsupported window and display pair, expected {0}")]
    UnsupportedSurface(&'static str),
    #[cfg(any(target_os = "windows", target_os = "android"))]
    #[error("could not load EGL or GLES: {0}")]
    Driver(String),
    #[cfg(target_os = "android")]
    #[error("ANativeWindow_setBuffersGeometry failed (status {0})")]
    BufferGeometry(i32),
    #[cfg(not(target_os = "macos"))]
    #[error("window handle unavailable: {0}")]
    Handle(raw_window_handle::HandleError),
    #[cfg(target_os = "linux")]
    #[error("Vulkan loader: {0}")]
    VulkanLoader(#[from] ash::LoadingError),
    #[cfg(target_os = "linux")]
    #[error("Vulkan: {0}")]
    Vulkan(#[from] ash::vk::Result),
    #[cfg(target_os = "linux")]
    #[error("all {0} Vulkan surface extent slots are in use")]
    SurfaceSlotsExhausted(usize),
    #[cfg(not(target_os = "macos"))]
    #[error("EGL: {0}")]
    Egl(#[from] khronos_egl::Error),
    #[cfg(not(target_os = "macos"))]
    #[error("no RGBA8 + stencil8 GLES3 EGL config")]
    NoEglConfig,
    #[cfg(target_os = "linux")]
    #[error("EGL extension {0} is missing")]
    MissingEglExtension(&'static str),
    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[error("no default EGL display")]
    NoEglDisplay,
    #[cfg(target_os = "linux")]
    #[error("no EGL device drives render node {0}")]
    NoRenderNodeDevice(String),
    #[cfg(target_os = "linux")]
    #[error("GL entry point {0} is missing")]
    MissingGlFunction(&'static str),
    #[cfg(target_os = "linux")]
    #[error("GL: {0}")]
    Gl(String),
    #[cfg(target_os = "linux")]
    #[error("offscreen framebuffer incomplete (status {0:#x})")]
    IncompleteFramebuffer(u32),
    #[cfg(target_os = "linux")]
    #[error("wayland-egl: {0}")]
    WaylandEgl(#[from] wayland_egl::Error),
    #[error("hardware acceleration required, unqualified GPU: {0}")]
    UnqualifiedDevice(String),
    #[error("Impeller: {0}")]
    Impeller(&'static str),
    #[cfg(target_os = "linux")]
    #[error("Vulkan failed ({vulkan}) and the GLES fallback failed too ({gles})")]
    NoBackend {
        vulkan: Box<InitError>,
        gles: Box<InitError>,
    },
}

impl From<InitError> for GraphicsError {
    fn from(error: InitError) -> Self {
        GraphicsError::Initialization(error.to_string())
    }
}
