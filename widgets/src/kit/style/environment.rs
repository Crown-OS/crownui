use reactive::{Runtime, Signal};
use view::Cx;
use windowing::HostPlatform;

use super::ControlMetrics;

/// A presentation policy. Changing it leaves commands, state and window ownership intact.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ControlStyle {
    /// Follow the window host.
    #[default]
    Automatic,
    /// CrownOS pills and controls.
    Crown,
    /// General Linux desktop controls.
    Linux,
    /// Windows controls on both Intel and ARM processors.
    Windows,
    /// macOS controls on both Intel and Apple silicon.
    Mac,
    /// Material touch controls.
    Material,
    /// An application-defined set of metrics.
    Custom(ControlMetrics),
}

impl ControlStyle {
    /// Resolves automatic presentation for one host. Explicit styles take precedence.
    pub const fn resolve(self, host: HostPlatform) -> Self {
        match (self, host) {
            (Self::Automatic, HostPlatform::Crown | HostPlatform::Headless) => Self::Crown,
            (Self::Automatic, HostPlatform::Linux) => Self::Linux,
            (Self::Automatic, HostPlatform::Windows) => Self::Windows,
            (Self::Automatic, HostPlatform::Mac) => Self::Mac,
            (Self::Automatic, HostPlatform::Android) => Self::Material,
            _ => self,
        }
    }
}

/// Provides a style for this scope. Set the returned signal to update mounted controls.
pub fn provide_control_style(cx: &mut Cx, style: ControlStyle) -> Signal<ControlStyle> {
    cx.provide(style)
}

/// The host and nearest style override for one subtree. Read it inside a binding or painter.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ControlContext {
    /// The actual host, independent of style previews.
    pub host: HostPlatform,
    style: Option<Signal<ControlStyle>>,
}

impl ControlContext {
    /// The current presentation after resolving automatic selection.
    pub fn get(self, runtime: &mut Runtime) -> ControlStyle {
        self.style
            .map_or(ControlStyle::Automatic, |style| style.get(runtime))
            .resolve(self.host)
    }

    /// The current control dimensions in logical pixels.
    pub fn metrics(self, runtime: &mut Runtime) -> ControlMetrics {
        self.get(runtime).metrics(self.host)
    }
}

/// Read the window's style without creating a new override.
pub fn use_control_style(cx: &Cx) -> ControlContext {
    ControlContext {
        host: cx
            .environment::<HostPlatform>()
            .map_or_else(HostPlatform::current, |host| {
                host.with_untracked(cx, |host| *host)
            }),
        style: cx.environment(),
    }
}

impl ControlContext {
    pub(crate) fn adaptive(self) -> bool {
        self.style.is_some() || !matches!(self.host, HostPlatform::Headless | HostPlatform::Crown)
    }

    fn bind_metrics(
        self,
        cx: &mut Cx,
        node: view::NodeId,
        property: impl Fn(ControlMetrics) -> view::StyleProp + 'static,
    ) {
        if self.style.is_some() {
            cx.bind_style(node, move |runtime| property(self.metrics(runtime)));
        } else {
            cx.set_default_style(node, property(ControlStyle::Automatic.metrics(self.host)));
        }
    }

    pub(crate) fn bind_family(self, cx: &mut Cx, node: view::NodeId) {
        self.bind_metrics(cx, node, |metrics| {
            view::StyleProp::FontFamily(metrics.font_family.to_owned())
        });
    }

    pub(crate) fn bind_type(self, cx: &mut Cx, node: view::NodeId) {
        self.bind_family(cx, node);
        self.bind_metrics(cx, node, |metrics| {
            view::StyleProp::TextSize(metrics.text_size)
        });
    }

    pub(crate) fn bind_height(
        self,
        cx: &mut Cx,
        node: view::NodeId,
        height: impl Fn(ControlMetrics) -> f32 + 'static,
    ) {
        self.bind_metrics(cx, node, move |metrics| {
            view::StyleProp::Size(
                view::SizeProperty::Height,
                layouting::Dimension::Length(height(metrics).max(metrics.touch_target)),
            )
        });
    }

    pub(crate) fn bind_touch_target(self, cx: &mut Cx, node: view::NodeId) {
        self.bind_metrics(cx, node, |metrics| {
            let minimum = metrics.touch_target;
            let height = if minimum > 0.0 {
                layouting::Dimension::Length(minimum)
            } else {
                layouting::Dimension::Auto
            };
            view::StyleProp::Size(view::SizeProperty::MinHeight, height)
        });
    }
}
