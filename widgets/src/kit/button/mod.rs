mod kind;
mod options;
mod paint;
mod shape;
mod skin;

pub use kind::ButtonKind;
pub use options::ButtonOptions;
pub use shape::ButtonShape;
pub use skin::{ButtonSize, ButtonVariant};

use std::time::Duration;

use motion::{CubicBezier, Curve, TimingCurve};
use view::{Element, IntoProp, Styled};

/// A pill button showing `label`; attach behavior with `.on_click(..)` and shape it with
/// [`ButtonOptions`]. The fill follows the theme.
pub fn button(label: impl IntoProp<String>) -> Element<ButtonKind> {
    Element::new(ButtonKind {
        label: label.into_prop(),
        variant: ButtonVariant::default(),
        size: ButtonSize::default(),
        shape: ButtonShape::default(),
        icon: None,
        min_width: 0.0,
    })
    .active(|style| style.scale(0.97))
    .transition(Curve::Timing(TimingCurve {
        duration: Duration::from_millis(160),
        easing: CubicBezier::new(0.25, 0.46, 0.45, 0.94),
        repeats: false,
    }))
}

/// A square, icon-only button; `label` is not drawn but names the button for assistive technology.
pub fn icon_button(body: &'static str, label: impl IntoProp<String>) -> Element<ButtonKind> {
    button(label)
        .leading_icon(body)
        .control_size(ButtonSize::Icon)
}
