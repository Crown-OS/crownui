use objc2::rc::Retained;
use objc2_app_kit::NSView;
use objc2_foundation::NSSize;
use objc2_metal::{MTLCreateSystemDefaultDevice, MTLPixelFormat};
use objc2_quartz_core::CAMetalLayer;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use super::Error;
use crate::dpi::PhysicalSize;

#[derive(Clone)]
pub(super) struct MetalLayer(pub Retained<CAMetalLayer>);

// SAFETY: Only the retained Metal layer crosses threads. Core Animation
// supports drawing from a worker thread. The NSView stays on the main thread.
unsafe impl Send for MetalLayer {}

impl MetalLayer {
    pub fn attach(window: &Window) -> Result<Self, Error> {
        let RawWindowHandle::AppKit(handle) =
            window.window_handle().map_err(|_| Error::Metal)?.as_raw()
        else {
            return Err(Error::Metal);
        };
        let device = MTLCreateSystemDefaultDevice().ok_or(Error::Metal)?;
        let layer = CAMetalLayer::new();
        layer.setDevice(Some(&device));
        layer.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
        layer.setFramebufferOnly(false);
        // SAFETY: Winit returns a live NSView pointer on the main thread only.
        let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
        view.setLayer(Some(&layer));
        view.setWantsLayer(true);
        Ok(Self(layer))
    }

    pub fn resize(&self, size: PhysicalSize, scale: f64) {
        self.0.setContentsScale(scale);
        self.0
            .setDrawableSize(NSSize::new(f64::from(size.width), f64::from(size.height)));
    }
}
