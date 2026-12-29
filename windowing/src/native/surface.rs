use std::{sync::Arc, time::Duration};

#[cfg(not(target_os = "macos"))]
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::window::Window;

use super::frame_timer::FrameTimer;
use crate::{FrameTiming, FrameWaitStopper, PlatformSurface, SurfaceError, SurfaceState};

/// Keeps the presentation target alive until the render thread has released its swapchain.
pub struct NativeSurface {
    #[cfg(target_os = "macos")]
    layer: super::metal::MetalLayer,
    #[cfg(not(target_os = "macos"))]
    window: Arc<Window>,
    timer: FrameTimer,
}

impl NativeSurface {
    pub(super) fn new(
        window: Arc<Window>,
        #[cfg(target_os = "macos")] layer: super::metal::MetalLayer,
    ) -> Self {
        let refresh = window
            .current_monitor()
            .and_then(|monitor| monitor.refresh_rate_millihertz());
        Self {
            #[cfg(target_os = "macos")]
            layer,
            #[cfg(not(target_os = "macos"))]
            window,
            timer: FrameTimer::new(refresh),
        }
    }
}

#[cfg(target_os = "macos")]
impl AsRef<objc2_quartz_core::CAMetalLayer> for NativeSurface {
    fn as_ref(&self) -> &objc2_quartz_core::CAMetalLayer {
        &self.layer.0
    }
}

#[cfg(not(target_os = "macos"))]
impl HasWindowHandle for NativeSurface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        #[cfg(target_os = "windows")]
        {
            use winit::platform::windows::WindowExtWindows;
            // SAFETY: The render thread only passes the HWND to the graphics
            // driver to create a swapchain. All window operations stay on the UI thread.
            unsafe { self.window.window_handle_any_thread() }
        }
        #[cfg(not(target_os = "windows"))]
        self.window.window_handle()
    }
}

#[cfg(not(target_os = "macos"))]
impl HasDisplayHandle for NativeSurface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.window.display_handle()
    }
}

impl PlatformSurface for NativeSurface {
    fn pre_present_notify(&mut self) {
        self.timer.submitted();
    }

    fn present_failed(&mut self) {
        self.timer.cancel();
    }

    fn wait_for_frame(&mut self) -> Result<FrameTiming, SurfaceError> {
        self.timer.wait(Duration::MAX)?.ok_or(SurfaceError::Stopped)
    }

    fn wait_for_frame_within(
        &mut self,
        limit: Duration,
    ) -> Result<Option<FrameTiming>, SurfaceError> {
        self.timer.wait(limit)
    }

    fn take_frame_wait_stopper(&mut self) -> FrameWaitStopper {
        self.timer.stopper()
    }

    fn apply(&mut self, _state: &SurfaceState) {}
}
