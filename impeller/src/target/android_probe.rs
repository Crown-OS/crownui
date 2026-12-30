use std::ffi::{CString, c_char, c_int};

use super::RenderTarget;

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
}

/// Report the actual EGL renderer only after the first swap on this surface.
pub(crate) fn report(target: &RenderTarget) {
    const ANDROID_LOG_INFO: c_int = 4;
    if let Ok(name) = target.device_name()
        && let Ok(message) = CString::new(format!("Gles: {name}"))
    {
        // SAFETY: both strings are terminated and remain live until liblog copies their bytes.
        unsafe {
            __android_log_write(ANDROID_LOG_INFO, c"CrownUIProbe".as_ptr(), message.as_ptr());
        }
    }
}
