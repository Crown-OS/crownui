use std::ffi::c_void;

use khronos_egl as egl;

#[cfg(any(target_os = "windows", target_os = "android"))]
use super::egl_loader::EglLoader;
use super::native::NativeWindow;
use crate::error::InitError;

#[cfg(target_os = "linux")]
pub(super) type EglApi = egl::Instance<egl::Static>;
#[cfg(target_os = "windows")]
pub(super) type EglApi = egl::DynamicInstance<egl::EGL1_5>;
#[cfg(target_os = "android")]
pub(super) type EglApi = egl::DynamicInstance<egl::EGL1_4>;

pub(super) const MSAA_SAMPLES: i32 = 8;
const FALLBACK_MSAA_SAMPLES: i32 = 4;
const VSYNC_SWAP_INTERVAL: egl::Int = 1;

/// An EGL GLES3 context and window surface, current on the creating thread.
pub(super) struct EglWindow {
    display: egl::Display,
    config: egl::Config,
    surface: Option<egl::Surface>,
    context: egl::Context,
    #[cfg(any(target_os = "windows", target_os = "android"))]
    loader: &'static EglLoader,
}

impl EglWindow {
    pub(super) fn new(native: &NativeWindow) -> Result<Self, InitError> {
        #[cfg(target_os = "linux")]
        let api = &egl::API;
        #[cfg(any(target_os = "windows", target_os = "android"))]
        let loader = EglLoader::shared()?;
        #[cfg(any(target_os = "windows", target_os = "android"))]
        let api = &loader.api;
        let display = native.display(api)?;
        api.initialize(display)?;
        api.bind_api(egl::OPENGL_ES_API)?;
        let config = choose_config(api, display, native)?;
        let context = api.create_context(
            display,
            config,
            None,
            &[egl::CONTEXT_MAJOR_VERSION, 3, egl::NONE],
        )?;
        let surface = match native.open(api, display, config) {
            Ok(surface) => surface,
            Err(error) => {
                let _ = api.destroy_context(display, context);
                return Err(error);
            }
        };
        let window = Self {
            display,
            config,
            surface: Some(surface),
            context,
            #[cfg(any(target_os = "windows", target_os = "android"))]
            loader,
        };
        window.make_current()?;
        window.api().swap_interval(display, VSYNC_SWAP_INTERVAL)?;
        Ok(window)
    }

    fn api(&self) -> &EglApi {
        #[cfg(target_os = "linux")]
        {
            &egl::API
        }
        #[cfg(any(target_os = "windows", target_os = "android"))]
        {
            &self.loader.api
        }
    }

    pub(super) fn gl_proc_address(&self, name: &str) -> *mut c_void {
        #[cfg(target_os = "linux")]
        {
            gl_proc_address(name)
        }
        #[cfg(any(target_os = "windows", target_os = "android"))]
        {
            self.loader.gl_proc_address(name)
        }
    }

    pub(super) fn reopen_surface(&mut self, native: &NativeWindow) -> Result<(), InitError> {
        self.api().make_current(self.display, None, None, None)?;
        if let Some(previous) = self.surface.take() {
            self.api().destroy_surface(self.display, previous)?;
        }
        self.surface = Some(native.open(self.api(), self.display, self.config)?);
        self.make_current()?;
        self.api()
            .swap_interval(self.display, VSYNC_SWAP_INTERVAL)?;
        Ok(())
    }

    pub(super) fn make_current(&self) -> Result<(), egl::Error> {
        if self.surface.is_none() {
            // After a failed reopen, detach any other window before surfaceless teardown.
            self.api().make_current(self.display, None, None, None)?;
        }
        self.api()
            .make_current(self.display, self.surface, self.surface, Some(self.context))
    }

    pub(super) fn swap_buffers(&self) -> Result<(), egl::Error> {
        let surface = self.surface.ok_or(egl::Error::BadSurface)?;
        self.api().swap_buffers(self.display, surface)
    }
}

impl Drop for EglWindow {
    fn drop(&mut self) {
        let api = self.api();
        let _ = api.make_current(self.display, None, None, None);
        if let Some(surface) = self.surface.take() {
            let _ = self.api().destroy_surface(self.display, surface);
        }
        let _ = self.api().destroy_context(self.display, self.context);
    }
}

fn choose_config(
    api: &EglApi,
    display: egl::Display,
    native: &NativeWindow,
) -> Result<egl::Config, InitError> {
    let visual: Option<i32> = match native {
        #[cfg(target_os = "linux")]
        NativeWindow::Xlib { visual, .. } => Some(*visual),
        _ => None,
    };
    for samples in [MSAA_SAMPLES, FALLBACK_MSAA_SAMPLES, 0] {
        let attributes = [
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
            egl::SAMPLE_BUFFERS,
            i32::from(samples != 0),
            egl::SAMPLES,
            samples,
            egl::NONE,
        ];
        if let Some(visual) = visual {
            let count = api.matching_config_count(display, &attributes)?;
            let mut configs = Vec::with_capacity(count);
            api.choose_config(display, &attributes, &mut configs)?;
            for config in configs {
                if api.get_config_attrib(display, config, egl::NATIVE_VISUAL_ID)? == visual {
                    return Ok(config);
                }
            }
        } else if let Some(config) = api.choose_first_config(display, &attributes)? {
            return Ok(config);
        }
    }
    Err(InitError::NoEglConfig)
}

#[cfg(target_os = "linux")]
pub(crate) fn gl_proc_address(name: &str) -> *mut c_void {
    egl::API
        .get_proc_address(name)
        .map_or(std::ptr::null_mut(), |function| function as *mut c_void)
}
