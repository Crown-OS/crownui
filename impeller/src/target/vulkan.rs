use std::ffi::c_void;

use ash::vk::{self, Handle};
use graphics::GraphicsError;
use impellers::{DisplayList, Surface, VkSwapChain};

use super::{frame_error, wayland::WaylandSurfacePointers};
use crate::{
    error::InitError,
    vulkan::{SurfaceExtent, create_context, create_wayland_surface, destroy_surface},
};

/// A Vulkan swapchain on a Wayland surface; fields drop swapchain first, context last.
pub(crate) struct VulkanTarget {
    swapchain: Option<VkSwapChain>,
    extent: SurfaceExtent,
    window: WaylandSurfacePointers,
    context: impellers::Context,
}

impl VulkanTarget {
    pub(crate) fn new(window: WaylandSurfacePointers) -> Result<Self, InitError> {
        let context = create_context()?;
        let surface = open_surface(&context, window)?;
        let Some(extent) = SurfaceExtent::claim(surface) else {
            let instance = instance_of(&context)?;
            // SAFETY: the surface was just created on `instance` and never shared.
            unsafe { destroy_surface(instance, surface) }?;
            return Err(InitError::SurfaceSlotsExhausted(SurfaceExtent::capacity()));
        };
        Ok(Self {
            swapchain: Some(open_swapchain(&context, surface)?),
            extent,
            window,
            context,
        })
    }

    pub(crate) fn context(&self) -> &impellers::Context {
        &self.context
    }

    pub(crate) fn resize(&mut self, width: u32, height: u32) {
        self.extent.set_wanted(width, height);
    }

    pub(crate) fn presented_size(&self) -> Option<(u32, u32)> {
        self.extent.swapchain_extent()
    }

    pub(crate) fn present(&mut self, frame: &DisplayList) -> Result<bool, GraphicsError> {
        let mut acquired = self.acquire();
        if acquired.is_none() {
            self.reopen().map_err(frame_error)?;
            acquired = self.acquire();
        }
        let Some(mut surface) = acquired else {
            return Ok(false);
        };
        surface.draw_display_list(frame).map_err(frame_error)?;
        surface.present().map_err(frame_error)?;
        Ok(true)
    }

    fn acquire(&mut self) -> Option<Surface> {
        self.swapchain
            .as_mut()
            .and_then(VkSwapChain::acquire_next_surface_new)
    }

    /// Starts over on a new Vulkan surface: once Impeller fails to recreate a swapchain, because
    /// memory ran out or the surface was lost, it never yields an image again.
    fn reopen(&mut self) -> Result<(), InitError> {
        tracing::warn!("the Vulkan swapchain has no image, opening a new one");
        self.swapchain = None;
        let surface = open_surface(&self.context, self.window)?;
        self.extent.follow(surface);
        self.swapchain = Some(open_swapchain(&self.context, surface)?);
        Ok(())
    }

    pub(crate) fn release_swapchain(&mut self) {
        self.swapchain = None;
    }
}

fn instance_of(context: &impellers::Context) -> Result<*mut c_void, InitError> {
    let info = context.get_vulkan_info().map_err(InitError::Impeller)?;
    Ok(info.vk_instance)
}

fn open_surface(
    context: &impellers::Context,
    window: WaylandSurfacePointers,
) -> Result<vk::SurfaceKHR, InitError> {
    let instance = instance_of(context)?;
    // SAFETY: the instance is the context's own; the caller keeps the Wayland objects alive
    // longer than the renderer.
    unsafe { create_wayland_surface(instance, window.display, window.surface) }
}

fn open_swapchain(
    context: &impellers::Context,
    surface: vk::SurfaceKHR,
) -> Result<VkSwapChain, InitError> {
    // SAFETY: the surface belongs to the context's instance; Impeller takes ownership of it.
    unsafe { context.create_new_vulkan_swapchain(surface.as_raw() as *mut c_void) }.ok_or(
        InitError::Impeller("ImpellerVulkanSwapchainCreateNew failed"),
    )
}
