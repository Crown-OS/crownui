use graphics::{CreateRenderer, GraphicsBackend, GraphicsError};
#[cfg(not(target_os = "macos"))]
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};

use crate::{ImpellerRenderer, ImpellerTextLayout, ImpellerTextSystem, target::RenderTarget};

/// The Impeller graphics backend: Impeller typography for text, Vulkan, GLES or Metal for drawing.
#[derive(Debug, Clone, Copy, Default)]
pub struct ImpellerBackend;

impl GraphicsBackend for ImpellerBackend {
    type TextLayout = ImpellerTextLayout;
    type TextSystem = ImpellerTextSystem;
    type Renderer = ImpellerRenderer;

    fn create_text_system() -> Result<ImpellerTextSystem, GraphicsError> {
        Ok(ImpellerTextSystem::new())
    }
}

#[cfg(not(target_os = "macos"))]
impl<S: HasWindowHandle + HasDisplayHandle> CreateRenderer<S> for ImpellerBackend {
    fn create_renderer(surface: &S) -> Result<ImpellerRenderer, GraphicsError> {
        ImpellerRenderer::window(RenderTarget::create(surface)?)
    }
}

#[cfg(target_os = "macos")]
impl<S: AsRef<objc2_quartz_core::CAMetalLayer>> CreateRenderer<S> for ImpellerBackend {
    fn create_renderer(surface: &S) -> Result<ImpellerRenderer, GraphicsError> {
        ImpellerRenderer::window(RenderTarget::create(surface.as_ref())?)
    }
}

#[cfg(all(test, not(target_os = "macos")))]
mod tests {
    use super::*;
    use raw_window_handle::{DisplayHandle, HandleError, WindowHandle};

    struct Detached;

    impl HasWindowHandle for Detached {
        fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
            Err(HandleError::Unavailable)
        }
    }

    impl HasDisplayHandle for Detached {
        fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
            Err(HandleError::Unavailable)
        }
    }

    #[test]
    fn detached_hosts_fail_before_loading_the_graphics_driver() {
        assert!(matches!(
            ImpellerBackend::create_renderer(&Detached),
            Err(GraphicsError::Initialization(_))
        ));
    }
}
