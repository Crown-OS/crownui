use std::borrow::Cow;

use graphics::{GraphicsError, TextStyle, TextSystem};
use impellers::{Paragraph, ParagraphBuilder, ParagraphStyle, TypographyContext};

use super::{layout::ImpellerTextLayout, style::paragraph_style};

/// Shapes text with one Impeller typography context (creating it scans the system fonts, so
/// keep a single instance per UI thread).
#[derive(Debug, Default)]
pub struct ImpellerTextSystem {
    typography: TypographyContext,
}

impl ImpellerTextSystem {
    /// Creates the typography context with the system fonts.
    pub fn new() -> Self {
        Self::default()
    }

    fn build(&self, text: &str, style: &ParagraphStyle, width: f32) -> Option<Paragraph> {
        let mut builder = ParagraphBuilder::new(&self.typography)?;
        builder.push_style(style).add_text(text);
        builder.build(width)
    }

    fn shape(
        &self,
        text: &str,
        style: &TextStyle,
        max_width: Option<f32>,
    ) -> Option<ImpellerTextLayout> {
        let converted = paragraph_style(style);
        let width = max_width
            .filter(|width| width.is_finite())
            .map_or(f32::INFINITY, |width| width.max(0.0));
        let paragraph = self.build(text, &converted, width)?;
        let width_is_layout_width = style.places_lines_by_width();
        let paragraph = if width_is_layout_width && !width.is_finite() {
            let fitted_width = paragraph.get_max_intrinsic_width().ceil();
            if fitted_width < width {
                self.build(text, &converted, fitted_width)?
            } else {
                paragraph
            }
        } else {
            paragraph
        };
        Some(ImpellerTextLayout::new(
            paragraph,
            text.len(),
            width_is_layout_width,
        ))
    }
}

impl TextSystem for ImpellerTextSystem {
    type Layout = ImpellerTextLayout;

    fn register_font(&mut self, bytes: Vec<u8>, alias: Option<&str>) -> Result<(), GraphicsError> {
        self.typography
            .register_font(Cow::Owned(bytes), alias)
            .map_err(|message| GraphicsError::Font(message.to_owned()))
    }

    fn layout(
        &mut self,
        text: &str,
        style: &TextStyle,
        max_width: Option<f32>,
    ) -> ImpellerTextLayout {
        self.shape(text, style, max_width).unwrap_or_else(|| {
            tracing::warn!(text_len = text.len(), "Impeller failed to shape text");
            ImpellerTextLayout::empty()
        })
    }
}

#[cfg(test)]
mod tests {
    use anyhow::Context;
    use geometry::Point;
    use graphics::{TextAlign, TextLayout};

    use super::*;

    const GREETING: &str = "Hello CrownUI";

    fn body_style() -> TextStyle {
        TextStyle {
            font_size: 17.0,
            ..TextStyle::default()
        }
    }

    #[test]
    fn text_metrics_are_sane_and_wrapping_and_truncation_work() {
        let mut text = ImpellerTextSystem::new();

        let single_line = text.layout(GREETING, &body_style(), None);
        let size = single_line.size();
        assert_eq!(single_line.line_count(), 1);
        assert!(
            size.width > 17.0 && size.width < 400.0,
            "width {}",
            size.width
        );
        assert!(
            size.height >= 17.0 && size.height < 60.0,
            "height {}",
            size.height
        );
        assert!((single_line.max_intrinsic_width() - size.width).abs() < 1.0);
        assert!(single_line.min_intrinsic_width() <= single_line.max_intrinsic_width());
        assert!(single_line.first_baseline() > 0.0 && single_line.first_baseline() < size.height);
        assert!(single_line.memory_bytes() > GREETING.len());

        let wrapped = text.layout(GREETING, &body_style(), Some(40.0));
        assert!(
            wrapped.line_count() > 1,
            "wrapped into {} lines",
            wrapped.line_count()
        );
        assert!(wrapped.size().height > size.height);

        let truncated_style = TextStyle {
            max_lines: Some(1),
            ellipsis: true,
            ..body_style()
        };
        let truncated = text.layout(GREETING, &truncated_style, Some(60.0));
        assert_eq!(truncated.line_count(), 1);
        assert!(truncated.size().width <= 60.0);
        assert!((truncated.size().height - size.height).abs() < 1.0);
    }

