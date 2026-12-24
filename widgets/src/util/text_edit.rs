use std::ops::Range;

use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

/// The last cluster boundary of `text` at or before `index`.
fn boundary_at_or_before(text: &str, index: usize) -> usize {
    let index = text.floor_char_boundary(index);
    let mut cursor = GraphemeCursor::new(index, text.len(), true);
    match cursor.is_boundary(text, 0) {
        Ok(false) => cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0),
        _ => index,
    }
}

/// The first cluster boundary of `text` at or after `index`.
fn boundary_at_or_after(text: &str, index: usize) -> usize {
    let index = text.ceil_char_boundary(index);
    let mut cursor = GraphemeCursor::new(index, text.len(), true);
    match cursor.is_boundary(text, 0) {
        Ok(false) => cursor
            .next_boundary(text, 0)
            .ok()
            .flatten()
            .unwrap_or(text.len()),
        _ => index,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Selection {
    pub(crate) anchor: usize,
    pub(crate) caret: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    PreviousGrapheme,
    NextGrapheme,
    PreviousWord,
    NextWord,
    Start,
    End,
}

impl Motion {
    pub(crate) fn target(self, text: &str, from: usize) -> usize {
        match self {
            Self::PreviousGrapheme => text[..from]
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(start, _)| start),
            Self::NextGrapheme => text[from..]
                .graphemes(true)
                .next()
                .map_or(from, |grapheme| from + grapheme.len()),
            Self::PreviousWord => text[..from]
                .unicode_word_indices()
                .next_back()
                .map_or(0, |(start, _)| boundary_at_or_before(text, start)),
            Self::NextWord => text[from..]
                .unicode_word_indices()
                .next()
                .map_or(text.len(), |(start, word)| {
                    boundary_at_or_after(text, from + start + word.len())
                }),
            Self::Start => 0,
            Self::End => text.len(),
        }
    }

    const fn collapses_selection(self) -> bool {
        matches!(self, Self::PreviousGrapheme | Self::NextGrapheme)
    }

    const fn is_backward(self) -> bool {
        matches!(
            self,
            Self::PreviousGrapheme | Self::PreviousWord | Self::Start
        )
    }
}

impl Selection {
    pub(crate) const fn at(index: usize) -> Self {
        Self {
            anchor: index,
            caret: index,
        }
    }

    pub(crate) fn range(self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    pub(crate) const fn is_collapsed(self) -> bool {
        self.anchor == self.caret
    }

    pub(crate) fn all(text: &str) -> Self {
        Self {
            anchor: 0,
            caret: text.len(),
        }
    }

    pub(crate) fn clamped(self, text: &str) -> Self {
        Self {
            anchor: boundary_at_or_before(text, self.anchor),
            caret: boundary_at_or_before(text, self.caret),
        }
    }

    pub(crate) fn after(self, text: &str, motion: Motion, extend: bool) -> Self {
        if extend {
            return Self {
                caret: motion.target(text, self.caret),
                ..self
            };
        }
        let range = self.range();
        match (self.is_collapsed(), motion.collapses_selection()) {
            (false, true) if motion.is_backward() => Self::at(range.start),
            (false, true) => Self::at(range.end),
            _ => Self::at(motion.target(text, self.caret)),
        }
    }

    pub(crate) fn surrounding(self, text: &str, before: usize, after: usize) -> Self {
        let range = self.range();
        let start = (0..=range.start.saturating_sub(before))
            .rev()
            .find(|index| text.is_char_boundary(*index))
            .unwrap_or(0);
        let end = ((range.end + after).min(text.len())..=text.len())
            .find(|index| text.is_char_boundary(*index))
            .unwrap_or(text.len());
        Self {
            anchor: start,
            caret: end,
        }
    }

    pub(crate) fn replace(self, text: &mut String, inserted: &str) -> Option<Self> {
        let range = self.range();
        if range.is_empty() && inserted.is_empty() {
            return None;
        }
        let caret = range.start + inserted.len();
        text.replace_range(range, inserted);
        Some(Self::at(boundary_at_or_after(text, caret)))
    }

    pub(crate) fn delete(self, text: &mut String, motion: Motion) -> Option<Self> {
        let reach = if self.is_collapsed() {
            Self {
                anchor: self.caret,
                caret: motion.target(text, self.caret),
            }
        } else {
            self
        };
        reach.replace(text, "")
    }
}

pub(crate) fn boundary_at_fraction(text: &str, fraction: f32) -> usize {
    let graphemes = text.graphemes(true).count();
    let target = (fraction.clamp(0.0, 1.0) * graphemes as f32).round() as usize;
    text.grapheme_indices(true)
        .nth(target)
        .map_or(text.len(), |(start, _)| start)
}

pub(crate) fn word_range_at(text: &str, index: usize) -> Range<usize> {
    let mut segments = text.split_word_bound_indices().map(|(start, word)| {
        boundary_at_or_before(text, start)..boundary_at_or_after(text, start + word.len())
    });
    segments
        .clone()
        .find(|segment| index < segment.end)
        .or_else(|| segments.next_back())
        .unwrap_or(0..0)
}

pub(crate) fn single_line(text: &str) -> String {
    text.chars()
        .filter(|character| !character.is_control())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DECOMPOSED_E_ACUTE: &str = "e\u{0301}";

    #[test]
    fn grapheme_motions_never_split_a_cluster() {
        let text = format!("a{DECOMPOSED_E_ACUTE}b");
        assert_eq!(
            Motion::NextGrapheme.target(&text, 1),
            1 + DECOMPOSED_E_ACUTE.len()
        );
        assert_eq!(
            Motion::PreviousGrapheme.target(&text, 1 + DECOMPOSED_E_ACUTE.len()),
            1
        );
        assert_eq!(Motion::PreviousGrapheme.target(&text, 0), 0);
        assert_eq!(Motion::NextGrapheme.target(&text, text.len()), text.len());
    }

    #[test]
    fn word_motions_land_on_word_edges() {
        let text = "one two  three";
        assert_eq!(Motion::NextWord.target(text, 0), 3);
        assert_eq!(Motion::NextWord.target(text, 3), 7);
        assert_eq!(Motion::NextWord.target(text, 14), 14);
        assert_eq!(Motion::PreviousWord.target(text, 14), 9);
        assert_eq!(Motion::PreviousWord.target(text, 9), 4);
        assert_eq!(Motion::PreviousWord.target(text, 1), 0);
    }

    #[test]
    fn arrows_collapse_a_selection_and_shift_extends_it() {
        let text = "hello";
        let selected = Selection {
            anchor: 1,
            caret: 4,
        };
        assert_eq!(
            selected.after(text, Motion::PreviousGrapheme, false),
            Selection::at(1)
        );
        assert_eq!(
            selected.after(text, Motion::NextGrapheme, false),
            Selection::at(4)
        );
        assert_eq!(
            selected.after(text, Motion::NextGrapheme, true),
            Selection {
                anchor: 1,
                caret: 5
            }
        );
        assert_eq!(selected.after(text, Motion::Start, false), Selection::at(0));
    }

    #[test]
    fn replacing_swaps_the_selection_for_the_inserted_text() {
        let mut text = String::from("hello world");
        let caret = Selection {
            anchor: 6,
            caret: 11,
        }
        .replace(&mut text, "there");
        assert_eq!(text, "hello there");
        assert_eq!(caret, Some(Selection::at(11)));
        assert_eq!(Selection::at(3).replace(&mut text, ""), None);
    }

    #[test]
    fn deleting_removes_the_selection_or_one_step() {
        let mut text = String::from("hello world");
        assert_eq!(
            Selection::at(11).delete(&mut text, Motion::PreviousWord),
            Some(Selection::at(6))
        );
        assert_eq!(text, "hello ");
        assert_eq!(
            Selection {
                anchor: 0,
                caret: 2
            }
            .delete(&mut text, Motion::NextGrapheme),
            Some(Selection::at(0))
        );
        assert_eq!(text, "llo ");
        assert_eq!(
            Selection::at(0).delete(&mut text, Motion::PreviousGrapheme),
            None
        );
    }

    #[test]
    fn surrounding_bytes_widen_to_character_boundaries() {
        let text = "aéb";
        assert_eq!(
            Selection::at(3).surrounding(text, 1, 0),
            Selection {
                anchor: 1,
                caret: 3
            }
        );
        assert_eq!(
            Selection::at(1).surrounding(text, 0, 1),
            Selection {
                anchor: 1,
                caret: 3
            }
        );
    }

    #[test]
    fn a_stale_selection_is_clamped_onto_the_text() {
        let text = "héllo";
        let stale = Selection {
            anchor: 2,
            caret: 99,
        };
        assert_eq!(
            stale.clamped(text),
            Selection {
                anchor: 1,
                caret: text.len()
            }
        );
    }

    #[test]
    fn a_fraction_picks_the_nearest_grapheme_boundary() {
        assert_eq!(boundary_at_fraction("abcd", 0.0), 0);
        assert_eq!(boundary_at_fraction("abcd", 0.5), 2);
        assert_eq!(boundary_at_fraction("abcd", 2.0), 4);
        assert_eq!(boundary_at_fraction("", 0.5), 0);
    }

    #[test]
    fn a_double_click_selects_the_word_under_it() {
        assert_eq!(word_range_at("one two", 5), 4..7);
        assert_eq!(word_range_at("one two", 7), 4..7);
        assert_eq!(word_range_at("", 0), 0..0);
    }

    #[test]
    fn pasted_line_breaks_are_dropped() {
        assert_eq!(single_line("a\nb\tc"), "abc");
    }

    #[test]
    fn word_keys_never_split_a_thai_cluster() {
        let text = "\u{E19}\u{E49}\u{E33}";
        assert_eq!(Motion::NextWord.target(text, 0), text.len());
        assert_eq!(Motion::PreviousWord.target(text, text.len()), 0);
        assert_eq!(word_range_at(text, 0), 0..text.len());
    }

    #[test]
    fn an_inserted_combining_mark_leaves_the_caret_after_its_cluster() {
        let mut text = String::from("ex");
        let next = Selection::at(1).replace(&mut text, "\u{301}");
        assert_eq!(next, Some(Selection::at(text.len() - 1)));
        let mut flag = String::from("\u{1F1F3}");
        let next = Selection::at(0).replace(&mut flag, "\u{1F1EE}");
        assert_eq!(next, Some(Selection::at(flag.len())));
    }

    const PIECES: [&str; 14] = [
        "a",
        " ",
        ".",
        "e\u{301}",
        "\u{301}",
        "\u{200D}",
        "\u{1F468}\u{200D}\u{1F469}",
        "\u{1F1EE}",
        "\u{1F3FD}",
        "\u{915}\u{94D}\u{937}\u{93F}",
        "\u{1161}",
        "\u{E01}\u{E33}",
        "\u{5E9}\u{5DC}",
        "\u{4F60}\u{597D}",
    ];
    const MOTIONS: [Motion; 6] = [
        Motion::PreviousGrapheme,
        Motion::NextGrapheme,
        Motion::PreviousWord,
        Motion::NextWord,
        Motion::Start,
        Motion::End,
    ];
    const EDITS: usize = 20_000;
    const LONGEST: usize = 120;

    struct Random(u64);

    impl Random {
        fn below(&mut self, bound: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % bound as u64) as usize
        }

        fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
            choices[self.below(choices.len())]
        }
    }

    fn between_clusters(text: &str, index: usize) -> bool {
        index == text.len() || text.grapheme_indices(true).any(|(start, _)| start == index)
    }

    #[test]
    fn random_edits_keep_the_caret_between_clusters() {
        let mut random = Random(0x9E37_79B9_7F4A_7C15);
        let (mut text, mut selection) = (String::new(), Selection::at(0));
        for _ in 0..EDITS {
            let before = (text.clone(), selection);
            let edited = match random.below(5) {
                0 if text.len() < LONGEST => selection.replace(&mut text, random.pick(&PIECES)),
                1 => selection.delete(&mut text, random.pick(&MOTIONS)),
                2 => Some(selection.after(&text, random.pick(&MOTIONS), random.below(2) == 0)),
                3 => selection
                    .surrounding(&text, random.below(9), random.below(9))
                    .replace(&mut text, ""),
                _ => {
                    let word = word_range_at(&text, selection.caret);
                    Some(Selection {
                        anchor: word.start,
                        caret: word.end,
                    })
                }
            };
            selection = edited.unwrap_or(selection);
            assert!(
                between_clusters(&text, selection.anchor)
                    && between_clusters(&text, selection.caret),
                "{before:?} became {text:?} {selection:?}"
            );
        }
    }
}
