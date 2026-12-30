use geometry::{Color, CornerRadii, Vector};
use graphics::{FontWeight, TextAlign};
use layouting::{Align, Dimension, Display, FlexDirection, GridTrack, Justify, Overflow, Position};
use windowing::{CursorIcon, Material};

use crate::style::{NodeStyle, Shadow, TextOverrides, Visual};

/// Which part of a node a style change invalidates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StyleImpact {
    /// Layout must be recomputed.
    pub layout: bool,
    /// The node must be repainted or recomposited.
    pub visual: bool,
    /// Text must be reshaped (in this subtree).
    pub text: bool,
}

/// Edges a box-model property applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edges {
    /// All four.
    All,
    /// Left and right.
    Horizontal,
    /// Top and bottom.
    Vertical,
    /// Top only.
    Top,
    /// Right only.
    Right,
    /// Bottom only.
    Bottom,
    /// Left only.
    Left,
}

/// Corners a radius applies to, like Tailwind's `rounded-t`, `rounded-tl` …
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Corners {
    All,
    Top,
    Right,
    Bottom,
    Left,
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

/// Axis of a size property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum SizeProperty {
    Width,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
}

/// One style assignment; modifiers, variants and bindings all produce these.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub enum StyleProp {
    Padding(Edges, f32),
    Margin(Edges, f32),
    Size(SizeProperty, Dimension),
    AspectRatio(f32),
    Display(Display),
    Position(Position),
    Inset(Edges, f32),
    Gap(Option<f32>, Option<f32>),
    FlexDirection(FlexDirection),
    FlexWrap(bool),
    Grow(f32),
    Shrink(f32),
    Basis(Dimension),
    AlignItems(Align),
    AlignSelf(Align),
    /// Keep content width in a column unless a parent or `align_self` says otherwise.
    FitCross,
    Justify(Justify),
    GridColumns(Vec<GridTrack>),
    ColumnSpan(u16),
    RowSpan(u16),
    Overflow(Overflow),
    Background(Option<Color>),
    BorderWidth(f32),
    BorderColor(Color),
    Ring(Option<(f32, Color)>),
    Radius(Corners, f32),
    Shadow(Option<Shadow>),
    Opacity(f32),
    Translate(Vector),
    Scale(f32),
    ScaleX(f32),
    ScaleY(f32),
    Rotate(f32),
    RotateX(f32),
    RotateY(f32),
    Perspective(f32),
    Origin(Vector),
    BackdropBlur(f32),
    Hidden(bool),
    ZIndex(i16),
    TopLayer(bool),
    WillChangeTransform(bool),
    ContentOffset(Vector),
    FontFamily(String),
    TextSize(f32),
    FontWeight(FontWeight),
    Italic(bool),
    TextColor(Color),
    TextBlur(f32),
    LineHeight(f32),
    Tracking(f32),
    TextAlign(TextAlign),
    LineClamp(Option<u32>),
    Truncate(bool),
    Cursor(CursorIcon),
    Material(Option<Material>),
    PointerEvents(crate::PointerEvents),
}

fn apply_edges(insets: &mut geometry::Insets, edges: Edges, value: f32) {
    let targets = [
        &mut insets.top,
        &mut insets.right,
        &mut insets.bottom,
        &mut insets.left,
    ];
    set_parts(edges.mask(), targets, value);
}

fn apply_corners(radii: &mut CornerRadii, corners: Corners, value: f32) {
    let targets = [
        &mut radii.top_left,
        &mut radii.top_right,
        &mut radii.bottom_right,
        &mut radii.bottom_left,
    ];
    set_parts(corners.mask(), targets, value);
}

fn set_parts(mask: u32, parts: [&mut f32; 4], value: f32) {
    for (index, target) in parts.into_iter().enumerate() {
        if mask & (1 << index) != 0 {
            *target = value;
        }
    }
}

impl Edges {
    fn mask(self) -> u32 {
        match self {
            Self::All => 0b1111,
            Self::Horizontal => 0b1010,
            Self::Vertical => 0b0101,
            Self::Top => 1,
            Self::Right => 2,
            Self::Bottom => 4,
            Self::Left => 8,
        }
    }
}

impl Corners {
    fn mask(self) -> u32 {
        match self {
            Self::All => 0b1111,
            Self::Top => 0b0011,
            Self::Right => 0b0110,
            Self::Bottom => 0b1100,
            Self::Left => 0b1001,
            Self::TopLeft => 1,
            Self::TopRight => 2,
            Self::BottomRight => 4,
            Self::BottomLeft => 8,
        }
    }
}

