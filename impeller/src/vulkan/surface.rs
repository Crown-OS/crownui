use std::ffi::c_void;

use ash::vk::{self, Handle};

use super::loader::entry;
use crate::error::InitError;

/// Creates a `VkSurfaceKHR` for a Wayland surface on Impeller's instance.
///
/// # Safety
/// `instance` must be the live instance of an Impeller Vulkan context, and `display` and
/// `surface` live `wl_display` / `wl_surface` pointers that outlive the returned surface.
pub(crate) unsafe fn create_wayland_surface(
    instance: *mut c_void,
    display: *mut c_void,
    surface: *mut c_void,
) -> Result<vk::SurfaceKHR, InitError> {
    let entry = entry()?;
    // SAFETY: the caller guarantees `instance` is a live VkInstance.
    let instance =
        unsafe { ash::Instance::load(entry.static_fn(), vk::Instance::from_raw(instance as u64)) };
    let wayland_surface = ash::khr::wayland_surface::Instance::new(entry, &instance);
    let create_info = vk::WaylandSurfaceCreateInfoKHR::default()
        .display(display)
        .surface(surface);
    // SAFETY: the caller guarantees both Wayland pointers are live.
    Ok(unsafe { wayland_surface.create_wayland_surface(&create_info, None) }?)
}

/// Destroys a surface that was never handed to Impeller.
///
/// # Safety
/// `instance` must be the live instance `surface` was created on, and nothing may use `surface`.
pub(crate) unsafe fn destroy_surface(
    instance: *mut c_void,
    surface: vk::SurfaceKHR,
) -> Result<(), InitError> {
    let entry = entry()?;
    // SAFETY: the caller guarantees `instance` is a live VkInstance.
    let instance =
        unsafe { ash::Instance::load(entry.static_fn(), vk::Instance::from_raw(instance as u64)) };
    // SAFETY: the caller guarantees `surface` belongs to `instance` and is unused.
    unsafe { ash::khr::surface::Instance::new(entry, &instance).destroy_surface(surface, None) };
    Ok(())
}

pub(crate) fn device_name(context: &impellers::Context) -> Result<String, InitError> {
    let info = context.get_vulkan_info().map_err(InitError::Impeller)?;
    if info.vk_instance.is_null() || info.vk_physical_device.is_null() {
        return Err(InitError::Impeller("missing Vulkan device"));
    }
    let entry = entry()?;
    // SAFETY: the live context owns both Vulkan handles for the duration of the query.
    let properties = unsafe {
        let instance = ash::Instance::load(
            entry.static_fn(),
            vk::Instance::from_raw(info.vk_instance as u64),
        );
        instance.get_physical_device_properties(vk::PhysicalDevice::from_raw(
            info.vk_physical_device as u64,
        ))
    };
    let name = properties
        .device_name_as_c_str()
        .map_err(|_| InitError::Impeller("invalid Vulkan device name"))?
        .to_string_lossy()
        .into_owned();
    if matches!(
        properties.device_type,
        vk::PhysicalDeviceType::DISCRETE_GPU | vk::PhysicalDeviceType::INTEGRATED_GPU
    ) {
        Ok(name)
    } else {
        Err(InitError::UnqualifiedDevice(name))
    }
}
