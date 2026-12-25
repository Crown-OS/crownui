use std::ffi::c_void;

use khronos_egl as egl;
use wayland_egl::WlEglSurface;

use super::{FALLBACK_MSAA_SAMPLES, MSAA_SAMPLES};
use crate::error::InitError;

const EGL_PLATFORM_WAYLAND_KHR: egl::Enum = 0x31D8;
const VSYNC_SWAP_INTERVAL: egl::Int = 1;

/// An EGL GLES3 context and window surface, current on the creating thread.
pub(crate) struct EglWindow {
    display: egl::Display,
    config: egl::Config,
    surface: egl::Surface,
    context: egl::Context,
}

impl EglWindow {
    /// # Safety
    /// `wl_display` must be a live `wl_display` that outlives the returned window, and
    /// `native_window` must outlive it too.
    pub(crate) unsafe fn new(
        wl_display: *mut c_void,
        native_window: &WlEglSurface,
    ) -> Result<Self, InitError> {
        let api = &egl::API;
        // SAFETY: the caller guarantees `wl_display` is live.
        let display = unsafe {
            api.get_platform_display(EGL_PLATFORM_WAYLAND_KHR, wl_display, &[egl::ATTRIB_NONE])
        }?;
        api.initialize(display)?;
        api.bind_api(egl::OPENGL_ES_API)?;
        let color_attributes = [
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::STENCIL_SIZE,
            8,
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES3_BIT,
            egl::NONE,
        ];
        let multisampled = |samples: egl::Int| {
            let mut attributes = vec![egl::SAMPLE_BUFFERS, 1, egl::SAMPLES, samples];
            attributes.extend_from_slice(&color_attributes);
            attributes
        };
        let config = [MSAA_SAMPLES, FALLBACK_MSAA_SAMPLES]
            .into_iter()
            .map(multisampled)
            .chain([color_attributes.to_vec()])
            .find_map(|attributes| api.choose_first_config(display, &attributes).transpose())
            .transpose()?
            .ok_or(InitError::NoEglConfig)?;
        let context = api.create_context(
            display,
            config,
            None,
            &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE],
        )?;
        // SAFETY: the native window is a live wl_egl_window created for this display's surface.
        let surface = match unsafe { create_surface(display, config, native_window) } {
            Ok(surface) => surface,
            Err(error) => {
                let _ = api.destroy_context(display, context);
                return Err(error.into());
            }
        };
        let window = Self {
            display,
            config,
            surface,
            context,
        };
        window.make_current()?;
        api.swap_interval(display, VSYNC_SWAP_INTERVAL)?;
        Ok(window)
    }

    /// Starts over with a surface as large as `native_window` is now.
    ///
    /// # Safety
    /// `native_window` must be the live one this was made with.
    pub(crate) unsafe fn reopen_surface(
        &mut self,
        native_window: &WlEglSurface,
    ) -> Result<(), egl::Error> {
        let api = &egl::API;
        api.make_current(self.display, None, None, None)?;
        let _ = api.destroy_surface(self.display, self.surface);
        // SAFETY: the caller guarantees the native window is live, and its last surface is gone.
        self.surface = unsafe { create_surface(self.display, self.config, native_window) }?;
        self.make_current()?;
        api.swap_interval(self.display, VSYNC_SWAP_INTERVAL)
    }

    pub(crate) fn make_current(&self) -> Result<(), egl::Error> {
        egl::API.make_current(
            self.display,
            Some(self.surface),
            Some(self.surface),
            Some(self.context),
        )
    }

    pub(crate) fn swap_buffers(&self) -> Result<(), egl::Error> {
        egl::API.swap_buffers(self.display, self.surface)
    }
}

impl Drop for EglWindow {
    fn drop(&mut self) {
        let api = &egl::API;
        let _ = api.make_current(self.display, None, None, None);
        let _ = api.destroy_surface(self.display, self.surface);
        let _ = api.destroy_context(self.display, self.context);
    }
}

/// # Safety
/// `native_window` must be a live `wl_egl_window` of `display` that no other surface uses.
unsafe fn create_surface(
    display: egl::Display,
    config: egl::Config,
    native_window: &WlEglSurface,
) -> Result<egl::Surface, egl::Error> {
    // SAFETY: the caller guarantees the native window is live and free.
    unsafe {
        egl::API.create_platform_window_surface(
            display,
            config,
            native_window.ptr().cast_mut(),
            &[egl::ATTRIB_NONE],
        )
    }
}

pub(crate) fn gl_proc_address(name: &str) -> *mut c_void {
    egl::API
        .get_proc_address(name)
        .map_or(std::ptr::null_mut(), |function| function as *mut c_void)
}