impl StyleProp {
    // Four bits per edge or corner group and two for the gap axes.
    pub(crate) fn parts(&self) -> u32 {
        match self {
            Self::Padding(edges, _) => edges.mask(),
            Self::Margin(edges, _) => edges.mask() << 4,
            Self::Inset(edges, _) => edges.mask() << 8,
            Self::Radius(corners, _) => corners.mask() << 12,
            Self::Gap(x, y) => (u32::from(x.is_some()) << 16) | (u32::from(y.is_some()) << 17),
            _ => 0,
        }
    }

    pub(crate) fn uncovered(&self, explicit: u32, mut apply: impl FnMut(&Self)) {
        let parts = self.parts();
        if parts & explicit == 0 {
            apply(self);
            return;
        }
        let mut try_part = |part: Self| {
            if part.parts() & parts & !explicit != 0 {
                apply(&part);
            }
        };
        match *self {
            Self::Radius(_, radius) => {
                for corner in [
                    Corners::TopLeft,
                    Corners::TopRight,
                    Corners::BottomRight,
                    Corners::BottomLeft,
                ] {
                    try_part(Self::Radius(corner, radius));
                }
            }
            Self::Gap(x, y) => {
                try_part(Self::Gap(x, None));
                try_part(Self::Gap(None, y));
            }
            _ => {
                for side in [Edges::Top, Edges::Right, Edges::Bottom, Edges::Left] {
                    match *self {
                        Self::Padding(_, value) => try_part(Self::Padding(side, value)),
                        Self::Margin(_, value) => try_part(Self::Margin(side, value)),
                        Self::Inset(_, value) => try_part(Self::Inset(side, value)),
                        _ => {}
                    }
                }
            }
        }
    }

    pub(crate) fn replaces(&self, default: &Self) -> bool {
        match (self, default) {
            (Self::Size(size, _), Self::Size(other, _)) => size == other,
            _ if default.parts() != 0 => self.parts() & default.parts() == default.parts(),
            _ => std::mem::discriminant(self) == std::mem::discriminant(default),
        }
    }

    /// Whether this property may appear in a state variant (`hover`, `dark` …).
    pub fn is_visual(&self) -> bool {
        self.impact()
            == StyleImpact {
                layout: false,
                visual: true,
                text: false,
            }
    }

    /// What applying this property invalidates.
    pub fn impact(&self) -> StyleImpact {
        let layout = StyleImpact {
            layout: true,
            visual: false,
            text: false,
        };
        let visual = StyleImpact {
            layout: false,
            visual: true,
            text: false,
        };
        let text = StyleImpact {
            layout: true,
            visual: true,
            text: true,
        };
        match self {
            Self::Padding(..)
            | Self::Margin(..)
            | Self::Size(..)
            | Self::AspectRatio(_)
            | Self::Display(_)
            | Self::Position(_)
            | Self::Inset(..)
            | Self::Gap(..)
            | Self::FlexDirection(_)
            | Self::FlexWrap(_)
            | Self::Grow(_)
            | Self::Shrink(_)
            | Self::Basis(_)
            | Self::AlignItems(_)
            | Self::AlignSelf(_)
            | Self::FitCross
            | Self::Justify(_)
            | Self::GridColumns(_)
            | Self::ColumnSpan(_)
            | Self::RowSpan(_) => layout,
            Self::Overflow(_) => StyleImpact {
                layout: true,
                visual: true,
                text: false,
            },
            Self::FontFamily(_)
            | Self::TextSize(_)
            | Self::FontWeight(_)
            | Self::Italic(_)
            | Self::TextColor(_)
            | Self::TextBlur(_)
            | Self::LineHeight(_)
            | Self::Tracking(_)
            | Self::TextAlign(_)
            | Self::LineClamp(_)
            | Self::Truncate(_) => text,
            Self::Background(_)
            | Self::BorderWidth(_)
            | Self::BorderColor(_)
            | Self::Ring(_)
            | Self::Radius(..)
            | Self::Shadow(_)
            | Self::Opacity(_)
            | Self::Translate(_)
            | Self::Scale(_)
            | Self::ScaleX(_)
            | Self::ScaleY(_)
            | Self::Rotate(_)
            | Self::RotateX(_)
            | Self::RotateY(_)
            | Self::Perspective(_)
            | Self::Origin(_)
            | Self::BackdropBlur(_)
            | Self::Hidden(_)
            | Self::ZIndex(_)
            | Self::TopLayer(_)
            | Self::WillChangeTransform(_)
            | Self::ContentOffset(_)
            | Self::Cursor(_)
            | Self::Material(_)
            | Self::PointerEvents(_) => visual,
        }
    }

