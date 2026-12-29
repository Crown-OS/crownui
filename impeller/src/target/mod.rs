#[cfg(all(target_os = "android", feature = "gpu-probe"))]
pub(crate) mod android_probe;
mod api;
mod device;
#[cfg(target_os = "linux")]
mod dmabuf;
#[cfg(not(target_os = "macos"))]
mod egl;
#[cfg(any(target_os = "windows", target_os = "android"))]
mod egl_loader;
#[cfg(target_os = "linux")]
mod framebuffer;
#[cfg(not(target_os = "macos"))]
mod gles;
#[cfg(target_os = "linux")]
mod headless_egl;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod metal;
#[cfg(not(target_os = "macos"))]
mod native;
#[cfg(target_os = "linux")]
mod offscreen;
#[cfg(target_os = "linux")]
mod vulkan;
#[cfg(target_os = "linux")]
mod wayland;

pub use api::RenderApi;
pub(crate) use api::frame_error;
pub(crate) use device::required_device;
#[cfg(target_os = "linux")]
pub(crate) use dmabuf::DmabufTarget;
#[cfg(any(target_os = "windows", target_os = "android"))]
pub(crate) use gles::GlesTarget as RenderTarget;
#[cfg(target_os = "linux")]
pub(crate) use linux::RenderTarget;
#[cfg(target_os = "macos")]
pub(crate) use metal::MetalTarget as RenderTarget;
#[cfg(target_os = "linux")]
pub(crate) use offscreen::OffscreenTarget;
