use std::sync::Arc;

use winit::{
    dpi::{LogicalPosition, LogicalSize as Size},
    event_loop::ActiveEventLoop,
    window::{CursorIcon as Cursor, ImePurpose, ResizeDirection, Window},
};

use super::{Error, NativeSurface, input::Input};
use crate::{
    CursorIcon, Decorations, LayerExtent, Material, ResizeEdge, TextInputPurpose, TextInputState,
    WindowAttributes, WindowControl, WindowId,
    dpi::{LogicalSize, PhysicalSize, ScaleFactor},
};

/// One application window, owned by the UI thread.
pub struct NativeWindow {
    pub(super) input: Input,
    window: Arc<Window>,
    size: PhysicalSize,
    scale: ScaleFactor,
    #[cfg(target_os = "macos")]
    layer: super::metal::MetalLayer,
}

fn logical_size(size: PhysicalSize, scale: ScaleFactor) -> LogicalSize {
    let logical = |length| (f64::from(length) / scale.get()).round() as u32;
    LogicalSize::new(logical(size.width), logical(size.height))
}

fn factor(value: f64) -> ScaleFactor {
    ScaleFactor::from_120ths(
        (value * f64::from(ScaleFactor::DENOMINATOR))
            .round()
            .max(1.0) as u32,
    )
}

impl NativeWindow {
    pub(super) fn new(active: &ActiveEventLoop, options: WindowAttributes) -> Result<Self, Error> {
        let size = |size: LogicalSize| Size::new(size.width, size.height);
        let mut attributes = Window::default_attributes()
            .with_title(options.title)
            .with_inner_size(size(options.inner_size))
            .with_maximized(options.maximized)
            .with_decorations(options.decorations == Decorations::Server);
        if let Some(min) = options.min_size {
            attributes = attributes.with_min_inner_size(size(min));
        }
        if let Some(max) = options.max_size {
            attributes = attributes.with_max_inner_size(size(max));
        }
        #[cfg(target_os = "linux")]
        if let Some(id) = options.app_id {
            use winit::platform::x11::WindowAttributesExtX11;
            attributes = attributes.with_name(&id, &id);
        }
        let window = Arc::new(active.create_window(attributes)?);
        let mut result = Self {
            #[cfg(target_os = "macos")]
            layer: super::metal::MetalLayer::attach(&window)?,
            window,
            size: PhysicalSize::default(),
            scale: ScaleFactor::IDENTITY,
            input: Input::default(),
        };
        result.refresh();
        Ok(result)
    }

    pub(super) fn refresh(&mut self) {
        self.change_scale(self.window.scale_factor());
    }

    pub(super) fn change_scale(&mut self, factor_value: f64) {
        self.scale = factor(factor_value);
        self.resize(self.window.inner_size());
    }

    pub(super) fn resize(&mut self, size: winit::dpi::PhysicalSize<u32>) {
        self.size = PhysicalSize {
            width: size.width,
            height: size.height,
        };
        #[cfg(target_os = "macos")]
        if self.is_configured() {
            self.layer.resize(self.size, self.scale.get());
        }
    }

    pub(super) fn surface(&self) -> NativeSurface {
        NativeSurface::new(
            self.window.clone(),
            #[cfg(target_os = "macos")]
            self.layer.clone(),
        )
    }

    pub(super) fn focused(&self) -> bool {
        self.window.has_focus()
    }
}

