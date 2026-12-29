use geometry::Color;
use input::{Key, NamedKey, TextInputEvent};
use layouting::Align;
use reactive::Signal;
use semantics::Role;
use view::{Corners, Cx, Edges, Element, Kind, Listener, NodeId, StyleProp, Styled, bind, show};
use windowing::CursorIcon;

use crate::{
    stack::hstack,
    text::text,
    util::text_edit::{Motion, Selection, single_line},
};

const FIELD_BACKGROUND: Color = Color::new(0.5, 0.5, 0.5, 0.12);
const PLACEHOLDER_COLOR: Color = Color::new(0.5, 0.5, 0.5, 0.8);
const CARET_COLOR: Color = Color::new(0.23, 0.51, 0.96, 1.0);
const CARET_WIDTH: f32 = 2.0;
const CARET_HEIGHT: f32 = 16.0;

/// The kind behind [`text_field`].
pub struct TextFieldKind {
    value: Signal<String>,
    placeholder: String,
}

/// Edits `value` at the caret and fires DOM `input` when the text changed.
fn edit(
    cx: &mut Cx,
    node: NodeId,
    value: Signal<String>,
    caret: Signal<usize>,
    change: impl FnOnce(&mut String, Selection) -> Option<Selection>,
) {
    let mut text = value.get(cx);
    let at = Selection::at(caret.get(cx)).clamped(&text);
    let Some(next) = change(&mut text, at) else {
        return;
    };
    value.set(cx, text.clone());
    caret.set(cx, next.caret);
    cx.emit_input(node, text);
}

fn insert(cx: &mut Cx, node: NodeId, value: Signal<String>, caret: Signal<usize>, typed: &str) {
    let typed = single_line(typed);
    edit(cx, node, value, caret, |text, at| at.replace(text, &typed));
}

fn move_caret(cx: &mut Cx, value: Signal<String>, caret: Signal<usize>, motion: Motion) {
    let position = caret.get(cx);
    let next = value.with(cx, |text| {
        Selection::at(position)
            .clamped(text)
            .after(text, motion, false)
    });
    caret.set(cx, next.caret);
}

fn copy(cx: &mut Cx, value: Signal<String>) {
    let copied = value.get(cx);
    if !copied.is_empty() {
        cx.copy_to_clipboard(copied);
    }
}

fn handle_key(
    cx: &mut Cx,
    host: windowing::HostPlatform,
    node: NodeId,
    value: Signal<String>,
    caret: Signal<usize>,
    event: &mut view::Event<input::KeyboardEvent>,
) {
    let commands = crate::util::edit_commands::EditCommands::for_host(host, event.modifiers);
    let handled = match event.key {
        Key::Named(NamedKey::ArrowLeft) => {
            move_caret(cx, value, caret, commands.previous);
            true
        }
        Key::Named(NamedKey::ArrowRight) => {
            move_caret(cx, value, caret, commands.next);
            true
        }
        Key::Named(NamedKey::Home) => {
            move_caret(cx, value, caret, Motion::Start);
            true
        }
        Key::Named(NamedKey::End) => {
            move_caret(cx, value, caret, Motion::End);
            true
        }
        Key::Named(NamedKey::Backspace) => {
            edit(cx, node, value, caret, |text, at| {
                at.delete(text, commands.previous)
            });
            true
        }
        Key::Named(NamedKey::Delete) => {
            edit(cx, node, value, caret, |text, at| {
                at.delete(text, commands.next)
            });
            true
        }
        Key::Named(NamedKey::Enter) => {
            let submitted = value.get(cx);
            cx.emit_change(node, submitted.clone());
            cx.emit_submit(node, submitted);
            true
        }
        Key::Character(character) if commands.shortcut => match character.to_ascii_lowercase() {
            'c' => {
                copy(cx, value);
                true
            }
            'x' => {
                copy(cx, value);
                edit(cx, node, value, caret, |text, _| {
                    Selection::all(text).replace(text, "")
                });
                true
            }
            'v' => {
                cx.paste_from_clipboard();
                true
            }
            _ => false,
        },
        Key::Character(_) | Key::Named(NamedKey::Space) if commands.suppress_text => false,
        Key::Character(_) | Key::Named(NamedKey::Space) => match event
            .text
            .clone()
            .filter(|typed| !typed.chars().any(char::is_control))
        {
            Some(typed) => {
                insert(cx, node, value, caret, &typed);
                true
            }
            None => false,
        },
        _ => false,
    };
    if handled {
        event.prevent_default();
    }
}

