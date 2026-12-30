use std::ffi::c_void;

/// The `wl_display` and `wl_surface` a renderer presents to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct WaylandSurfacePointers {
    pub(crate) display: *mut c_void,
    pub(crate) surface: *mut c_void,
}