    /// Writes this property into `style`.
    pub fn apply(&self, style: &mut NodeStyle) {
        if self.apply_visual(&mut style.visual) || self.apply_text(&mut style.text) {
            return;
        }
        let layout = &mut style.layout;
        match self {
            Self::Padding(edges, value) => apply_edges(&mut layout.padding, *edges, *value),
            Self::Margin(edges, value) => apply_edges(&mut layout.margin, *edges, *value),
            Self::Size(property, dimension) => match property {
                SizeProperty::Width => layout.width = *dimension,
                SizeProperty::Height => layout.height = *dimension,
                SizeProperty::MinWidth => layout.min_width = *dimension,
                SizeProperty::MinHeight => layout.min_height = *dimension,
                SizeProperty::MaxWidth => layout.max_width = *dimension,
                SizeProperty::MaxHeight => layout.max_height = *dimension,
            },
            Self::AspectRatio(ratio) => layout.aspect_ratio = Some(*ratio),
            Self::Display(display) => layout.display = *display,
            Self::Position(position) => layout.position = *position,
            Self::Inset(edges, value) => {
                for (index, slot) in layout.inset.iter_mut().enumerate() {
                    if edges.mask() & (1 << index) != 0 {
                        *slot = Dimension::Length(*value);
                    }
                }
            }
            Self::Gap(column, row) => {
                if let Some(column) = column {
                    layout.gap.0 = *column;
                }
                if let Some(row) = row {
                    layout.gap.1 = *row;
                }
            }
            Self::FlexDirection(direction) => layout.flex_direction = *direction,
            Self::FlexWrap(wrap) => layout.flex_wrap = *wrap,
            Self::Grow(grow) => layout.flex_grow = *grow,
            Self::Shrink(shrink) => layout.flex_shrink = *shrink,
            Self::Basis(basis) => layout.flex_basis = *basis,
            Self::AlignItems(align) => layout.align_items = Some(*align),
            Self::AlignSelf(align) => layout.align_self = Some(*align),
            Self::FitCross => layout.fit_cross = true,
            Self::Justify(justify) => layout.justify_content = Some(*justify),
            Self::GridColumns(tracks) => {
                layout.display = Display::Grid;
                layout.grid_columns.clone_from(tracks);
            }
            Self::ColumnSpan(span) => layout.column_span = *span,
            Self::RowSpan(span) => layout.row_span = *span,
            Self::Overflow(overflow) => {
                layout.overflow = *overflow;
                style.visual.clip = *overflow != Overflow::Visible;
            }
            Self::Cursor(cursor) => style.cursor = Some(*cursor),
            Self::Material(material) => style.material = *material,
            Self::PointerEvents(events) => style.pointer_events = Some(*events),
            Self::Background(_)
            | Self::BorderWidth(_)
            | Self::BorderColor(_)
            | Self::Ring(_)
            | Self::Radius(..)
            | Self::Shadow(_)
            | Self::Opacity(_)
            | Self::Translate(_)
            | Self::Scale(_)
            | Self::ScaleX(_)
            | Self::ScaleY(_)
            | Self::Rotate(_)
            | Self::RotateX(_)
            | Self::RotateY(_)
            | Self::Perspective(_)
            | Self::Origin(_)
            | Self::BackdropBlur(_)
            | Self::Hidden(_)
            | Self::ZIndex(_)
            | Self::TopLayer(_)
            | Self::WillChangeTransform(_)
            | Self::ContentOffset(_)
            | Self::FontFamily(_)
            | Self::TextSize(_)
            | Self::FontWeight(_)
            | Self::Italic(_)
            | Self::TextColor(_)
            | Self::TextBlur(_)
            | Self::LineHeight(_)
            | Self::Tracking(_)
            | Self::TextAlign(_)
            | Self::LineClamp(_)
            | Self::Truncate(_) => {}
        }
    }

