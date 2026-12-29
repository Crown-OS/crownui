use graphics::GraphicsError;
use impellers::{DisplayList, ISize, PixelFormat};
#[cfg(any(target_os = "windows", target_os = "android"))]
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use super::{egl::EglWindow, frame_error, native::NativeWindow};
use crate::error::InitError;

const DEFAULT_FRAMEBUFFER: u64 = 0;

/// Drop the Impeller context before EGL and the Wayland wrapper after EGL.
pub(crate) struct GlesTarget {
    context: impellers::Context,
    egl: EglWindow,
    native: NativeWindow,
    size: (u32, u32),
    presented: Option<(u32, u32)>,
}

impl GlesTarget {
    #[cfg(any(target_os = "windows", target_os = "android"))]
    pub(crate) fn create<S: HasWindowHandle + HasDisplayHandle>(
        window: &S,
    ) -> Result<Self, InitError> {
        Self::new(NativeWindow::from_handle(window)?)
    }

    #[cfg(any(target_os = "windows", target_os = "android"))]
    pub(crate) fn api(&self) -> super::RenderApi {
        super::RenderApi::Gles
    }

    pub(super) fn new(native: NativeWindow) -> Result<Self, InitError> {
        let egl = EglWindow::new(&native)?;
        // SAFETY: the EGL context is current on this thread and outlives the Impeller context.
        let context =
            unsafe { impellers::Context::new_opengl_es(|name| egl.gl_proc_address(name)) }
                .map_err(InitError::Impeller)?;
        Ok(Self {
            context,
            egl,
            native,
            size: (1, 1),
            presented: None,
        })
    }

    pub(crate) fn device_name(&self) -> Result<String, InitError> {
        const GL_RENDERER: u32 = 0x1f01;
        type GlGetString = unsafe extern "system" fn(u32) -> *const std::ffi::c_char;
        let address = self.egl.gl_proc_address("glGetString");
        if address.is_null() {
            return Err(InitError::Impeller("glGetString unavailable"));
        }
        // SAFETY: the loader returned glGetString for the current GLES context.
        let name = unsafe {
            std::mem::transmute::<*mut std::ffi::c_void, GlGetString>(address)(GL_RENDERER)
        };
        if name.is_null() {
            return Err(InitError::Impeller("missing GL renderer string"));
        }
        // SAFETY: GL owns this terminated string until the current context is destroyed.
        Ok(unsafe { std::ffi::CStr::from_ptr(name) }
            .to_string_lossy()
            .into_owned())
    }

    pub(crate) fn context(&self) -> &impellers::Context {
        &self.context
    }

    pub(crate) fn activate(&self) -> Result<(), khronos_egl::Error> {
        self.egl.make_current()
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        #[cfg(target_os = "linux")]
        if let NativeWindow::Wayland { window, .. } = &self.native {
            let to_egl = |pixels: u32| i32::try_from(pixels).unwrap_or(i32::MAX);
            window.resize(to_egl(width), to_egl(height), 0, 0);
        }
        self.size = (width, height);
    }

    pub(crate) fn presented_size(&self) -> Option<(u32, u32)> {
        self.presented
    }

    pub(crate) fn prepare_frame(&mut self) -> Result<(), GraphicsError> {
        if self.native.needs_new_surface(self.presented, self.size) {
            // A failed reopen or draw must retry even if the window returns to its old size.
            self.presented = None;
            self.egl.reopen_surface(&self.native).map_err(frame_error)
        } else {
            self.activate().map_err(frame_error)
        }
    }

    pub(crate) fn present(&mut self, frame: &DisplayList) -> Result<bool, GraphicsError> {
        let (width, height) = self.size;
        // SAFETY: the default framebuffer of the current EGL surface is complete and sized by
        // the last resize; the wrapped surface is dropped before swapping.
        let wrapped = unsafe {
            self.context.wrap_fbo(
                DEFAULT_FRAMEBUFFER,
                PixelFormat::RGBA8888,
                ISize::new(width.into(), height.into()),
            )
        };
        let Some(mut surface) = wrapped else {
            return Ok(false);
        };
        surface.draw_display_list(frame).map_err(frame_error)?;
        drop(surface);
        self.egl.swap_buffers().map_err(frame_error)?;
        self.presented = Some(self.size);
        Ok(true)
    }
}
