//! A multiline plain-text editor.
//!
//! Lines break only where the text has a line break; long lines scroll sideways. Every line is
//! [`metrics::LINE_HEIGHT`] tall.

mod editor;
mod line_view;
mod metrics;
mod navigation;
mod row;

use geometry::Color;
use layouting::{Dimension, FlexDirection};
use semantics::Role;
use view::{
    Corners, Cx, Element, Kind, Listener, NodeId, ScrollHandle, Semantic, SizeProperty, StyleProp,
    Styled, bind, for_each,
};
use windowing::CursorIcon;

use self::{
    editor::Editor,
    line_view::{Preedit, line_views},
    metrics::{DEFAULT_HEIGHT, DEFAULT_WIDTH, LINE_HEIGHT, PADDING, TEXT_SIZE},
    row::{RowContext, index_at, mount_row},
};
use crate::{
    scroll_options::ScrollOptions, scroll_view::scroll_view, stack::vstack, text::text,
    util::text_edit::Selection,
};

const AREA_BACKGROUND: Color = Color::new(0.5, 0.5, 0.5, 0.12);
const PLACEHOLDER_COLOR: Color = Color::new(0.31, 0.31, 0.34, 1.0);

/// Given the document and collapsed caret byte offset, return a start offset
/// and replacement for the bytes from there up to the caret. None inserts a plain newline.
pub type LineBreak = fn(&str, usize) -> Option<(usize, String)>;

/// Editing commands for a single mounted text area. Commands do nothing
/// when unmounted, disabled or composing with an input method.
#[derive(Clone, Copy)]
pub struct TextAreaHandle(reactive::Signal<Option<(Editor, reactive::Signal<bool>)>>);

impl TextAreaHandle {
    /// Create an unattached handle in the enclosing view.
    pub fn new(cx: &mut Cx) -> Self {
        Self(cx.signal(None))
    }

    fn active(self, rt: &mut reactive::Runtime) -> Option<Editor> {
        let (editor, disabled) = self.0.try_get(rt)??;
        if !editor.selection.is_alive(rt)
            || disabled.try_get(rt)?
            || editor.preedit.with(rt, Option::is_some)
        {
            return None;
        }
        Some(editor)
    }

    /// Whether Cut and Copy have text to operate on.
    pub fn has_selection(self, rt: &mut reactive::Runtime) -> bool {
        self.active(rt)
            .is_some_and(|editor| !editor.selection_now(rt).range().is_empty())
    }

    /// Copy the selection to the clipboard.
    pub fn copy(self, cx: &mut Cx) {
        if let Some(editor) = self.active(cx) {
            editor.shortcut(cx, 'c');
        }
    }

    /// Copy the selection and delete it through the normal editing path.
    pub fn cut(self, cx: &mut Cx) {
        if let Some(editor) = self.active(cx) {
            editor.shortcut(cx, 'x');
        }
    }

    /// Select the entire document.
    pub fn select_all(self, cx: &mut Cx) {
        if let Some(editor) = self.active(cx) {
            editor.shortcut(cx, 'a');
        }
    }
}

/// The kind behind [`text_area`].
pub struct TextAreaKind {
    value: reactive::Signal<String>,
    placeholder: String,
    scroll: Option<ScrollHandle>,
    submit_on_enter: bool,
    handle: Option<TextAreaHandle>,
    line_break: Option<LineBreak>,
}

impl TextAreaKind {
    /// Connect editing commands to this area.
    pub fn handle(&mut self, handle: TextAreaHandle) {
        self.handle = Some(handle);
    }

    /// Customize a newline at a collapsed selection. Submissions are unaffected.
    pub fn line_break(&mut self, handler: LineBreak) {
        self.line_break = Some(handler);
    }

    /// Submit on unmodified Enter as well as Ctrl+Enter. Shift+Enter still
    /// inserts a newline. Disabled by default for document editing.
    pub fn submit_on_enter(&mut self, enabled: bool) {
        self.submit_on_enter = enabled;
    }
}

impl ScrollOptions for Element<TextAreaKind> {
    fn scroll_handle(self, handle: ScrollHandle) -> Self {
        self.configure(|kind| kind.scroll = Some(handle))
    }
}

fn line_index(index: &usize) -> usize {
    *index
}

impl Kind for TextAreaKind {
    const NAME: &'static str = "text_area";

