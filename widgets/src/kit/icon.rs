pub use blinc_icons::icons;
use geometry::Color;
use view::{Cx, Element, IntoProp, Kind, NodeId, Styled};

use super::theme::{Theme, use_theme};
use crate::{
    glyph::Glyph,
    svg::{SvgKind, mount_picture, tinted_glyph},
    util::themed::themed,
};

const DEFAULT_SIZE: f32 = 16.0;
const DEFAULT_STROKE_WIDTH: f32 = 2.0;

/// The kind behind [`icon`]: a stroked Lucide glyph painted in a theme color.
pub struct IconKind {
    glyph: Glyph,
    color: Box<dyn Fn(&Theme) -> Color>,
}

impl Kind for IconKind {
    const NAME: &'static str = "kit_icon";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let theme = use_theme(cx);
        let picture = self.glyph.picture(cx);
        mount_picture(
            cx,
            node,
            picture,
            Some(themed(theme, self.color).into_prop()),
        );
    }
}

/// A Lucide glyph tinted by a caller-driven color, for widgets whose icon color is their own state.
pub(crate) fn tinted_icon(
    body: &'static str,
    stroke_width: f32,
    tint: impl IntoProp<Color>,
) -> Element<SvgKind> {
    let glyph = Glyph { body, stroke_width };
    tinted_glyph(glyph, tint).size(DEFAULT_SIZE)
}

/// A Lucide glyph from [`icons`] in the theme's icon color, 16px; resize with `.size(..)`.
pub fn icon(body: &'static str) -> Element<IconKind> {
    icon_colored(body, DEFAULT_STROKE_WIDTH, |theme| theme.text.icon)
}

/// A Lucide glyph in the theme's muted icon color.
pub fn icon_muted(body: &'static str) -> Element<IconKind> {
    icon_colored(body, DEFAULT_STROKE_WIDTH, |theme| theme.text.icon_muted)
}

/// A Lucide glyph with an explicit `stroke_width` (in the 24-unit view box), colored by `color`.
pub fn icon_colored(
    body: &'static str,
    stroke_width: f32,
    color: impl Fn(&Theme) -> Color + 'static,
) -> Element<IconKind> {
    Element::new(IconKind {
        glyph: Glyph { body, stroke_width },
        color: Box::new(color),
    })
    .size(DEFAULT_SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bundled_icon_set_is_available() {
        assert!(icons::CHECK.contains("<path"));
    }
}
