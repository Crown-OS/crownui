#![doc = include_str!("../README.md")]
#![deny(missing_docs)]

mod backend;
mod composite;
#[cfg(target_os = "linux")]
mod dmabuf;
mod error;
#[cfg(target_os = "linux")]
mod offscreen;
mod pixels;
mod png_encoding;
mod renderer;
mod resources;
mod segment_textures;
mod target;
mod text;
mod translate;
mod util;
#[cfg(target_os = "linux")]
mod vulkan;

pub use backend::ImpellerBackend;
#[cfg(target_os = "linux")]
pub use dmabuf::{DmabufImage, DmabufPlane, RenderNode};
#[cfg(target_os = "linux")]
pub use offscreen::Offscreen;
pub use pixels::Pixels;
pub use png_encoding::encode_png;
pub use renderer::ImpellerRenderer;
pub use target::RenderApi;
pub use text::{ImpellerTextLayout, ImpellerTextSystem};
#[cfg(target_os = "linux")]
pub use vulkan::select_vulkan_driver;
