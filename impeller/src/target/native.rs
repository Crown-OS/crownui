use std::ffi::c_void;

use khronos_egl as egl;
#[cfg(any(target_os = "android", target_os = "windows"))]
use raw_window_handle::{HasDisplayHandle, HasWindowHandle, RawDisplayHandle, RawWindowHandle};
#[cfg(target_os = "linux")]
use raw_window_handle::{XlibDisplayHandle, XlibWindowHandle};
#[cfg(target_os = "linux")]
use wayland_egl::WlEglSurface;

use super::egl::EglApi;
use crate::error::InitError;

/// The host retains the window until renderer teardown. An Xlib host owns its shared
/// EGL display, and must terminate it before closing its Xlib connection.
pub(super) enum NativeWindow {
    #[cfg(target_os = "linux")]
    Wayland {
        display: *mut c_void,
        window: WlEglSurface,
    },
    #[cfg(target_os = "linux")]
    Xlib {
        display: *mut c_void,
        screen: i32,
        window: std::ffi::c_ulong,
        visual: i32,
    },
    #[cfg(any(target_os = "windows", target_os = "android"))]
    System(*mut c_void),
}

impl NativeWindow {
    #[cfg(target_os = "linux")]
    pub(super) fn wayland(
        pointers: super::wayland::WaylandSurfacePointers,
    ) -> Result<Self, InitError> {
        // SAFETY: the host's wl_surface lease outlives this wl_egl_window.
        let window = unsafe { WlEglSurface::new_from_raw(pointers.surface.cast(), 1, 1) }?;
        Ok(Self::Wayland {
            display: pointers.display,
            window,
        })
    }

    #[cfg(target_os = "linux")]
    pub(super) fn xlib(
        display: XlibDisplayHandle,
        window: XlibWindowHandle,
    ) -> Result<Self, InitError> {
        let invalid = InitError::UnsupportedSurface("Xlib display, screen, window and visual ID");
        let Some(connection) = display.display else {
            return Err(invalid);
        };
        if display.screen < 0
            || window.window == 0
            || window.visual_id == 0
            || window.visual_id > i32::MAX as _
        {
            return Err(invalid);
        }
        Ok(Self::Xlib {
            display: connection.as_ptr(),
            screen: display.screen,
            window: window.window,
            visual: window.visual_id as i32,
        })
    }

    #[cfg(any(target_os = "android", target_os = "windows"))]
    pub(super) fn from_handle<S: HasWindowHandle + HasDisplayHandle>(
        window: &S,
    ) -> Result<Self, InitError> {
        let display = window.display_handle().map_err(InitError::Handle)?.as_raw();
        let handle = window.window_handle().map_err(InitError::Handle)?.as_raw();
        match (display, handle) {
            #[cfg(target_os = "android")]
            (RawDisplayHandle::Android(_), RawWindowHandle::AndroidNdk(handle)) => {
                Ok(Self::System(handle.a_native_window.as_ptr()))
            }
            #[cfg(target_os = "windows")]
            (RawDisplayHandle::Windows(_), RawWindowHandle::Win32(handle)) => {
                Ok(Self::System(handle.hwnd.get() as *mut c_void))
            }
            #[cfg(target_os = "android")]
            _ => Err(InitError::UnsupportedSurface("Android NDK")),
            #[cfg(target_os = "windows")]
            _ => Err(InitError::UnsupportedSurface("Win32")),
        }
    }

    pub(super) fn needs_new_surface(
        &self,
        presented: Option<(u32, u32)>,
        wanted: (u32, u32),
    ) -> bool {
        // Wayland creates a 1x1 buffer before configure. Later resizes use wl_egl_window_resize.
        #[cfg(target_os = "linux")]
        if matches!(self, Self::Wayland { .. }) {
            return presented.is_none();
        }
        // EGL can use the old buffer until the swap after a resize, even on a static page.
        presented != Some(wanted)
    }

    pub(super) fn display(&self, api: &EglApi) -> Result<egl::Display, InitError> {
        #[cfg(target_os = "linux")]
        {
            const WAYLAND: egl::Enum = 0x31d8;
            const X11: egl::Enum = 0x31d5;
            const X11_SCREEN: egl::Attrib = 0x31d6;
            // SAFETY: each native display pointer matches its platform and remains live.
            Ok(unsafe {
                match self {
                    Self::Wayland { display, .. } => {
                        api.get_platform_display(WAYLAND, *display, &[egl::ATTRIB_NONE])
                    }
                    Self::Xlib {
                        display, screen, ..
                    } => api.get_platform_display(
                        X11,
                        *display,
                        &[X11_SCREEN, *screen as egl::Attrib, egl::ATTRIB_NONE],
                    ),
                }
            }?)
        }
        #[cfg(target_os = "windows")]
        {
            const PLATFORM_ANGLE: egl::Enum = 0x3202;
            const TYPE: egl::Attrib = 0x3203;
            const D3D11: egl::Attrib = 0x3208;
            const DEVICE_TYPE: egl::Attrib = 0x3209;
            const HARDWARE: egl::Attrib = 0x320a;
            // SAFETY: ANGLE accepts the default display with the D3D11 hardware attributes.
            Ok(unsafe {
                api.get_platform_display(
                    PLATFORM_ANGLE,
                    egl::DEFAULT_DISPLAY,
                    &[TYPE, D3D11, DEVICE_TYPE, HARDWARE, egl::ATTRIB_NONE],
                )
            }?)
        }
        #[cfg(target_os = "android")]
        {
            // SAFETY: the Android platform uses EGL_DEFAULT_DISPLAY.
            unsafe { api.get_display(egl::DEFAULT_DISPLAY) }.ok_or(InitError::NoEglDisplay)
        }
    }

    pub(super) fn open(
        &self,
        api: &EglApi,
        display: egl::Display,
        config: egl::Config,
    ) -> Result<egl::Surface, InitError> {
        #[cfg(target_os = "android")]
        {
            #[link(name = "android")]
            unsafe extern "C" {
                fn ANativeWindow_setBuffersGeometry(
                    window: *mut c_void,
                    width: i32,
                    height: i32,
                    format: i32,
                ) -> i32;
            }
            let Self::System(window) = self;
            let format = api.get_config_attrib(display, config, egl::NATIVE_VISUAL_ID)?;
            // SAFETY: this is a live ANativeWindow. Zero sizes select its current dimensions.
            let status = unsafe { ANativeWindow_setBuffersGeometry(*window, 0, 0, format) };
            if status != 0 {
                return Err(InitError::BufferGeometry(status));
            }
        }
        // SAFETY: the host retains the window. Platform X11 uses a pointer to the XID,
        // while eglCreateWindowSurface takes an HWND or ANativeWindow directly.
        Ok(unsafe {
            match self {
                #[cfg(target_os = "linux")]
                Self::Wayland { window, .. } => api.create_platform_window_surface(
                    display,
                    config,
                    window.ptr().cast_mut(),
                    &[egl::ATTRIB_NONE],
                ),
                #[cfg(target_os = "linux")]
                Self::Xlib { window, .. } => api.create_platform_window_surface(
                    display,
                    config,
                    std::ptr::from_ref(window).cast_mut().cast(),
                    &[egl::ATTRIB_NONE],
                ),
                #[cfg(any(target_os = "android", target_os = "windows"))]
                Self::System(window) => {
                    api.create_window_surface(display, config, window.cast(), None)
                }
            }
        }?)
    }
}
