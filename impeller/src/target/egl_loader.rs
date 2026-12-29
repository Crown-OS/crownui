use std::{ffi::c_void, sync::OnceLock};

use super::egl::EglApi;
use crate::error::InitError;
use libloading::Library;

/// Keep both libraries loaded until after the last EGL call.
pub(super) struct EglLoader {
    pub(super) api: EglApi,
    gles: Library,
}

impl EglLoader {
    pub(super) fn shared() -> Result<&'static Self, InitError> {
        // EGL displays and ANGLE workers can outlive all individual window contexts.
        static DRIVER: OnceLock<EglLoader> = OnceLock::new();
        if let Some(driver) = DRIVER.get() {
            return Ok(driver);
        }
        let driver = Self::load()?;
        Ok(DRIVER.get_or_init(|| driver))
    }

    fn load() -> Result<Self, InitError> {
        #[cfg(target_os = "windows")]
        let (egl, gles) = {
            let executable =
                std::env::current_exe().map_err(|error| InitError::Driver(error.to_string()))?;
            (
                executable.with_file_name("libEGL.dll"),
                executable.with_file_name("libGLESv2.dll"),
            )
        };
        #[cfg(target_os = "android")]
        let (egl, gles) = ("libEGL.so", "libGLESv3.so");
        // SAFETY: only load the app's paired ANGLE libraries or Android system libraries.
        let gles =
            unsafe { Library::new(gles) }.map_err(|error| InitError::Driver(error.to_string()))?;
        // SAFETY: these are the EGL exports from the same driver.
        let api = unsafe { EglApi::load_required_from_filename(egl) }
            .map_err(|error| InitError::Driver(error.to_string()))?;
        Ok(Self { api, gles })
    }

    pub(super) fn gl_proc_address(&self, name: &str) -> *mut c_void {
        // The EGL 1.4 resolver can omit core GLES functions.
        // SAFETY: pass opaque addresses to Impeller. It knows each GL function's signature.
        if let Ok(symbol) = unsafe { self.gles.get::<*mut c_void>(name.as_bytes()) } {
            return *symbol;
        }
        self.api
            .get_proc_address(name)
            .map_or(std::ptr::null_mut(), |function| function as *mut c_void)
    }
}
