use std::time::Duration;

use geometry::{Point, Vector};

use crate::Modifiers;

/// Scroll amount; positive `y` scrolls content down, positive `x` right.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum WheelDelta {
    /// Precise scrolling in logical pixels (touchpads).
    Pixels(Vector),
    /// Notched wheels, in lines.
    Lines(Vector),
}

/// What produced a scroll gesture, from `wl_pointer.axis_source`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum WheelSource {
    /// A mouse wheel or another notched device.
    #[default]
    Wheel,
    /// A touchpad two-finger scroll.
    Finger,
    /// A continuous device that is neither a wheel nor a touchpad.
    Continuous,
}

/// A wheel or touchpad scroll, like the DOM's `WheelEvent`.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct WheelEvent {
    /// How far to scroll.
    pub delta: WheelDelta,
    /// Pointer position in logical pixels.
    pub position: Point,
    /// Modifiers held at the time.
    pub modifiers: Modifiers,
    /// What produced the gesture.
    pub source: WheelSource,
    /// The gesture ended (the fingers lifted); no more deltas arrive until the next gesture.
    pub stop: bool,
    /// When the event happened, for velocity tracking.
    pub timestamp: Duration,
}

impl WheelDelta {
    /// The delta in logical pixels, given the height of one line.
    pub fn to_pixels(self, line_height: f32) -> Vector {
        match self {
            Self::Pixels(pixels) => pixels,
            Self::Lines(lines) => lines * line_height,
        }
    }
}
