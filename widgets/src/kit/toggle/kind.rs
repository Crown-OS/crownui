use geometry::{BLACK, CornerRadii, Insets, Point, Rect, Vector};
use layouting::{Align, FlexDirection};
use reactive::Signal;
use semantics::Role;
use view::{Cx, IntoProp, Kind, Listener, NodeId, Prop, Shadow, StyleProp, Styled, View, bind};
use windowing::CursorIcon;

use super::metrics::{
    CAPTION_GAP, KNOB_GLOW_ALPHA, KNOB_GLOW_RADIUS, KNOB_RIM_ALPHA, KNOB_RIM_WIDTH,
};
use crate::{
    canvas::canvas,
    kit::{ControlContext, ControlStyle, GradientStops, Theme, use_control_style, use_theme},
    stack::vstack,
    text::text,
    util::{color::scale_alpha, themed::themed},
};

/// The kind behind [`toggle`](super::toggle).
pub struct ToggleKind {
    pub(super) on: Signal<bool>,
    pub(super) caption: Option<Prop<String>>,
}

impl ToggleKind {
    pub(crate) fn plain(on: Signal<bool>) -> Self {
        Self { on, caption: None }
    }
}

fn gradient_layer(
    theme: Signal<Theme>,
    pick: impl Fn(&Theme) -> GradientStops + 'static,
    opacity: impl IntoProp<f32>,
) -> impl View {
    canvas(move |runtime, bounds, list| {
        let stops = theme.with(runtime, &pick);
        list.fill(
            Rect::new(Point::ZERO, bounds),
            CornerRadii::uniform(bounds.height / 2.0),
            stops.vertical(0.0, bounds.height),
        );
    })
    .absolute()
    .inset(0.0)
    .opacity(opacity)
}

fn knob(on: Signal<bool>, theme: Signal<Theme>, style: ControlContext) -> impl View {
    let height = move |runtime: &mut reactive::Runtime| {
        let metrics = style.metrics(runtime);
        metrics.track_height - 2.0 * metrics.thumb_padding
    };
    let width = move |runtime: &mut reactive::Runtime| {
        if style.get(runtime) == ControlStyle::Crown {
            28.0
        } else {
            height(runtime)
        }
    };
    let rim = canvas(move |runtime, bounds, list| {
        let half = KNOB_RIM_WIDTH / 2.0;
        list.stroke(
            Rect::new(Point::ZERO, bounds).inset(Insets::uniform(half)),
            CornerRadii::uniform(bounds.height / 2.0 - half),
            KNOB_RIM_WIDTH,
            scale_alpha(theme.with(runtime, Theme::knob_rim), KNOB_RIM_ALPHA),
        );
    })
    .absolute()
    .inset(0.0);
    vstack(rim)
        .absolute()
        .left(bind(move |runtime| style.metrics(runtime).thumb_padding))
        .top(bind(move |runtime| style.metrics(runtime).thumb_padding))
        .w(bind(width))
        .h(bind(height))
        .rounded(bind(move |runtime| height(runtime) / 2.0))
        .bg(themed(theme, |theme| theme.control.knob))
        .shadow(Shadow::new(
            scale_alpha(BLACK, KNOB_GLOW_ALPHA),
            KNOB_GLOW_RADIUS,
            Vector::ZERO,
        ))
        .translate(bind(move |runtime| {
            let metrics = style.metrics(runtime);
            let travel = metrics.track_width - width(runtime) - 2.0 * metrics.thumb_padding;
            Vector::new(if on.get(runtime) { travel } else { 0.0 }, 0.0)
        }))
}

impl Kind for ToggleKind {
    const NAME: &'static str = "kit_toggle";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let on = self.on;

        let style = use_control_style(cx);
        style.bind_type(cx, node);
        style.bind_touch_target(cx, node);
        cx.set_role(node, Role::Switch);
        for prop in [
            StyleProp::FlexDirection(FlexDirection::Row),
            StyleProp::AlignItems(Align::Center),
            StyleProp::AlignSelf(Align::Start),
            StyleProp::Shrink(0.0),
            StyleProp::Cursor(CursorIcon::Pointer),
        ] {
            cx.set_default_style(node, prop);
        }
        cx.add_listener(
            node,
            Listener::Click(Box::new(move |cx, _| {
                on.update(cx, |value| *value = !*value)
            })),
        );
        cx.bind_checked(node, move |runtime| on.get(runtime));

        let accent_opacity = bind(move |runtime| if on.get(runtime) { 1.0 } else { 0.0 });
        let track = vstack((
            gradient_layer(theme, |theme| theme.toggle_off, 1.0),
            gradient_layer(theme, |theme| theme.accent, accent_opacity),
            knob(on, theme, style),
        ))
        .relative()
        .w(bind(move |runtime| style.metrics(runtime).track_width))
        .h(bind(move |runtime| style.metrics(runtime).track_height))
        .shrink(0.0)
        .rounded(bind(move |runtime| {
            style.metrics(runtime).track_height / 2.0
        }));
        let track = cx.build(track);

        let mut children = vec![track];
        if let Some(caption) = self.caption {
            children.push(
                cx.build(
                    text(caption)
                        .ml(CAPTION_GAP)
                        .text_color(themed(theme, |theme| theme.text.body)),
                ),
            );
        }
        cx.adopt_children(node, children);
    }
}
