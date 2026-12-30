#![cfg(target_os = "linux")]

use std::ptr::NonNull;

use anyhow::{Context, Result, ensure};
use geometry::{BLACK, Color, WHITE};
use graphics::{Composition, CreateRenderer, Renderer};
use impeller::{ImpellerBackend, RenderApi};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle, XlibDisplayHandle,
    XlibWindowHandle,
};
use x11_dl::xlib;

struct Window {
    api: xlib::Xlib,
    display: NonNull<xlib::Display>,
    id: xlib::Window,
}

impl Window {
    fn open() -> Result<Self> {
        let api = xlib::Xlib::open()?;
        // SAFETY: a null display name selects DISPLAY. Check the connection before use.
        let display = NonNull::new(unsafe { (api.XOpenDisplay)(std::ptr::null()) })
            .context("XOpenDisplay")?;
        let connection = display.as_ptr();
        // SAFETY: the root belongs to this display. This test owns its new child window.
        let id = unsafe {
            let root = (api.XDefaultRootWindow)(connection);
            let id = (api.XCreateSimpleWindow)(connection, root, 0, 0, 320, 200, 0, 0, 0);
            (api.XMapWindow)(connection, id);
            (api.XSync)(connection, 0);
            id
        };
        Ok(Self { api, display, id })
    }

    fn pixel(&self, x: i32, y: i32) -> Result<u32> {
        // SAFETY: read one in-bounds pixel of the mapped window and release the image.
        unsafe {
            let image = (self.api.XGetImage)(
                self.display.as_ptr(),
                self.id,
                x,
                y,
                1,
                1,
                (self.api.XAllPlanes)(),
                xlib::ZPixmap,
            );
            ensure!(!image.is_null(), "XGetImage failed");
            let pixel = (self.api.XGetPixel)(image, 0, 0);
            (self.api.XDestroyImage)(image);
            Ok(pixel as u32 & 0x00ff_ffff)
        }
    }
}

impl HasDisplayHandle for Window {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        // SAFETY: the connection is open until Drop.
        unsafe {
            let screen = (self.api.XDefaultScreen)(self.display.as_ptr());
            Ok(DisplayHandle::borrow_raw(
                XlibDisplayHandle::new(Some(self.display.cast()), screen).into(),
            ))
        }
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        // SAFETY: XCreateSimpleWindow inherits the root visual and lives until Drop.
        unsafe {
            let screen = (self.api.XDefaultScreen)(self.display.as_ptr());
            let visual = (self.api.XDefaultVisual)(self.display.as_ptr(), screen);
            let mut handle = XlibWindowHandle::new(self.id);
            handle.visual_id = (self.api.XVisualIDFromVisual)(visual);
            Ok(WindowHandle::borrow_raw(handle.into()))
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: this test owns the window and connection and has released the renderer.
        unsafe {
            (self.api.XDestroyWindow)(self.display.as_ptr(), self.id);
            (self.api.XCloseDisplay)(self.display.as_ptr());
        }
    }
}

#[test]
#[ignore = "needs an isolated 24-bit X server, e.g. xvfb-run"]
fn x11_presents_and_resizes_the_default_visual() -> Result<()> {
    let window = Window::open()?;
    let mut renderer = ImpellerBackend::create_renderer(&window)?;
    assert_eq!(renderer.api(), RenderApi::Gles);
    for (width, height, clear_color, expected) in [
        (420, 250, WHITE, 0xffffff),
        (480, 300, Color::new(1.0, 0.0, 0.0, 1.0), 0xff0000),
        (480, 300, BLACK, 0),
        (180, 160, WHITE, 0xffffff),
    ] {
        // SAFETY: resize the mapped test window before rendering.
        unsafe {
            (window.api.XResizeWindow)(window.display.as_ptr(), window.id, width, height);
            (window.api.XSync)(window.display.as_ptr(), 0);
        }
        renderer.set_viewport(width, height, 1.0);
        renderer.render(&Composition {
            clear_color,
            ..Composition::default()
        })?;
        assert_eq!(renderer.presented_size(), Some((width, height)));
        assert_eq!(window.pixel(1, 1)?, expected);
        assert_eq!(
            window.pixel(width as i32 - 2, height as i32 - 2)?,
            expected,
            "{width}x{height}"
        );
    }
    assert_eq!(renderer.frames_presented(), 4);
    let display = khronos_egl::API
        .get_current_display()
        .context("current EGL display")?;
    drop(renderer);
    // This test owns all EGL contexts on the Xlib connection.
    khronos_egl::API.terminate(display)?;
    Ok(())
}
