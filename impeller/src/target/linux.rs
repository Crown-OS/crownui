use graphics::GraphicsError;
use impellers::DisplayList;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};

use super::{
    DmabufTarget, OffscreenTarget, RenderApi, gles::GlesTarget, headless_egl::HeadlessPlatform,
    native::NativeWindow, vulkan::VulkanTarget, wayland::WaylandSurfacePointers,
};
use crate::error::InitError;

const RENDERER_ENV: &str = "CROWNUI_RENDERER";

pub(crate) enum RenderTarget {
    Vulkan(VulkanTarget),
    Gles(GlesTarget),
    Offscreen(OffscreenTarget),
    Dmabuf(DmabufTarget),
}

impl RenderTarget {
    pub(crate) fn create<S: HasWindowHandle + HasDisplayHandle>(
        window: &S,
    ) -> Result<Self, InitError> {
        let display = window.display_handle().map_err(InitError::Handle)?.as_raw();
        let handle = window.window_handle().map_err(InitError::Handle)?.as_raw();
        match (display, handle) {
            (RawDisplayHandle::Wayland(display), RawWindowHandle::Wayland(surface)) => {
                Self::wayland(WaylandSurfacePointers {
                    display: display.display.as_ptr(),
                    surface: surface.surface.as_ptr(),
                })
            }
            (RawDisplayHandle::Xlib(display), RawWindowHandle::Xlib(surface)) => {
                GlesTarget::new(NativeWindow::xlib(display, surface)?).map(Self::Gles)
            }
            _ => Err(InitError::UnsupportedSurface("Wayland or Xlib")),
        }
    }

    fn wayland(window: WaylandSurfacePointers) -> Result<Self, InitError> {
        let gles = || GlesTarget::new(NativeWindow::wayland(window)?).map(Self::Gles);
        if std::env::var_os(RENDERER_ENV).is_some_and(|value| value == "gles") {
            return gles();
        }
        VulkanTarget::new(window)
            .map(Self::Vulkan)
            .or_else(|vulkan| {
                tracing::warn!(%vulkan, "Impeller Vulkan unavailable, falling back to GLES");
                gles().map_err(|gles| InitError::NoBackend {
                    vulkan: Box::new(vulkan),
                    gles: Box::new(gles),
                })
            })
    }

    pub(crate) fn device_name(&self) -> Result<String, InitError> {
        match self {
            Self::Vulkan(target) => crate::vulkan::device_name(target.context()),
            Self::Gles(target) => target.device_name(),
            Self::Dmabuf(_) | Self::Offscreen(_) => Err(InitError::Impeller("expected a window")),
        }
    }

    pub(crate) fn api(&self) -> RenderApi {
        match self {
            Self::Vulkan(_) => RenderApi::Vulkan,
            Self::Gles(_) => RenderApi::Gles,
            Self::Offscreen(target) => match target.platform() {
                HeadlessPlatform::Surfaceless => RenderApi::GlesSurfaceless,
                HeadlessPlatform::Pbuffer => RenderApi::GlesPbuffer,
            },
            Self::Dmabuf(_) => RenderApi::GlesSurfaceless,
        }
    }

    pub(crate) fn context(&self) -> &impellers::Context {
        match self {
            Self::Vulkan(target) => target.context(),
            Self::Gles(target) => target.context(),
            Self::Offscreen(target) => target.context(),
            Self::Dmabuf(target) => target.context(),
        }
    }

    /// Makes this target's context current where the API is thread-bound.
    pub(crate) fn activate(&self) -> Result<(), khronos_egl::Error> {
        match self {
            Self::Vulkan(_) => Ok(()),
            Self::Gles(target) => target.activate(),
            Self::Offscreen(target) => target.activate(),
            Self::Dmabuf(target) => target.activate(),
        }
    }

    pub(crate) fn prepare_frame(&mut self) -> Result<(), GraphicsError> {
        match self {
            Self::Gles(target) => target.prepare_frame(),
            _ => self.activate().map_err(super::frame_error),
        }
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        match self {
            Self::Vulkan(target) => target.resize(width, height),
            Self::Gles(target) => target.resize(width, height),
            Self::Offscreen(target) => target.resize(width, height),
            Self::Dmabuf(target) => target.resize(width, height),
        }
    }

    pub(crate) fn presented_size(&self) -> Option<(u32, u32)> {
        match self {
            Self::Vulkan(target) => target.presented_size(),
            Self::Gles(target) => target.presented_size(),
            Self::Offscreen(target) => target.presented_size(),
            Self::Dmabuf(target) => target.presented_size(),
        }
    }

    /// Draws and presents `frame`; `Ok(false)` when no surface was available (e.g. mid-resize).
    pub(crate) fn present(&mut self, frame: &DisplayList) -> Result<bool, GraphicsError> {
        match self {
            Self::Vulkan(target) => target.present(frame),
            Self::Gles(target) => target.present(frame),
            Self::Offscreen(target) => target.present(frame),
            Self::Dmabuf(target) => target.present(frame),
        }
    }

    /// The last frame as `(width, height, bottom-up premultiplied RGBA8)`; offscreen only.
    pub(crate) fn read_rgba(&self) -> Option<(u32, u32, Vec<u8>)> {
        match self {
            Self::Offscreen(target) => Some(target.read_rgba()),
            Self::Dmabuf(target) => Some(target.read_rgba()),
            Self::Vulkan(_) | Self::Gles(_) => None,
        }
    }

    pub(crate) fn release_offscreen(&self) -> Result<(), khronos_egl::Error> {
        match self {
            Self::Offscreen(target) => target.release(),
            _ => Ok(()),
        }
    }

    pub(crate) fn release_swapchain(&mut self) {
        if let Self::Vulkan(target) = self {
            target.release_swapchain();
        }
    }
}