impl Kind for TextFieldKind {
    const NAME: &'static str = "text_field";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let Self { value, placeholder } = self;
        let focused = cx.signal(false);
        let initial_length = value.with(cx, String::len);
        let caret = cx.signal(initial_length);
        cx.set_role(node, Role::TextField);
        cx.bind_value(node, move |runtime| value.get(runtime));
        for prop in [
            StyleProp::FlexDirection(layouting::FlexDirection::Row),
            StyleProp::AlignItems(Align::Center),
            StyleProp::Padding(Edges::Horizontal, 10.0),
            StyleProp::Padding(Edges::Vertical, 6.0),
            StyleProp::Radius(Corners::All, 8.0),
            StyleProp::Background(Some(FIELD_BACKGROUND)),
            StyleProp::Cursor(CursorIcon::Text),
        ] {
            cx.set_default_style(node, prop);
        }
        let style = crate::kit::use_control_style(cx);
        if style.adaptive() {
            style.bind_type(cx, node);
            style.bind_height(cx, node, |metrics| metrics.field_height);
            cx.bind_style(node, move |runtime| {
                StyleProp::Radius(Corners::All, style.metrics(runtime).radius.unwrap_or(8.0))
            });
        }
        let prefix = move |runtime: &mut reactive::Runtime| {
            let position = caret.get(runtime);
            value.with(runtime, |text| {
                text[..Selection::at(position).clamped(text).caret].to_owned()
            })
        };
        let suffix = move |runtime: &mut reactive::Runtime| {
            let position = caret.get(runtime);
            value.with(runtime, |text| {
                text[Selection::at(position).clamped(text).caret..].to_owned()
            })
        };
        let content = hstack((
            text(bind(prefix)),
            show(
                bind(move |runtime| focused.get(runtime)),
                || hstack(()).w(CARET_WIDTH).h(CARET_HEIGHT).bg(CARET_COLOR),
                || hstack(()),
            ),
            show(
                bind(move |runtime| value.with(runtime, String::is_empty)),
                move || text(placeholder.clone()).text_color(PLACEHOLDER_COLOR),
                move || text(bind(suffix)),
            ),
        ))
        .items_center();
        cx.set_children(node, content);
        cx.add_listener(
            node,
            Listener::TextInput(Box::new(move |cx, event| match event.detail() {
                TextInputEvent::Commit(inserted) => {
                    insert(cx, node, value, caret, inserted);
                }
                TextInputEvent::DeleteSurrounding { before, after } => {
                    let (before, after) = (*before, *after);
                    edit(cx, node, value, caret, |text, at| {
                        at.surrounding(text, before, after).replace(text, "")
                    });
                }
                TextInputEvent::Preedit { .. } => {}
            })),
        );
        cx.add_listener(
            node,
            Listener::KeyDown(Box::new(move |cx, event| {
                handle_key(cx, style.host, node, value, caret, event)
            })),
        );
        cx.add_listener(
            node,
            Listener::Focus(Box::new(move |cx, _| focused.set(cx, true))),
        );
        cx.add_listener(
            node,
            Listener::Blur(Box::new(move |cx, _| {
                focused.set(cx, false);
                let committed = value.get(cx);
                cx.emit_change(node, committed);
            })),
        );
        cx.add_listener(
            node,
            Listener::Click(Box::new(move |cx, _| cx.request_focus(node))),
        );
    }
}

/// A single-line editable field bound to `value`: typing and IME commits insert at the caret,
/// arrows/Home/End move it, Backspace/Delete edit around it, Enter submits. Listen with
/// `.on_input`, `.on_change` and `.on_submit`.
pub fn text_field(value: Signal<String>, placeholder: impl Into<String>) -> Element<TextFieldKind> {
    Element::new(TextFieldKind {
        value,
        placeholder: placeholder.into(),
    })
}
