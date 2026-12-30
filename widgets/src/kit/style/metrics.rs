use windowing::HostPlatform;

use super::ControlStyle;
use crate::kit::{INTER_FAMILY, TEXT_SIZE};

/// Logical control dimensions. Copy a built-in profile and replace the fields your app needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlMetrics {
    /// Preferred typeface, subject to the text backend's fallback policy.
    pub font_family: &'static str,
    /// Body text size.
    pub text_size: f32,
    /// Height of a standard action.
    pub button_height: f32,
    /// Height of a compact action or an icon button.
    pub small_height: f32,
    /// Editor and selection trigger height.
    pub field_height: f32,
    /// Corner radius for buttons and fields. None keeps each control's own shape.
    pub radius: Option<f32>,
    /// Minimum height of an interactive touch target. Zero leaves desktop sizing intact.
    pub touch_target: f32,
    /// Switch track width.
    pub track_width: f32,
    /// Switch track height.
    pub track_height: f32,
    /// Padding on each side of a circular switch thumb.
    pub thumb_padding: f32,
    /// Space between a setting and the card edges.
    pub row_inset: f32,
}

impl ControlStyle {
    /// Returns the profile that this style selects on the supplied host.
    pub const fn metrics(self, host: HostPlatform) -> ControlMetrics {
        let desktop = ControlMetrics {
            font_family: INTER_FAMILY,
            text_size: TEXT_SIZE,
            button_height: 40.0,
            small_height: 32.0,
            field_height: 34.0,
            radius: None,
            touch_target: 0.0,
            track_width: 48.0,
            track_height: 24.0,
            thumb_padding: 2.0,
            row_inset: 18.0,
        };
        match self.resolve(host) {
            Self::Crown | Self::Automatic => desktop,
            Self::Linux => ControlMetrics {
                font_family: "Sans",
                button_height: 36.0,
                radius: Some(8.0),
                track_width: 44.0,
                row_inset: 16.0,
                ..desktop
            },
            Self::Windows => ControlMetrics {
                font_family: "Segoe UI",
                button_height: 32.0,
                small_height: 28.0,
                field_height: 32.0,
                radius: Some(4.0),
                track_width: 40.0,
                track_height: 20.0,
                thumb_padding: 4.0,
                row_inset: 16.0,
                ..desktop
            },
            Self::Mac => ControlMetrics {
                font_family: ".AppleSystemUIFont",
                text_size: 13.0,
                button_height: 28.0,
                small_height: 24.0,
                field_height: 28.0,
                radius: Some(6.0),
                track_width: 38.0,
                track_height: 22.0,
                row_inset: 12.0,
                ..desktop
            },
            Self::Material => ControlMetrics {
                font_family: "Roboto",
                text_size: 16.0,
                button_height: 48.0,
                small_height: 48.0,
                field_height: 56.0,
                radius: Some(8.0),
                touch_target: 48.0,
                track_width: 52.0,
                track_height: 32.0,
                thumb_padding: 4.0,
                row_inset: 16.0,
            },
            Self::Custom(metrics) => metrics,
        }
    }
}