    /// Writes a paint or composite property into `visual`; false for any other property.
    pub fn apply_visual(&self, visual: &mut Visual) -> bool {
        match self {
            Self::Background(color) => visual.background = *color,
            Self::BorderWidth(width) => visual.border_width = *width,
            Self::BorderColor(color) => visual.border_color = *color,
            Self::Ring(ring) => visual.ring = *ring,
            Self::Radius(corners, value) => apply_corners(&mut visual.radii, *corners, *value),
            Self::Shadow(shadow) => visual.shadow = *shadow,
            Self::Opacity(opacity) => visual.opacity = opacity.clamp(0.0, 1.0),
            Self::Translate(offset) => visual.translate = *offset,
            Self::Scale(scale) => visual.scale = Vector::new(*scale, *scale),
            Self::ScaleX(scale) => visual.scale.x = *scale,
            Self::ScaleY(scale) => visual.scale.y = *scale,
            Self::Rotate(degrees) => visual.rotate = *degrees,
            Self::RotateX(degrees) => visual.rotate_x = *degrees,
            Self::RotateY(degrees) => visual.rotate_y = *degrees,
            Self::Perspective(distance) => visual.perspective = distance.max(0.0),
            Self::Origin(origin) => visual.origin = *origin,
            Self::BackdropBlur(radius) => visual.backdrop_blur = radius.max(0.0),
            Self::Hidden(hidden) => visual.hidden = *hidden,
            Self::ZIndex(z) => visual.z_index = *z,
            Self::TopLayer(top_layer) => visual.top_layer = *top_layer,
            Self::WillChangeTransform(will_change) => visual.will_change_transform = *will_change,
            Self::ContentOffset(offset) => visual.content_offset = *offset,
            _ => return false,
        }
        true
    }

    /// Writes a text property into `text`; false for any other property.
    pub fn apply_text(&self, text: &mut TextOverrides) -> bool {
        match self {
            Self::FontFamily(family) => text.font_family = Some(family.clone()),
            Self::TextSize(size) => text.font_size = Some(*size),
            Self::FontWeight(weight) => text.font_weight = Some(*weight),
            Self::Italic(italic) => text.italic = Some(*italic),
            Self::TextColor(color) => text.color = Some(*color),
            Self::TextBlur(radius) => text.blur = Some(*radius),
            Self::LineHeight(height) => text.line_height = Some(*height),
            Self::Tracking(spacing) => text.letter_spacing = Some(*spacing),
            Self::TextAlign(align) => text.align = Some(*align),
            Self::LineClamp(lines) => text.max_lines = *lines,
            Self::Truncate(truncate) => {
                text.ellipsis = Some(*truncate);
                if *truncate {
                    text.max_lines = Some(1);
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_defaults_are_equivalent_to_applying_explicit_modifiers_last() {
        let defaults = [
            StyleProp::Padding(Edges::All, 11.0),
            StyleProp::Margin(Edges::Vertical, 13.0),
            StyleProp::Inset(Edges::Horizontal, 15.0),
            StyleProp::Radius(Corners::Right, 17.0),
            StyleProp::Gap(Some(19.0), Some(23.0)),
        ];
        let overrides = [
            StyleProp::Padding(Edges::Left, 3.0),
            StyleProp::Margin(Edges::Top, 4.0),
            StyleProp::Inset(Edges::Right, 5.0),
            StyleProp::Radius(Corners::Bottom, 6.0),
            StyleProp::Gap(None, Some(7.0)),
        ];
        for combination in 0..1 << overrides.len() {
            let mut explicit = 0;
            let mut expected = NodeStyle::default();
            let mut actual = NodeStyle::default();
            for prop in &defaults {
                prop.apply(&mut expected);
            }
            for (index, prop) in overrides.iter().enumerate() {
                if combination & (1 << index) != 0 {
                    prop.apply(&mut expected);
                    prop.apply(&mut actual);
                    explicit |= prop.parts();
                }
            }
            for prop in &defaults {
                prop.uncovered(explicit, |part| part.apply(&mut actual));
            }
            assert_eq!(actual, expected, "combination {combination}");
        }
    }

    #[test]
    fn a_text_blur_reaches_the_resolved_style_and_its_cache_key() {
        let mut text = TextOverrides::default();
        assert!(StyleProp::TextBlur(2.0).apply_text(&mut text));
        let blurred = text.resolve(false);
        assert_eq!(blurred.blur, Some(2.0));
        assert_ne!(
            blurred.shaping_key(),
            TextOverrides::default().resolve(false).shaping_key()
        );
    }
}
