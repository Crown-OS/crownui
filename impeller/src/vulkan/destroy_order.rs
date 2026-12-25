use std::sync::OnceLock;

use ash::vk;

use super::surface_extents::{forget_swapchain, hold_surface};

pub(super) static REAL_DESTROY_SURFACE: OnceLock<vk::PFN_vkDestroySurfaceKHR> = OnceLock::new();
pub(super) static REAL_DESTROY_SWAPCHAIN: OnceLock<vk::PFN_vkDestroySwapchainKHR> = OnceLock::new();

/// When Impeller fails to recreate a swapchain it destroys the surface before the old swapchain,
/// which still points into it: Mesa then locks a freed mutex and never returns. Such a surface is
/// kept until [`destroy_swapchain_and_held_surface`] gets its swapchain.
pub(super) unsafe extern "system" fn destroy_surface_after_its_swapchain(
    instance: vk::Instance,
    surface: vk::SurfaceKHR,
    allocator: *const vk::AllocationCallbacks<'_>,
) {
    if hold_surface(surface, instance) {
        return;
    }
    if let Some(real) = REAL_DESTROY_SURFACE.get() {
        // SAFETY: arguments come straight from Impeller's call into this command.
        unsafe { real(instance, surface, allocator) };
    }
}

pub(super) unsafe extern "system" fn destroy_swapchain_and_held_surface(
    device: vk::Device,
    swapchain: vk::SwapchainKHR,
    allocator: *const vk::AllocationCallbacks<'_>,
) {
    if let Some(real) = REAL_DESTROY_SWAPCHAIN.get() {
        // SAFETY: arguments come straight from Impeller's call into this command.
        unsafe { real(device, swapchain, allocator) };
    }
    if let Some((surface, instance)) = forget_swapchain(swapchain)
        && let Some(real) = REAL_DESTROY_SURFACE.get()
    {
        // SAFETY: Impeller already gave the surface up, without an allocator as for everything
        // else, and its last swapchain is gone.
        unsafe { real(instance, surface, std::ptr::null()) };
    }
}
