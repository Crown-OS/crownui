//! Editing commands of a text area: keyboard, input method and pointer selection.

use input::{Key, KeyboardEvent, NamedKey, TextInputEvent};
use reactive::{Runtime, Signal};
use view::{Cx, Event, NodeId};

use super::{
    line_view::Preedit,
    navigation::{line_at, vertical},
};
use crate::util::{
    edit_commands::EditCommands,
    text_edit::{Motion, Selection, word_range_at},
};

#[derive(Clone, Copy)]
pub(super) struct Editor {
    pub(super) host: windowing::HostPlatform,
    pub(super) node: NodeId,
    pub(super) value: Signal<String>,
    pub(super) selection: Signal<Selection>,
    pub(super) preedit: Signal<Option<Preedit>>,
    /// The column vertical motion aims for; cleared by every other change of the caret.
    pub(super) goal: Signal<Option<usize>>,
}

/// Keeps line breaks and tabs, and drops every other control character.
fn multiline(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter(|character| matches!(character, '\n' | '\t') || !character.is_control())
        .collect()
}

impl Editor {
    pub(super) fn selection_now(self, runtime: &mut Runtime) -> Selection {
        let selection = self.selection.get(runtime);
        self.value.with(runtime, |text| selection.clamped(text))
    }

    fn select(self, cx: &mut Cx, selection: Selection) {
        self.goal.set(cx, None);
        self.selection.set(cx, selection);
    }

    pub(super) fn end_composition(self, cx: &mut Cx) {
        if self.preedit.with(cx, Option::is_some) {
            self.preedit.set(cx, None);
        }
    }

    fn edit(self, cx: &mut Cx, apply: impl FnOnce(&mut String, Selection) -> Option<Selection>) {
        let selection = self.selection_now(cx);
        let mut text = self.value.get(cx);
        let Some(next) = apply(&mut text, selection) else {
            return;
        };
        self.value.set(cx, text.clone());
        self.select(cx, next);
        cx.emit_input(self.node, text);
    }

    fn insert(self, cx: &mut Cx, inserted: &str) {
        let inserted = multiline(inserted);
        if !inserted.is_empty() {
            self.edit(cx, |text, selection| selection.replace(text, &inserted));
        }
    }

    pub(super) fn text_input(self, cx: &mut Cx, event: &TextInputEvent) {
        match event {
            TextInputEvent::Preedit { text, cursor } => {
                // A line break cannot be part of a composition; it would move the other lines.
                let shown: String = text.chars().filter(|c| !c.is_control()).collect();
                let preedit = (!shown.is_empty()).then(|| Preedit {
                    text: shown,
                    cursor: cursor.map(|(_, end)| end),
                });
                self.preedit.set(cx, preedit);
            }
            TextInputEvent::Commit(inserted) => {
                self.end_composition(cx);
                self.insert(cx, inserted);
            }
            TextInputEvent::DeleteSurrounding { before, after } => {
                self.edit(cx, |text, selection| {
                    selection
                        .surrounding(text, *before, *after)
                        .replace(text, "")
                });
            }
        }
    }

    fn move_to(self, cx: &mut Cx, caret: usize, extend: bool) {
        let selection = self.selection_now(cx);
        let anchor = if extend { selection.anchor } else { caret };
        self.select(cx, Selection { anchor, caret });
    }

    fn move_by(self, cx: &mut Cx, motion: Motion, extend: bool) {
        let selection = self.selection_now(cx);
        let next = self
            .value
            .with(cx, |text| selection.after(text, motion, extend));
        self.select(cx, next);
    }

    fn move_vertically(self, cx: &mut Cx, lines: isize, extend: bool) {
        let from = self.selection_now(cx).caret;
        let goal = self.goal.get(cx);
        let (caret, column) = self
            .value
            .with(cx, |text| vertical(text, from, lines, goal));
        self.move_to(cx, caret, extend);
        self.goal.set(cx, Some(column));
    }

    fn move_in_line(self, cx: &mut Cx, to_end: bool, extend: bool) {
        let from = self.selection_now(cx).caret;
        let line = self.value.with(cx, |text| line_at(text, from));
        self.move_to(cx, if to_end { line.end } else { line.start }, extend);
    }

    fn delete(self, cx: &mut Cx, motion: Motion) {
        self.edit(cx, |text, mut selection| {
            if selection.is_collapsed() && matches!(motion, Motion::Start | Motion::End) {
                let line = line_at(text, selection.caret);
                selection.anchor = if motion == Motion::Start {
                    line.start
                } else {
                    line.end
                };
                return selection.replace(text, "");
            }
            selection.delete(text, motion)
        });
    }

    fn copy(self, cx: &mut Cx) -> bool {
        let range = self.selection_now(cx).range();
        if range.is_empty() {
            return false;
        }
        let selected = self.value.with(cx, |text| text[range].to_owned());
        cx.copy_to_clipboard(selected);
        true
    }

    pub(super) fn shortcut(self, cx: &mut Cx, character: char) -> bool {
        match character.to_ascii_lowercase() {
            'a' => {
                let all = self.value.with(cx, |text| Selection::all(text));
                self.select(cx, all);
            }
            'c' => {
                self.copy(cx);
            }
            'x' => {
                if self.copy(cx) {
                    self.delete(cx, Motion::NextGrapheme);
                }
            }
            'v' => cx.paste_from_clipboard(),
            _ => return false,
        }
        true
    }

