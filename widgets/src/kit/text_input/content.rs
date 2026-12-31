use geometry::Vector;
use reactive::{Runtime, Signal};
use view::{Cx, NodeId, Styled, bind};

use super::{
    drawn_text::DrawnText,
    editor::{Editor, Segment},
    metrics::{CARET_WIDTH, SELECTION_ALPHA, UNFOCUSED_SELECTION_ALPHA},
};
use crate::{
    kit::Theme,
    stack::{hstack, vstack},
    text::text,
    util::{color::scale_alpha, themed::themed},
};

pub(super) struct Content {
    pub(super) viewport: NodeId,
    pub(super) drawn: DrawnText,
    pub(super) scroll: Signal<f32>,
}

pub(super) struct ContentInput {
    pub(super) theme: Signal<Theme>,
    pub(super) editor: Editor,
    pub(super) focused: Signal<bool>,
    pub(super) disabled: Signal<bool>,
    pub(super) placeholder: String,
    pub(super) inset_left: f32,
    pub(super) inset_right: view::Prop<f32>,
}

fn caret(
    cx: &mut Cx,
    theme: Signal<Theme>,
    hidden: impl FnMut(&mut Runtime) -> bool + 'static,
) -> NodeId {
    let bar = vstack(())
        .absolute()
        .top(0.0)
        .bottom(0.0)
        .left(0.0)
        .w(CARET_WIDTH)
        .bg(themed(theme, |theme| theme.accent.end))
        .hidden(bind(hidden));
    cx.build(vstack(bar).w(0.0).shrink(0.0).relative().self_stretch())
}

fn follow_caret_scroll(current: f32, viewport_width: f32, content_width: f32, caret_x: f32) -> f32 {
    // The caret sits in a zero-width wrapper, so the bar can extend past content_width at the end.
    let caret_right = caret_x + CARET_WIDTH;
    current
        .max(caret_right - viewport_width)
        .min(caret_x)
        .min(content_width.max(caret_right) - viewport_width)
        .max(0.0)
}

pub(super) fn mount_content(cx: &mut Cx, input: ContentInput) -> Content {
    let ContentInput {
        theme,
        editor,
        focused,
        disabled,
        placeholder,
        inset_left,
        inset_right,
    } = input;
    let segment = move |segment| bind(move |runtime| editor.segment(runtime, segment));
    let selection_color = bind(move |runtime| {
        let alpha = if focused.get(runtime) {
            SELECTION_ALPHA
        } else {
            UNFOCUSED_SELECTION_ALPHA
        };
        theme.with(runtime, |theme| scale_alpha(theme.accent.end, alpha))
    });
    let before = cx.build(text(segment(Segment::Before)).shrink(0.0));
    let selected = cx.build(
        text(segment(Segment::Selected))
            .bg(selection_color)
            .shrink(0.0),
    );
    let after = cx.build(text(segment(Segment::After)).shrink(0.0));
    for segment in [before, selected, after] {
        cx.keep_text_layout(segment);
    }
    let caret_at = move |at_end: bool| {
        move |runtime: &mut Runtime| {
            let selection = editor.selection_now(runtime);
            let shown = focused.get(runtime) && !disabled.get(runtime);
            !(shown && (selection.caret > selection.anchor) == at_end)
        }
    };
    let caret_before = caret(cx, theme, caret_at(false));
    let caret_after = caret(cx, theme, caret_at(true));

    let scroll = cx.signal(0.0_f32);
    let row = cx.build(
        hstack(())
            .items_center()
            .shrink(0.0)
            .translate(bind(move |runtime| Vector::new(-scroll.get(runtime), 0.0))),
    );
    cx.adopt_children(
        row,
        vec![before, caret_before, selected, caret_after, after],
    );
    let placeholder = hstack(
        text(placeholder)
            .shrink(0.0)
            .text_color(themed(theme, |theme| theme.popover.muted_text)),
    )
    .absolute()
    .inset(0.0)
    .items_center()
    .hidden(bind(move |runtime| {
        editor.value.with(runtime, |value| !value.is_empty())
    }));
    let viewport = cx.build(
        hstack(())
            .absolute()
            .top(0.0)
            .bottom(0.0)
            .left(inset_left)
            .right(inset_right)
            .items_center()
            .overflow_hidden(),
    );
    let placeholder = cx.build(placeholder);
    let ghost = editor
        .completion
        .map(|_| mount_ghost(cx, theme, editor, focused, disabled, scroll));
    cx.adopt_children(
        viewport,
        [Some(placeholder), ghost, Some(row)]
            .into_iter()
            .flatten()
            .collect(),
    );

    let (viewport_size, row_size) = (cx.observe_size(viewport), cx.observe_size(row));
    let (before_size, selected_size) = (cx.observe_size(before), cx.observe_size(selected));
    cx.effect(move |runtime| {
        let viewport_width = viewport_size.get(runtime).width;
        let content_width = row_size.get(runtime).width;
        let selection = editor.selection_now(runtime);
        let selected_width = if selection.caret > selection.anchor {
            selected_size.get(runtime).width
        } else {
            0.0
        };
        let caret_x = before_size.get(runtime).width + selected_width;
        let current = scroll.with_untracked(runtime, |offset| *offset);
        let following = follow_caret_scroll(current, viewport_width, content_width, caret_x);
        if following != current {
            scroll.set(runtime, following);
        }
    });
    Content {
        viewport,
        drawn: DrawnText {
            editor,
            before,
            selected,
            after,
            before_size,
            selected_size,
        },
        scroll,
    }
}

