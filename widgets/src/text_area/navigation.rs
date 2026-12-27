//! Caret movement between the logical lines of a text.

use std::ops::Range;

use unicode_segmentation::UnicodeSegmentation;

/// The bytes of the line holding `at`, without its line break.
pub(super) fn line_at(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(0, |index| index + 1);
    let end = text[at..].find('\n').map_or(text.len(), |index| at + index);
    start..end
}

/// Moves `lines` down (negative is up) from `at`, aiming for the `goal` grapheme column.
/// Returns the new index and the column to aim for next. Moving past the first or last line
/// goes to the start or end of the text.
pub(super) fn vertical(text: &str, at: usize, lines: isize, goal: Option<usize>) -> (usize, usize) {
    let current = line_at(text, at);
    let column = goal.unwrap_or_else(|| text[current.start..at].graphemes(true).count());
    let row = text[..at].matches('\n').count();
    let Some(target) = row.checked_add_signed(lines) else {
        return (0, column);
    };
    let mut start = 0;
    for (index, line) in text.split('\n').enumerate() {
        if index == target {
            let offset = line
                .grapheme_indices(true)
                .nth(column)
                .map_or(line.len(), |(offset, _)| offset);
            return (start + offset, column);
        }
        start += line.len() + 1;
    }
    (text.len(), column)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_motion_keeps_the_goal_column_across_short_lines() {
        let text = "abcd\ne\nfghi";
        let (short, goal) = vertical(text, 3, 1, None);
        assert_eq!((short, goal), (6, 3));
        assert_eq!(vertical(text, short, 1, Some(goal)), (10, 3));
    }

    #[test]
    fn vertical_motion_counts_clusters_and_stops_at_the_ends() {
        let text = "e\u{301}x\nab";
        assert_eq!(vertical(text, 3, 1, None), (6, 1));
        assert_eq!(vertical(text, 3, -1, None).0, 0);
        assert_eq!(vertical(text, 6, 1, None).0, text.len());
    }

    #[test]
    fn a_line_excludes_its_break() {
        assert_eq!(line_at("ab\ncd", 2), 0..2);
        assert_eq!(line_at("ab\ncd", 3), 3..5);
    }
}