    fn mount(self, cx: &mut Cx, node: NodeId) {
        let Self {
            value,
            placeholder,
            scroll,
            submit_on_enter,
            handle,
            line_break,
        } = self;
        let end = value.with(cx, String::len);
        let editor = Editor {
            host: crate::kit::use_control_style(cx).host,
            node,
            value,
            selection: cx.signal(Selection::at(end)),
            preedit: cx.signal(None::<Preedit>),
            goal: cx.signal(None),
        };
        let focused = cx.signal(false);
        let disabled = cx.observe_disabled(node);
        if let Some(handle) = handle {
            handle.0.set(cx, Some((editor, disabled)));
        }
        let scroll = scroll.unwrap_or_else(|| ScrollHandle::new(cx));

        cx.set_role(node, Role::TextField);
        cx.bind_value(node, move |runtime| value.get(runtime));
        for prop in [
            StyleProp::FlexDirection(FlexDirection::Column),
            StyleProp::Size(SizeProperty::Width, Dimension::Length(DEFAULT_WIDTH)),
            StyleProp::Size(SizeProperty::Height, Dimension::Length(DEFAULT_HEIGHT)),
            StyleProp::Radius(Corners::All, 8.0),
            StyleProp::Background(Some(AREA_BACKGROUND)),
            StyleProp::Cursor(CursorIcon::Text),
            StyleProp::TextSize(TEXT_SIZE),
        ] {
            cx.set_default_style(node, prop);
        }

        let lines = cx.memo(move |runtime| {
            let selection = editor.selection_now(runtime);
            let preedit = editor.preedit.get(runtime);
            value.with(runtime, |text| {
                line_views(text, selection, preedit.as_ref())
            })
        });
        let context = RowContext {
            lines,
            rows: cx.store(Vec::new()),
            focused,
            disabled,
            scroll,
        };
        let count = lines.with(cx, Vec::len);
        let indices = cx.signal((0..count).collect::<Vec<_>>());
        cx.effect(move |runtime| {
            let count = lines.with(runtime, Vec::len);
            if indices.with_untracked(runtime, Vec::len) != count {
                indices.set(runtime, (0..count).collect());
            }
        });

        let rows = cx.build(
            for_each(indices, line_index, move |cx, index| {
                let index = index.with_untracked(cx, |index| *index);
                Built(mount_row(cx, context, index))
            })
            .flex_col()
            .items_start(),
        );
        let hint = cx.build(
            vstack(
                text(placeholder)
                    .text_color(PLACEHOLDER_COLOR)
                    .dark(|style| style.text_color(Color::new(0.8, 0.8, 0.83, 1.0))),
            )
            .absolute()
            .left(PADDING)
            .top(PADDING)
            .h(LINE_HEIGHT)
            .justify_center()
            .hidden(bind(move |runtime| {
                editor.preedit.with(runtime, Option::is_some)
                    || value.with(runtime, |text| !text.is_empty())
            })),
        );
        // Its click listener would make it focusable and take focus away from the field.
        let content = cx.build(
            vstack(())
                .items_start()
                .p(PADDING)
                .grow(1.0)
                .shrink(0.0)
                .focusable(false),
        );
        cx.adopt_children(content, vec![rows, hint]);
        let size = cx.observe_size(node);
        cx.bind_style(content, move |runtime| {
            StyleProp::Size(
                SizeProperty::MinHeight,
                Dimension::Length(size.get(runtime).height),
            )
        });
        let viewport = cx.build(
            scroll_view(Built(content))
                .scroll_handle(scroll)
                .flex_row()
                .items_start()
                .grow(1.0)
                .basis(0.0),
        );
        cx.adopt_children(node, vec![viewport]);

        cx.add_listener(
            content,
            Listener::Click(Box::new(move |cx, event| {
                let index = index_at(cx, context, event.position);
                editor.click_at(cx, index, event.count, event.modifiers.shift_key);
            })),
        );
        cx.add_listener(
            content,
            Listener::DragStart(Box::new(move |cx, event| {
                let index = index_at(cx, context, event.position);
                editor.click_at(cx, index, 1, false);
            })),
        );
        cx.add_listener(
            content,
            Listener::Drag(Box::new(move |cx, event| {
                let index = index_at(cx, context, event.position);
                editor.drag_to(cx, index);
            })),
        );
        cx.add_listener(
            node,
            Listener::KeyDown(Box::new(move |cx, event| {
                let visible = scroll.size().get(cx).height / LINE_HEIGHT;
                editor.key_down(
                    cx,
                    event,
                    (visible as isize).max(1),
                    submit_on_enter,
                    line_break,
                );
            })),
        );
        cx.add_listener(
            node,
            Listener::TextInput(Box::new(move |cx, event| {
                editor.text_input(cx, event.detail())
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
                editor.end_composition(cx);
                let committed = value.get(cx);
                cx.emit_change(node, committed);
            })),
        );
    }
}

/// A node that was built already, placed where a view is expected.
struct Built(NodeId);

impl view::View for Built {
    fn build(self, _cx: &mut Cx) -> NodeId {
        self.0
    }
}

/// A multiline editor bound to `value`. Enter breaks the line and Ctrl+Enter submits. Arrows,
/// Home, End and PageUp/PageDown move the caret (Shift extends the selection), and input-method
/// compositions are shown underlined until committed. Listen with `.on_input`, `.on_change`
/// (blur or Ctrl+Enter) and `.on_submit`; size it with `.w(..)` and `.h(..)`.
pub fn text_area(
    value: reactive::Signal<String>,
    placeholder: impl Into<String>,
) -> Element<TextAreaKind> {
    Element::new(TextAreaKind {
        value,
        placeholder: placeholder.into(),
        scroll: None,
        submit_on_enter: false,
        handle: None,
        line_break: None,
    })
}
