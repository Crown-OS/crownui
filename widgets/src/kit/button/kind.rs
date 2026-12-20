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
    kit::{INTER_FAMILY, Theme, icon::tinted_icon, use_theme},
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
        let radius =
            move |runtime: &mut reactive::Runtime| shape.radius(size, laid_out.get(runtime).height);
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
            StyleProp::Size(SizeProperty::Height, Dimension::Length(size.height())),
            StyleProp::Size(
                SizeProperty::MinWidth,
                Dimension::Length(if icon_only {
                    size.height()
                } else if self.min_width.is_finite() {
                    self.min_width
                } else {
                    0.0
                }),
            ),
            StyleProp::Padding(Edges::Horizontal, size.horizontal_padding(variant)),
            StyleProp::Shrink(0.0),
            StyleProp::Cursor(CursorIcon::Pointer),
            StyleProp::TextSize(size.text_size()),
            StyleProp::FontWeight(FontWeight(510)),
            StyleProp::FontFamily(INTER_FAMILY.to_owned()),
        ] {
            cx.set_default_style(node, prop);
        }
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
                theme.with(runtime, |theme| {
                    super::paint::background(
                        list,
                        bounds,
                        shape.radius(size, bounds.height),
                        variant,
                        theme,
                        disabled,
                    );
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
