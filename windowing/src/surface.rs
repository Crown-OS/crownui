use std::time::Duration;

use geometry::{CornerRadii, Rect};

use crate::dpi::{LogicalSize, PhysicalSize, ScaleFactor};

/// A rounded rectangle the platform material should cover, in surface-local logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialShape {
    /// Area covered.
    pub rect: Rect,
    /// Corner rounding.
    pub radii: CornerRadii,
}

/// The logical size a frame's buffer covers and the scale it is drawn at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurfaceGeometry {
    pub size: LogicalSize,
    pub scale: ScaleFactor,
}

impl SurfaceGeometry {
    pub fn physical_size(self) -> PhysicalSize {
        self.size.to_physical(self.scale)
    }
}

/// Per-frame surface state the render thread commits together with the frame's buffer,
/// so shapes and regions never lag the pixels they describe.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SurfaceState {
    /// The buffer's geometry when it changed; `None` keeps the previous one. It goes out with
    /// the first buffer drawn for it, so a resize never shows the old buffer stretched.
    pub geometry: Option<SurfaceGeometry>,
    /// Areas that changed since the previous frame; empty means the whole surface.
    pub damage: Vec<Rect>,
    /// Replaces the platform material; `Material::default()` turns every effect off.
    pub material: Option<crate::Material>,
    /// Shapes the platform material (blur) covers; `None` keeps the previous shapes.
    pub material_shapes: Option<Vec<MaterialShape>>,
    /// Areas that accept input; `None` keeps the previous region.
    pub input_region: Option<Vec<Rect>>,
    /// Areas drawn fully opaque, letting the compositor skip what is behind them.
    pub opaque_region: Option<Vec<Rect>>,
    /// Replaces a layer surface's keyboard focus behavior; `None` keeps the current one.
    pub keyboard: Option<crate::KeyboardInteractivity>,
}

/// When a frame callback fired, as reported by the platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameTiming {
    /// Platform timestamp of the callback, if it reports one.
    pub callback_time: Option<Duration>,
    /// When the latest presented frame turned into light, on the platform's presentation
    /// clock (`CLOCK_MONOTONIC` on CrownOS).
    pub presented_at: Option<Duration>,
    /// The display's refresh interval at that presentation, when it has a fixed one.
    pub refresh: Option<Duration>,
    /// Whether the wait blocked until the callback fired, rather than finding it fired already:
    /// only then did the frame start in step with the display.
    pub waited: bool,
}

/// Why a surface operation failed.
#[derive(Debug, thiserror::Error)]
pub enum SurfaceError {
    /// The connection to the platform broke.
    #[error("surface connection lost: {0}")]
    Disconnected(String),
    /// A [`FrameWaitStopper`] ended the wait; the surface waits for no more frames.
    #[error("the frame wait was stopped")]
    Stopped,
}

/// Ends a render thread's frame waits from another thread: the wait in progress and every later
/// one return [`SurfaceError::Stopped`].
pub type FrameWaitStopper = Box<dyn FnOnce() + Send>;

/// A window surface handed to the render thread.
pub trait PlatformSurface: Send + 'static {
    /// Call right before presenting so [`wait_for_frame`](Self::wait_for_frame) returns when the
    /// platform wants the next frame.
    fn pre_present_notify(&mut self);

    /// Call when the frame announced by [`pre_present_notify`](Self::pre_present_notify) was not
    /// presented, so the next [`wait_for_frame`](Self::wait_for_frame) does not wait for it.
    fn present_failed(&mut self) {}

    /// Blocks until the requested frame callback fires; returns at once when none is pending.
    fn wait_for_frame(&mut self) -> Result<FrameTiming, SurfaceError>;

    /// Like [`wait_for_frame`](Self::wait_for_frame), but gives up after `limit` with `None`; the
    /// callback stays pending. Platforms whose waits never block keep the default.
    fn wait_for_frame_within(
        &mut self,
        _limit: Duration,
    ) -> Result<Option<FrameTiming>, SurfaceError> {
        self.wait_for_frame().map(Some)
    }

    /// Handles what the platform has sent without blocking, for frames that do not wait for
    /// the display.
    fn poll_frame(&mut self) -> Result<FrameTiming, SurfaceError> {
        Ok(FrameTiming::default())
    }

    /// Queues `state` to be committed with the next presented frame.
    fn apply(&mut self, state: &SurfaceState);

    /// Hands out the stopper for this surface's frame waits, taken before the surface moves to
    /// its render thread. Only the first call gets a working one. Platforms whose waits never
    /// block keep the default, which does nothing.
    fn take_frame_wait_stopper(&mut self) -> FrameWaitStopper {
        Box::new(|| {})
    }
}