    #[test]
    fn a_point_hits_the_nearest_edge_between_characters() -> anyhow::Result<()> {
        const ROUNDING_TOLERANCE: f32 = 1.0;
        let mut text = ImpellerTextSystem::new();
        for sample in ["illicit WWW", "192.168.1.1"] {
            let layout = text.layout(sample, &body_style(), None);
            let paragraph = layout.paragraph().context("expected a shaped paragraph")?;
            // Kerning depends on adjacent glyphs. A prefix can have a different final advance.
            let mut advance = 0.0;
            let mut edges = vec![advance];
            for index in 0..sample.len() {
                let glyph = paragraph
                    .create_glyph_info_at_code_unit_index_utf16(index)
                    .with_context(|| format!("missing glyph at {index} in {sample:?}"))?;
                advance += glyph.get_grapheme_cluster_bounds().size.width;
                edges.push(advance);
            }
            assert!((advance - layout.max_intrinsic_width()).abs() < ROUNDING_TOLERANCE);
            for x in 0..layout.size().width as usize {
                let x = x as f32;
                let caret = layout.hit_test(sample, Point::new(x, 5.0)).caret();
                let nearest = edges
                    .iter()
                    .map(|edge| (edge - x).abs())
                    .fold(f32::MAX, f32::min);
                assert!(
                    (edges[caret] - x).abs() <= nearest + ROUNDING_TOLERANCE,
                    "{sample:?} at {x}: caret {caret}"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn finite_width_aligned_and_rtl_text_hits_nearest_edge() -> anyhow::Result<()> {
        const ROUNDING_TOLERANCE: f32 = 1.5;
        let mut text = ImpellerTextSystem::new();
        for align in [TextAlign::Center, TextAlign::End] {
            let style = TextStyle {
                align,
                ..body_style()
            };
            let sample = "abc";
            let layout = text.layout(sample, &style, Some(200.0));
            let paragraph = layout.paragraph().context("expected a shaped paragraph")?;
            let metrics = paragraph
                .get_line_metrics()
                .context("expected line metrics")?;
            let left = metrics.get_left(0) as f32;
            let mut advance = left;
            let mut edges = vec![advance];
            for index in 0..sample.len() {
                let glyph = paragraph
                    .create_glyph_info_at_code_unit_index_utf16(index)
                    .with_context(|| format!("missing glyph at {index}"))?;
                advance += glyph.get_grapheme_cluster_bounds().size.width;
                edges.push(advance);
            }
            // Clicking inside the left half of the first glyph must return caret 0.
            let first_width = edges[1] - edges[0];
            assert_eq!(
                layout
                    .hit_test(sample, Point::new(left + first_width * 0.25, 5.0))
                    .caret(),
                0,
                "{align:?}: left-half of first glyph"
            );
            for x in 0..200usize {
                let x = x as f32;
                let caret = layout.hit_test(sample, Point::new(x, 5.0)).caret();
                let nearest = edges
                    .iter()
                    .map(|edge| (edge - x).abs())
                    .fold(f32::MAX, f32::min);
                assert!(
                    (edges[caret] - x).abs() <= nearest + ROUNDING_TOLERANCE,
                    "{align:?} at {x}: caret {caret} edges={edges:?}"
                );
            }
        }

        // Shorter second line in a multiline paragraph also uses its own right edge.
        let multiline = "abcdefgh\nab";
        let layout = text.layout(multiline, &body_style(), Some(200.0));
        let paragraph = layout.paragraph().context("expected a shaped paragraph")?;
        let metrics = paragraph
            .get_line_metrics()
            .context("expected line metrics")?;
        let line1_y = metrics.get_height(0) as f32 + metrics.get_height(1) as f32 * 0.5;
        let line1_right = (metrics.get_left(1) + metrics.get_width(1)) as f32;
        assert_eq!(
            layout
                .hit_test(multiline, Point::new(line1_right - 1.0, line1_y))
                .caret(),
            multiline.len()
        );

        // Pure RTL aligned to the right edge at explicit width keeps caret 0 on the rightmost side.
        let rtl_sample = "أهلا";
        let rtl_style = TextStyle {
            rtl: true,
            ..body_style()
        };
        let rtl_layout = text.layout(rtl_sample, &rtl_style, Some(200.0));
        let rtl_paragraph = rtl_layout
            .paragraph()
            .context("expected a shaped paragraph")?;
        let rtl_metrics = rtl_paragraph
            .get_line_metrics()
            .context("expected line metrics")?;
        let rtl_left = rtl_metrics.get_left(0) as f32;
        let rtl_right = rtl_left + rtl_metrics.get_width(0) as f32;
        let first_char_width = rtl_paragraph
            .create_glyph_info_at_code_unit_index_utf16(0)
            .context("expected first RTL glyph")?
            .get_grapheme_cluster_bounds()
            .size
            .width;
        let last_char_width = rtl_paragraph
            .create_glyph_info_at_paragraph_coordinates(f64::from(rtl_left + 0.1), 5.0)
            .context("expected leftmost RTL glyph")?
            .get_grapheme_cluster_bounds()
            .size
            .width;
        assert!(
            rtl_left > 80.0,
            "expected RTL line on right edge, left={rtl_left}"
        );
        assert_eq!(
            rtl_layout
                .hit_test(
                    rtl_sample,
                    Point::new(rtl_right - first_char_width * 0.25, 5.0)
                )
                .caret(),
            0
        );
        assert_eq!(
            rtl_layout
                .hit_test(
                    rtl_sample,
                    Point::new(rtl_right - first_char_width * 0.75, 5.0)
                )
                .caret(),
            'أ'.len_utf8()
        );
        assert_eq!(
            rtl_layout
                .hit_test(
                    rtl_sample,
                    Point::new(rtl_left + last_char_width * 0.25, 5.0)
                )
                .caret(),
            rtl_sample.len()
        );
        assert_eq!(
            rtl_layout
                .hit_test(rtl_sample, Point::new(rtl_left - 1.0, 5.0))
                .caret(),
            rtl_sample.len()
        );
        Ok(())
    }

    #[test]
    fn unbroken_text_is_as_wide_as_its_trailing_spaces() {
        let mut text = ImpellerTextSystem::new();
        let mut width = |sample: &str| text.layout(sample, &body_style(), None).size().width;
        assert!(width("one ") > width("one"));
        assert!((width("one ") + width("two") - width("one two")).abs() < 1.0);
    }

    #[test]
    fn styles_change_shaping() {
        let mut text = ImpellerTextSystem::new();
        let regular = text.layout(GREETING, &body_style(), None).size();
        let bold_style = TextStyle {
            font_weight: graphics::FontWeight::BOLD,
            ..body_style()
        };
        assert!(text.layout(GREETING, &bold_style, None).size().width > regular.width);
        let tall_style = TextStyle {
            line_height: Some(2.0),
            ..body_style()
        };
        assert!((text.layout(GREETING, &tall_style, None).size().height - 34.0).abs() < 1.0);
        let centered_style = TextStyle {
            align: TextAlign::Center,
            ..body_style()
        };
        let centered = text.layout(GREETING, &centered_style, None).size();
        assert!(
            (centered.width - regular.width.ceil()).abs() < 1.0,
            "centered {centered:?}"
        );
        assert!(
            text.register_font(b"not a font".to_vec(), Some("Broken"))
                .is_err()
        );
    }

    #[test]
    fn centered_trailing_and_justified_text_preserve_explicit_width() -> anyhow::Result<()> {
        let mut text = ImpellerTextSystem::new();
        let sample = "abcdefgh\nabc";
        let natural = text.layout(sample, &body_style(), None);
        let natural_width = natural.max_intrinsic_width();
        assert!(
            natural_width < 150.0,
            "expected narrow sample, got {natural_width}"
        );

        for align in [TextAlign::Center, TextAlign::End, TextAlign::Justify] {
            let style = TextStyle {
                align,
                ..body_style()
            };
            let layout = text.layout(sample, &style, Some(200.0));
            let paragraph = layout.paragraph().context("expected shaped paragraph")?;
            assert!(
                (paragraph.get_max_width() - 200.0).abs() < 0.5,
                "{align:?}: max_width {}",
                paragraph.get_max_width()
            );
            assert!(
                (layout.size().width - 200.0).abs() < 0.5,
                "{align:?}: size.width {}",
                layout.size().width
            );
            let metrics = paragraph
                .get_line_metrics()
                .context("expected line metrics")?;
            let line0_left = metrics.get_left(0) as f32;
            let line0_width = metrics.get_width(0) as f32;
            let line1_left = metrics.get_left(1) as f32;
            let line1_width = metrics.get_width(1) as f32;
            match align {
                TextAlign::Center => {
                    assert!(line0_left > 20.0, "centered line 0 left {line0_left}");
                    assert!(
                        (line0_left + line0_width / 2.0 - 100.0).abs() < 2.0,
                        "line 0 center: left={line0_left}, width={line0_width}"
                    );
                    assert!(
                        (line1_left + line1_width / 2.0 - 100.0).abs() < 2.0,
                        "line 1 center: left={line1_left}, width={line1_width}"
                    );
                }
                TextAlign::End => {
                    assert!(line0_left > 40.0, "trailing line 0 left {line0_left}");
                    assert!(
                        (line0_left + line0_width - 200.0).abs() < 2.0,
                        "line 0 right edge: left={line0_left}, width={line0_width}"
                    );
                    assert!(
                        (line1_left + line1_width - 200.0).abs() < 2.0,
                        "line 1 right edge: left={line1_left}, width={line1_width}"
                    );
                }
                TextAlign::Justify | TextAlign::Start => {}
            }
        }

        // Controls: LTR Start keeps intrinsic width, None shrinks to fit, narrow wraps.
        let start_wide = text.layout(sample, &body_style(), Some(200.0));
        assert!(start_wide.size().width < 150.0);
        let centered_natural = text.layout(
            sample,
            &TextStyle {
                align: TextAlign::Center,
                ..body_style()
            },
            None,
        );
        assert!(
            (centered_natural.size().width - natural_width.ceil()).abs() < 1.0,
            "natural centered width {}",
            centered_natural.size().width
        );
        let centered_narrow = text.layout(
            sample,
            &TextStyle {
                align: TextAlign::Center,
                ..body_style()
            },
            Some(40.0),
        );
        assert!(centered_narrow.line_count() > 2);
        assert!(
            (centered_narrow.size().width - 40.0).abs() < 0.5,
            "narrow wrapped width {}",
            centered_narrow.size().width
        );
        Ok(())
    }

    #[test]
    fn rtl_and_mixed_direction_text_preserve_explicit_width() -> anyhow::Result<()> {
        let mut text = ImpellerTextSystem::new();
        for sample in ["abcdefgh\nabc", "مرحبا بكم\nأهلا", "مرحبا hello\nabc"] {
            let natural = text
                .layout(sample, &body_style(), None)
                .max_intrinsic_width();
            assert!(natural < 160.0, "{sample:?}: natural {natural}");

            let rtl_start = TextStyle {
                rtl: true,
                align: TextAlign::Start,
                ..body_style()
            };
            let layout = text.layout(sample, &rtl_start, Some(200.0));
            let paragraph = layout.paragraph().context("expected shaped paragraph")?;
            assert!(
                (paragraph.get_max_width() - 200.0).abs() < 0.5,
                "{sample:?}: max_width {}",
                paragraph.get_max_width()
            );
            assert!(
                (layout.size().width - 200.0).abs() < 0.5,
                "{sample:?}: size.width {}",
                layout.size().width
            );
            let metrics = paragraph
                .get_line_metrics()
                .context("expected line metrics")?;
            let line0_left = metrics.get_left(0) as f32;
            let line0_width = metrics.get_width(0) as f32;
            assert!(
                line0_left > 20.0,
                "{sample:?} RTL start line 0 left {line0_left}"
            );
            assert!(
                (line0_left + line0_width - 200.0).abs() < 2.0,
                "{sample:?} RTL start right edge: left={line0_left}, width={line0_width}"
            );

            let rtl_end = TextStyle {
                rtl: true,
                align: TextAlign::End,
                ..body_style()
            };
            let end_layout = text.layout(sample, &rtl_end, Some(200.0));
            let end_paragraph = end_layout
                .paragraph()
                .context("expected shaped paragraph")?;
            assert!((end_paragraph.get_max_width() - 200.0).abs() < 0.5);
            assert!((end_layout.size().width - 200.0).abs() < 0.5);
            let end_metrics = end_paragraph
                .get_line_metrics()
                .context("expected line metrics")?;
            assert!(
                (end_metrics.get_left(0) as f32) < 2.0,
                "{sample:?} RTL end left {}",
                end_metrics.get_left(0)
            );

            let rtl_center = TextStyle {
                rtl: true,
                align: TextAlign::Center,
                ..body_style()
            };
            let center_layout = text.layout(sample, &rtl_center, Some(200.0));
            let center_paragraph = center_layout
                .paragraph()
                .context("expected shaped paragraph")?;
            let center_metrics = center_paragraph
                .get_line_metrics()
                .context("expected line metrics")?;
            let c_left = center_metrics.get_left(0) as f32;
            let c_width = center_metrics.get_width(0) as f32;
            assert!(
                (c_left + c_width / 2.0 - 100.0).abs() < 2.0,
                "{sample:?} RTL center: left={c_left}, width={c_width}"
            );

            let rtl_natural = text.layout(sample, &rtl_start, None);
            assert!(
                rtl_natural.size().width < 160.0,
                "{sample:?} natural RTL width {}",
                rtl_natural.size().width
            );
        }
        Ok(())
    }
}