    /// Handles a key; `page` is the number of lines PageUp and PageDown move.
    pub(super) fn key_down(
        self,
        cx: &mut Cx,
        event: &mut Event<KeyboardEvent>,
        page: isize,
        submit_on_enter: bool,
        line_break: Option<super::LineBreak>,
    ) {
        // The input method owns the keyboard while it composes.
        if self.preedit.with(cx, Option::is_some) {
            event.prevent_default();
            return;
        }
        let modifiers = event.modifiers;
        let EditCommands {
            shortcut,
            suppress_text,
            previous,
            next,
        } = EditCommands::for_host(self.host, modifiers);
        let extend = modifiers.shift_key;
        match event.key {
            Key::Named(NamedKey::ArrowLeft) if previous == Motion::Start => {
                self.move_in_line(cx, false, extend)
            }
            Key::Named(NamedKey::ArrowRight) if next == Motion::End => {
                self.move_in_line(cx, true, extend)
            }
            Key::Named(NamedKey::ArrowLeft) => self.move_by(cx, previous, extend),
            Key::Named(NamedKey::ArrowRight) => self.move_by(cx, next, extend),
            Key::Named(NamedKey::ArrowUp) => self.move_vertically(cx, -1, extend),
            Key::Named(NamedKey::ArrowDown) => self.move_vertically(cx, 1, extend),
            Key::Named(NamedKey::PageUp) => self.move_vertically(cx, -page, extend),
            Key::Named(NamedKey::PageDown) => self.move_vertically(cx, page, extend),
            Key::Named(NamedKey::Home) if shortcut => self.move_by(cx, Motion::Start, extend),
            Key::Named(NamedKey::End) if shortcut => self.move_by(cx, Motion::End, extend),
            Key::Named(NamedKey::Home) => self.move_in_line(cx, false, extend),
            Key::Named(NamedKey::End) => self.move_in_line(cx, true, extend),
            Key::Named(NamedKey::Backspace) => self.delete(cx, previous),
            Key::Named(NamedKey::Delete) => self.delete(cx, next),
            Key::Named(NamedKey::Enter)
                if shortcut || modifiers.ctrl_key || (submit_on_enter && modifiers.is_empty()) =>
            {
                let value = self.value.get(cx);
                cx.emit_change(self.node, value.clone());
                cx.emit_submit(self.node, value);
            }
            Key::Named(NamedKey::Enter) => self.edit(cx, |text, selection| {
                let caret = selection.caret;
                if selection.range().is_empty()
                    && let Some((start, replacement)) =
                        line_break.and_then(|handler| handler(text, caret))
                    && start <= caret
                    && text.is_char_boundary(start)
                {
                    let span = Selection {
                        anchor: start,
                        caret,
                    }
                    .clamped(text);
                    if span.anchor == start {
                        return span.replace(text, &multiline(&replacement));
                    }
                }
                selection.replace(text, "\n")
            }),
            Key::Character(character) if shortcut => {
                if !self.shortcut(cx, character) {
                    return;
                }
            }
            Key::Character(_) | Key::Named(NamedKey::Space) if suppress_text => return,
            Key::Named(NamedKey::Space) => {
                self.insert(cx, event.text.as_deref().unwrap_or(" "));
            }
            Key::Character(_) => {
                let Some(typed) = event
                    .text
                    .as_deref()
                    .filter(|typed| !typed.chars().any(char::is_control))
                else {
                    return;
                };
                self.insert(cx, typed);
            }
            _ => return,
        }
        event.prevent_default();
    }

    /// Selects at byte `index`: a caret, then the word, then the line as clicks repeat.
    pub(super) fn click_at(self, cx: &mut Cx, index: usize, clicks: u32, extend: bool) {
        let preedit = self.preedit.get(cx);
        let selected = self.selection_now(cx).range();
        // `index` counts in the drawn text, which holds the composition instead of the selection.
        let index = match preedit {
            Some(preedit) => committed_index(index, selected, preedit.text.len()),
            _ => index,
        };
        self.end_composition(cx);
        let index = self
            .value
            .with(cx, |text| Selection::at(index).clamped(text).caret);
        let range = self.value.with(cx, |text| match clicks {
            0 | 1 => None,
            2 => {
                let line = line_at(text, index);
                let word = word_range_at(&text[line.clone()], index - line.start);
                Some(line.start + word.start..line.start + word.end)
            }
            _ => Some(line_at(text, index)),
        });
        match range {
            Some(range) => self.select(
                cx,
                Selection {
                    anchor: range.start,
                    caret: range.end,
                },
            ),
            None => self.move_to(cx, index, extend),
        }
    }

    pub(super) fn drag_to(self, cx: &mut Cx, index: usize) {
        self.move_to(cx, index, true);
    }
}

fn committed_index(index: usize, replaced: std::ops::Range<usize>, length: usize) -> usize {
    if index <= replaced.start {
        index
    } else if index - replaced.start < length {
        replaced.start
    } else {
        replaced.end + (index - replaced.start - length)
    }
}

#[test]
fn clicks_in_multibyte_composition_land_at_the_replacement_start() {
    let length = "日本".len();
    assert_eq!(committed_index(9, 6..6, length), 6);
    assert_eq!(committed_index(9, 6..11, length), 6);
    assert_eq!(committed_index(12, 6..11, length), 11);
    assert_eq!(committed_index(13, 6..11, length), 12);
    assert_eq!(committed_index(4, 6..11, length), 4);
}
