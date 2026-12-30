//! What each line of a text area draws, derived from the value, selection and composition.

use std::ops::Range;

use crate::util::text_edit::Selection;

/// Uncommitted input-method text, shown in place of the selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Preedit {
    pub(super) text: String,
    /// Byte offset of the input method's cursor inside `text`; `None` hides the caret.
    pub(super) cursor: Option<usize>,
}

/// Runs drawn per line: before the mark, two marked runs and after the mark.
pub(super) const RUNS: usize = 4;

/// One logical line split into the runs it draws.
///
/// While composing, the marked runs are the preedit before and after its cursor. Otherwise they
/// are the selected text and a space standing for a selected line break.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct LineView {
    pub(super) runs: [String; RUNS],
    /// The run the caret is drawn after: 0 or 1.
    pub(super) caret_after: Option<usize>,
    pub(super) composing: bool,
}

pub(super) fn line_views(
    value: &str,
    selection: Selection,
    preedit: Option<&Preedit>,
) -> Vec<LineView> {
    let selected = selection.range();
    let composing = preedit.is_some();
    let mut shown = value.to_owned();
    let (mark, split, caret) = match preedit {
        Some(preedit) => {
            shown.replace_range(selected.clone(), &preedit.text);
            let start = selected.start;
            let end = start + preedit.text.len();
            let cursor = preedit
                .cursor
                .map(|cursor| start + preedit.text.floor_char_boundary(cursor));
            (start..end, cursor.unwrap_or(end), cursor)
        }
        None => (selected.clone(), selected.end, Some(selection.caret)),
    };
    let mut start = 0;
    shown
        .split('\n')
        .map(|line| {
            let bounds = start..start + line.len();
            start = bounds.end + 1;
            line_view(&shown, bounds, &mark, split, caret, composing)
        })
        .collect()
}

fn line_view(
    shown: &str,
    line: Range<usize>,
    mark: &Range<usize>,
    split: usize,
    caret: Option<usize>,
    composing: bool,
) -> LineView {
    let within = |index: usize| index.clamp(line.start, line.end);
    let run = |from: usize, to: usize| shown[within(from)..within(to)].to_owned();
    let second_marked = if composing {
        run(split, mark.end)
    } else if mark.start <= line.end && mark.end > line.end {
        " ".to_owned()
    } else {
        String::new()
    };
    let first_marked_end = if composing { split } else { mark.end };
    let caret_after = caret
        .filter(|caret| (line.start..=line.end).contains(caret))
        .map(|caret| usize::from(composing || caret != mark.start));
    LineView {
        runs: [
            run(line.start, mark.start),
            run(mark.start, first_marked_end),
            second_marked,
            run(mark.end, line.end),
        ],
        caret_after,
        composing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(view: &LineView) -> [&str; RUNS] {
        view.runs.each_ref().map(String::as_str)
    }

    #[test]
    fn a_selection_across_lines_marks_each_part_and_the_break() {
        let selection = Selection {
            anchor: 1,
            caret: 5,
        };
        let views = line_views("abc\ndef", selection, None);
        assert_eq!(runs(&views[0]), ["a", "bc", " ", ""]);
        assert_eq!(runs(&views[1]), ["", "d", "", "ef"]);
        assert_eq!(
            (views[0].caret_after, views[1].caret_after),
            (None, Some(1))
        );
    }

    #[test]
    fn a_composition_replaces_the_selection_around_its_cursor() {
        let preedit = Preedit {
            text: "にほ".into(),
            cursor: Some(3),
        };
        let selection = Selection {
            anchor: 1,
            caret: 2,
        };
        let views = line_views("abc", selection, Some(&preedit));
        assert_eq!(runs(&views[0]), ["a", "に", "ほ", "c"]);
        assert_eq!(views[0].caret_after, Some(1));
    }

    #[test]
    fn a_trailing_break_makes_an_empty_line_that_holds_the_caret() {
        let views = line_views("a\n", Selection::at(2), None);
        assert_eq!(views.len(), 2);
        assert_eq!(
            (views[0].caret_after, views[1].caret_after),
            (None, Some(0))
        );
    }
}
