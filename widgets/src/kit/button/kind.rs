use graphics::FontWeight;
use layouting::{Align, Dimension, FlexDirection, Justify};
use reactive::Signal;
use semantics::Role;
use view::{Cx, Edges, Kind, NodeId, Prop, SizeProperty, StyleProp, Styled, bind};
use windowing::CursorIcon;

use super::{
    shape::ButtonShape,
    skin::{ButtonSize, ButtonVariant, ICON_STROKE, Skin},
};
use crate::{
    canvas::canvas,
    kit::{ControlMetrics, ControlStyle, Theme, icon::tinted_icon, use_control_style, use_theme},
    stack::{hstack, vstack},
    text::text,
    util::{interaction::Interaction, themed::themed},
};

/// The kind behind [`button`](super::button).
pub struct ButtonKind {
    pub(super) label: Prop<String>,
    pub(super) variant: ButtonVariant,
    pub(super) size: ButtonSize,
    pub(super) shape: ButtonShape,
    pub(super) icon: Option<&'static str>,
    pub(super) min_width: f32,
}

impl ButtonKind {
    fn icon_only(&self) -> bool {
        self.size == ButtonSize::Icon && self.icon.is_some()
    }
}

fn skin_of(
    theme: Signal<Theme>,
    disabled: Signal<bool>,
    variant: ButtonVariant,
) -> impl Fn(&mut reactive::Runtime) -> Skin {
    move |runtime| {
        let is_disabled = disabled.get(runtime);
        theme.with(runtime, |theme| Skin::resolve(variant, theme, is_disabled))
    }
}

impl Kind for ButtonKind {
    const NAME: &'static str = "kit_button";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let disabled = cx.observe_disabled(node);
        let interaction = Interaction::track(cx, node);
        let (variant, size, shape) = (self.variant, self.size, self.shape);
        let laid_out = cx.observe_size(node);
        let style = use_control_style(cx);
        let height = move |metrics: ControlMetrics| match size {
            ButtonSize::Medium => metrics.button_height,
            ButtonSize::Small | ButtonSize::Icon => metrics.small_height,
        };
        let corner =
            move |runtime: &mut reactive::Runtime, height| match (shape, style.get(runtime)) {
                (ButtonShape::Pill, _) | (_, ControlStyle::Material) => height / 2.0,
                _ => style
                    .metrics(runtime)
                    .radius
                    .unwrap_or_else(|| shape.radius(size, height)),
            };
        let radius = move |runtime: &mut reactive::Runtime| {
            let height = laid_out.get(runtime).height;
            corner(runtime, height)
        };
        let icon_only = self.icon_only();

        cx.set_role(node, Role::Button);
        for prop in [
            StyleProp::FlexDirection(FlexDirection::Row),
            StyleProp::AlignItems(Align::Center),
            StyleProp::Justify(Justify::Center),
            if self.min_width.is_infinite() {
                StyleProp::AlignSelf(Align::Stretch)
            } else {
                StyleProp::FitCross
            },
            StyleProp::Position(layouting::Position::Relative),
            StyleProp::Padding(Edges::Horizontal, size.horizontal_padding(variant)),
            StyleProp::Shrink(0.0),
            StyleProp::Cursor(CursorIcon::Pointer),
            StyleProp::FontWeight(FontWeight(510)),
        ] {
            cx.set_default_style(node, prop);
        }
        style.bind_height(cx, node, height);
        cx.bind_style(node, move |runtime| {
            let metrics = style.metrics(runtime);
            let minimum = if icon_only {
                height(metrics)
            } else if self.min_width.is_finite() {
                self.min_width
            } else {
                0.0
            };
            StyleProp::Size(
                SizeProperty::MinWidth,
                Dimension::Length(minimum.max(metrics.touch_target)),
            )
        });
        cx.bind_style(node, move |runtime| {
            StyleProp::FontFamily(style.metrics(runtime).font_family.to_owned())
        });
        cx.bind_style(node, move |runtime| {
            StyleProp::TextSize(
                style.metrics(runtime).text_size + size.text_size() - crate::kit::TEXT_SIZE,
            )
        });
        cx.bind_style(node, move |runtime| {
            StyleProp::Radius(view::Corners::All, radius(runtime))
        });
        cx.bind_style(node, {
            let skin = skin_of(theme, disabled, variant);
            move |runtime| StyleProp::TextColor(skin(runtime).content)
        });

        let backdrop = (variant == ButtonVariant::Secondary).then(|| {
            vstack(())
                .absolute()
                .inset(0.0)
                .rounded(bind(radius))
                .backdrop_blur(bind(move |runtime| {
                    if !disabled.get(runtime) && theme.with(runtime, |theme| theme.mode.is_dark()) {
                        4.0
                    } else {
                        0.0
                    }
                }))
        });
        let fill = (variant != ButtonVariant::Ghost).then(|| {
            canvas(move |runtime, bounds, list| {
                let disabled = disabled.get(runtime);
                let radius = corner(runtime, bounds.height);
                theme.with(runtime, |theme| {
                    super::paint::background(list, bounds, radius, variant, theme, disabled);
                });
            })
            .absolute()
            .inset(0.0)
        });

        let wash = vstack(())
            .absolute()
            .inset(0.0)
            .rounded(bind(radius))
            .bg(themed(theme, move |theme| variant.wash(theme)))
            .opacity(bind(move |runtime| {
                if !disabled.get(runtime)
                    && (interaction.is_pressed(runtime) || interaction.is_hovered(runtime))
                {
                    1.0
                } else {
                    0.0
                }
            }));

        let glyph = self.icon.map(|body| {
            let skin = skin_of(theme, disabled, variant);
            tinted_icon(
                body,
                ICON_STROKE,
                bind(move |runtime| skin(runtime).content),
            )
            .size(size.icon_size())
        });
        let has_glyph = glyph.is_some();
        let label = text(self.label);
        let label = if icon_only {
            label.absolute().opacity(0.0)
        } else {
            label.ml(if has_glyph { size.icon_gap() } else { 0.0 })
        };
        let content = hstack((glyph, label)).items_center();

        cx.set_children(node, (backdrop, fill, wash, content));
    }
}
