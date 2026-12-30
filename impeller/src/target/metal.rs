use graphics::GraphicsError;
use impellers::DisplayList;
use objc2::{
    Message,
    rc::{Retained, autoreleasepool},
};
use objc2_metal::{MTLCreateSystemDefaultDevice, MTLDevice, MTLTexture};
use objc2_quartz_core::{CAMetalDrawable, CAMetalLayer};

use super::{RenderApi, frame_error};
use crate::error::InitError;

/// The host attaches and sizes the layer on the AppKit thread.
pub(crate) struct MetalTarget {
    context: impellers::Context,
    layer: Retained<CAMetalLayer>,
    size: Option<(u32, u32)>,
}

impl MetalTarget {
    pub(crate) fn create(layer: &CAMetalLayer) -> Result<Self, InitError> {
        let default =
            MTLCreateSystemDefaultDevice().ok_or(InitError::Impeller("no system Metal device"))?;
        let device = layer
            .device()
            .ok_or(InitError::Impeller("CAMetalLayer has no device"))?;
        if !std::ptr::eq(Retained::as_ptr(&default), Retained::as_ptr(&device)) {
            return Err(InitError::Impeller(
                "CAMetalLayer must use the system Metal device",
            ));
        }
        // SAFETY: the layer and Impeller both use the system device on this Mac.
        let context = unsafe { impellers::Context::new_metal() }.map_err(InitError::Impeller)?;
        Ok(Self {
            context,
            layer: layer.retain(),
            size: None,
        })
    }

    pub(crate) fn device_name(&self) -> Result<String, InitError> {
        self.layer
            .device()
            .map(|device| device.name().to_string())
            .ok_or(InitError::Impeller("no Metal device"))
    }

    pub(crate) fn api(&self) -> RenderApi {
        RenderApi::Metal
    }

    pub(crate) fn context(&self) -> &impellers::Context {
        &self.context
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        if self.size != Some((width, height)) {
            self.size = None;
        }
    }

    pub(crate) fn presented_size(&self) -> Option<(u32, u32)> {
        self.size
    }

    pub(crate) fn present(&mut self, frame: &DisplayList) -> Result<bool, GraphicsError> {
        // A dedicated render thread has no AppKit pool. Release each drawable before the next frame.
        autoreleasepool(|_| {
            let Some(drawable) = self.layer.nextDrawable() else {
                return Ok(false);
            };
            let texture = drawable.texture();
            // SAFETY: retain the drawable from the matching device through submission.
            let mut surface = unsafe {
                self.context
                    .wrap_metal_drawable(Retained::as_ptr(&drawable).cast_mut().cast())
            }
            .ok_or_else(|| frame_error("Impeller could not wrap the Metal drawable"))?;
            surface.draw_display_list(frame).map_err(frame_error)?;
            surface.present().map_err(frame_error)?;
            self.size = Some((texture.width() as u32, texture.height() as u32));
            Ok(true)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_a_layer_without_a_device() {
        let layer = CAMetalLayer::new();
        layer.setDevice(None);
        assert!(MetalTarget::create(&layer).is_err());
    }
}