/// The muted rest of the completion, drawn after an invisible copy of the value so it starts
/// where the caret is.
fn mount_ghost(
    cx: &mut Cx,
    theme: Signal<Theme>,
    editor: Editor,
    focused: Signal<bool>,
    disabled: Signal<bool>,
    scroll: Signal<f32>,
) -> NodeId {
    cx.build(
        hstack((
            text(bind(move |runtime| editor.value.get(runtime)))
                .shrink(0.0)
                .text_color(geometry::TRANSPARENT),
            text(bind(move |runtime| editor.completion_rest(runtime)))
                .shrink(0.0)
                .text_color(themed(theme, |theme| theme.popover.muted_text)),
        ))
        .absolute()
        .top(0.0)
        .bottom(0.0)
        .left(0.0)
        .items_center()
        .translate(bind(move |runtime| Vector::new(-scroll.get(runtime), 0.0)))
        .hidden(bind(move |runtime| {
            !focused.get(runtime)
                || disabled.get(runtime)
                || editor.completion_rest(runtime).is_empty()
        })),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_fit_and_overflow_end_keep_the_caret_inside_the_viewport() {
        assert_eq!(follow_caret_scroll(0.0, 100.0, 100.0, 100.0), CARET_WIDTH);
        assert_eq!(follow_caret_scroll(0.0, 100.0, 180.0, 180.0), 81.5);
        assert_eq!(follow_caret_scroll(0.0, 100.0, 99.0, 99.0), 0.5);
        assert_eq!(follow_caret_scroll(0.0, 100.0, 60.0, 60.0), 0.0);
    }

    #[test]
    fn moving_left_from_exact_fit_or_overflow_removes_the_extra_end_scroll() {
        assert_eq!(follow_caret_scroll(CARET_WIDTH, 100.0, 100.0, 90.0), 0.0);
        assert_eq!(follow_caret_scroll(81.5, 100.0, 180.0, 170.0), 80.0);
        assert_eq!(follow_caret_scroll(80.0, 100.0, 180.0, 90.0), 80.0);
        assert_eq!(follow_caret_scroll(80.0, 100.0, 180.0, 40.0), 40.0);
    }

    #[test]
    fn sweep_keeps_caret_bar_within_nonempty_viewports() {
        for viewport in [32.0, 64.0, 100.0, 250.0] {
            for content in (0..=300).step_by(15) {
                let content = content as f32;
                for caret in [0.0, content / 2.0, content] {
                    let scroll = follow_caret_scroll(0.0, viewport, content, caret);
                    assert!(scroll >= 0.0);
                    assert!(caret - scroll >= -1e-4, "caret left clipped");
                    assert!(
                        caret + CARET_WIDTH - scroll <= viewport + 1e-4,
                        "caret right clipped: viewport={viewport}, content={content}, caret={caret}, scroll={scroll}"
                    );
                }
            }
        }
    }
}
