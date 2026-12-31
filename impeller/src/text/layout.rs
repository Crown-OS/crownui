use geometry::{Point, Size};
use graphics::{TextHit, TextLayout};
use impellers::{LineMetrics, Paragraph, TextDirection};

use crate::util::utf16::byte_index;

const ESTIMATED_PARAGRAPH_OVERHEAD_BYTES: usize = 1024;
const ESTIMATED_BYTES_PER_TEXT_BYTE: usize = 24;
const ESTIMATED_BYTES_PER_LINE: usize = 64;

/// A shaped Impeller paragraph with its metrics read once at layout time; clones share the
/// paragraph.
#[derive(Debug, Clone)]
pub struct ImpellerTextLayout {
    paragraph: Option<Paragraph>,
    size: Size,
    min_intrinsic_width: f32,
    max_intrinsic_width: f32,
    line_count: usize,
    first_baseline: f32,
    memory_bytes: usize,
}

impl ImpellerTextLayout {
    /// `width_is_layout_width` reports the paragraph width instead of the widest line, for text
    /// whose lines are positioned relative to it (centered, trailing, justified or RTL). Spaces
    /// at the end of a line count only when nothing breaks the text, so a caret can follow them.
    pub(crate) fn new(paragraph: Paragraph, text_len: usize, width_is_layout_width: bool) -> Self {
        let line_count = paragraph.get_line_count() as usize;
        let layout_width = paragraph.get_max_width();
        let width = if width_is_layout_width && layout_width.is_finite() {
            layout_width
        } else if layout_width.is_infinite() {
            paragraph.get_max_intrinsic_width()
        } else {
            widest_line(&paragraph, line_count)
        };
        Self {
            size: Size::new(width, paragraph.get_height()),
            min_intrinsic_width: paragraph.get_min_intrinsic_width(),
            max_intrinsic_width: paragraph.get_max_intrinsic_width(),
            line_count,
            first_baseline: paragraph.get_alphabetic_baseline(),
            memory_bytes: ESTIMATED_PARAGRAPH_OVERHEAD_BYTES
                + text_len * ESTIMATED_BYTES_PER_TEXT_BYTE
                + line_count * ESTIMATED_BYTES_PER_LINE,
            paragraph: Some(paragraph),
        }
    }

    /// A layout that draws nothing, for text Impeller failed to shape.
    pub(crate) fn empty() -> Self {
        Self {
            paragraph: None,
            size: Size::ZERO,
            min_intrinsic_width: 0.0,
            max_intrinsic_width: 0.0,
            line_count: 0,
            first_baseline: 0.0,
            memory_bytes: 0,
        }
    }

    /// The shaped paragraph, unless shaping failed.
    pub fn paragraph(&self) -> Option<&Paragraph> {
        self.paragraph.as_ref()
    }

    pub(crate) fn into_paragraph(self) -> Option<Paragraph> {
        self.paragraph
    }
}

fn widest_line(paragraph: &Paragraph, line_count: usize) -> f32 {
    paragraph.get_line_metrics().map_or_else(
        || paragraph.get_longest_line_width(),
        |metrics| {
            (0..line_count)
                .map(|line| metrics.get_width(line) as f32)
                .fold(0.0, f32::max)
        },
    )
}

impl TextLayout for ImpellerTextLayout {
    fn size(&self) -> Size {
        self.size
    }

    fn min_intrinsic_width(&self) -> f32 {
        self.min_intrinsic_width
    }

    fn max_intrinsic_width(&self) -> f32 {
        self.max_intrinsic_width
    }

    fn line_count(&self) -> usize {
        self.line_count
    }

    fn first_baseline(&self) -> f32 {
        self.first_baseline
    }

    fn hit_test(&self, text: &str, position: Point) -> TextHit {
        let glyph_at = |x: f32| {
            self.paragraph
                .as_ref()?
                .create_glyph_info_at_paragraph_coordinates(f64::from(x), f64::from(position.y))
        };
        let Some(glyph) = glyph_at(position.x) else {
            return TextHit {
                cluster: 0..0,
                trailing: false,
            };
        };
        let start = glyph.get_grapheme_cluster_code_unit_range_begin_utf16();
        let end = glyph.get_grapheme_cluster_code_unit_range_end_utf16();
        // A glyph knows its width but not where it stands. The point is in its right half when
        // half a width further is another glyph, or past its line's right edge.
        let half = glyph.get_grapheme_cluster_bounds().size.width / 2.0;
        let further = position.x + half;
        let line_right = self
            .paragraph
            .as_ref()
            .map_or(self.max_intrinsic_width, |paragraph| {
                line_right_edge(paragraph, position.y, start, self.max_intrinsic_width)
            });
        let right_half = further >= line_right
            || glyph_at(further).is_some_and(|next| {
                next.get_grapheme_cluster_code_unit_range_begin_utf16() != start
            });
        let left_to_right = glyph.get_text_direction() == TextDirection::LTR;
        TextHit {
            cluster: byte_index(text, start)..byte_index(text, end),
            trailing: right_half == left_to_right,
        }
    }

    fn memory_bytes(&self) -> usize {
        self.memory_bytes
    }
}

fn line_right_edge(paragraph: &Paragraph, y: f32, code_unit: usize, fallback: f32) -> f32 {
    let Some(metrics) = paragraph.get_line_metrics() else {
        return fallback;
    };
    let line_count = paragraph.get_line_count() as usize;
    if line_count == 0 {
        return fallback;
    }
    let line = (0..line_count)
        .find(|&line| {
            let start = metrics.get_code_unit_start_index_utf16(line);
            let end = metrics.get_code_unit_end_index_including_newline_utf16(line);
            code_unit >= start && code_unit < end
        })
        .unwrap_or_else(|| line_at_y(&metrics, line_count, y));
    (metrics.get_left(line) + metrics.get_width(line)) as f32
}

fn line_at_y(metrics: &LineMetrics, line_count: usize, y: f32) -> usize {
    let mut bottom = 0.0;
    for line in 0..line_count {
        bottom += metrics.get_height(line) as f32;
        if y < bottom {
            return line;
        }
    }
    line_count.saturating_sub(1)
}