impl WindowControl for NativeWindow {
    fn id(&self) -> WindowId {
        WindowId::from_raw(self.window.id().into())
    }
    fn logical_size(&self) -> LogicalSize {
        logical_size(self.size, self.scale)
    }
    fn inner_size(&self) -> PhysicalSize {
        self.size
    }
    fn scale_factor(&self) -> ScaleFactor {
        self.scale
    }
    fn dark_mode(&self) -> Option<bool> {
        #[cfg(target_os = "android")]
        {
            use winit::platform::android::{
                WindowExtAndroid, activity::ndk::configuration::UiModeNight,
            };
            match self.window.config().ui_mode_night() {
                UiModeNight::Yes => Some(true),
                UiModeNight::No => Some(false),
                _ => None,
            }
        }
        #[cfg(not(target_os = "android"))]
        self.window
            .theme()
            .map(|theme| theme == winit::window::Theme::Dark)
    }
    fn can_suspend(&self) -> bool {
        cfg!(target_os = "android")
    }
    fn output_size(&self) -> Option<LogicalSize> {
        let monitor = self.window.current_monitor()?;
        let size = monitor.size();
        Some(logical_size(
            PhysicalSize {
                width: size.width,
                height: size.height,
            },
            factor(monitor.scale_factor()),
        ))
    }
    fn is_configured(&self) -> bool {
        self.size.width > 0 && self.size.height > 0
    }
    fn request_redraw(&mut self) {
        self.window.request_redraw();
    }
    fn set_title(&mut self, title: &str) {
        self.window.set_title(title);
    }
    fn set_cursor(&mut self, icon: CursorIcon) {
        self.window.set_cursor(match icon {
            CursorIcon::Default => Cursor::Default,
            CursorIcon::Pointer => Cursor::Pointer,
            CursorIcon::Text => Cursor::Text,
            CursorIcon::Grab => Cursor::Grab,
            CursorIcon::Grabbing => Cursor::Grabbing,
            CursorIcon::Move => Cursor::Move,
            CursorIcon::NotAllowed => Cursor::NotAllowed,
            CursorIcon::Wait => Cursor::Wait,
            CursorIcon::Progress => Cursor::Progress,
            CursorIcon::Crosshair => Cursor::Crosshair,
            CursorIcon::EwResize => Cursor::EwResize,
            CursorIcon::NsResize => Cursor::NsResize,
            CursorIcon::NeswResize => Cursor::NeswResize,
            CursorIcon::NwseResize => Cursor::NwseResize,
            CursorIcon::ColResize => Cursor::ColResize,
            CursorIcon::RowResize => Cursor::RowResize,
        });
    }
    fn begin_move(&mut self) {
        let _ = self.window.drag_window();
    }
    fn begin_resize(&mut self, edge: ResizeEdge) {
        let _ = self.window.drag_resize_window(match edge {
            ResizeEdge::Top => ResizeDirection::North,
            ResizeEdge::Bottom => ResizeDirection::South,
            ResizeEdge::Left => ResizeDirection::West,
            ResizeEdge::Right => ResizeDirection::East,
            ResizeEdge::TopLeft => ResizeDirection::NorthWest,
            ResizeEdge::TopRight => ResizeDirection::NorthEast,
            ResizeEdge::BottomLeft => ResizeDirection::SouthWest,
            ResizeEdge::BottomRight => ResizeDirection::SouthEast,
        });
    }
    fn minimize(&mut self) {
        self.window.set_minimized(true);
    }
    fn toggle_maximize(&mut self) {
        self.window.set_maximized(!self.window.is_maximized());
    }
    fn is_floating(&self) -> bool {
        !cfg!(target_os = "android")
            && !self.window.is_maximized()
            && self.window.fullscreen().is_none()
    }
    fn set_text_input(&mut self, state: Option<TextInputState>) {
        if let Some(state) = state {
            let area = state.cursor_area;
            self.window.set_ime_purpose(match state.content_purpose {
                TextInputPurpose::Password | TextInputPurpose::Pin => ImePurpose::Password,
                TextInputPurpose::Terminal => ImePurpose::Terminal,
                _ => ImePurpose::Normal,
            });
            self.window.set_ime_cursor_area(
                LogicalPosition::new(area.origin.x, area.origin.y),
                Size::new(area.size.width, area.size.height),
            );
            self.window.set_ime_allowed(true);
        } else {
            self.window.set_ime_allowed(false);
        }
    }
    fn set_material(&mut self, _material: Option<&Material>) {}
    fn set_idle_inhibited(&mut self, _inhibited: bool) {}
    fn set_layer_height(&mut self, _height: LayerExtent) {}
    fn set_layer_exclusive_zone(&mut self, _zone: i32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fractional_density_rounds_once_at_the_platform_boundary() {
        for scale in [1., 1.25, 1.5, 2., 2.625, 3.] {
            let logical = LogicalSize::new(701, 513);
            let scale = factor(scale);
            assert_eq!(logical_size(logical.to_physical(scale), scale), logical);
        }
    }
}
