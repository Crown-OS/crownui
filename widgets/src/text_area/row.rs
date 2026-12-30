//! The nodes of one drawn line, its hit testing and keeping its caret in view.

use geometry::{Color, Point, Size, Vector};
use reactive::{Memo, Runtime, Signal, Store};
use view::{Cx, NodeId, ScrollHandle, Styled, bind};

use super::{
    line_view::{LineView, RUNS},
    metrics::{CARET_HEIGHT, CARET_WIDTH, COMPOSITION_LINE, LINE_HEIGHT, PADDING},
};
use crate::{
    stack::{hstack, vstack},
    text::text,
};

const CARET_COLOR: Color = Color::new(0.23, 0.51, 0.96, 1.0);
const SELECTION_COLOR: Color = Color::new(0.23, 0.51, 0.96, 0.3);

#[derive(Clone, Copy)]
pub(super) struct RowNodes {
    texts: [NodeId; RUNS],
    sizes: [Signal<Size>; RUNS],
}

#[derive(Clone, Copy)]
pub(super) struct RowContext {
    pub(super) lines: Memo<Vec<LineView>>,
    pub(super) rows: Store<Vec<Option<RowNodes>>>,
    pub(super) focused: Signal<bool>,
    pub(super) disabled: Signal<bool>,
    pub(super) scroll: ScrollHandle,
}

fn read<T: Default>(
    runtime: &mut Runtime,
    lines: Memo<Vec<LineView>>,
    index: usize,
    part: impl FnOnce(&LineView) -> T,
) -> T {
    lines.with(runtime, |lines| {
        lines.get(index).map(part).unwrap_or_default()
    })
}

fn caret(cx: &mut Cx, context: RowContext, index: usize, slot: usize) -> NodeId {
    let RowContext {
        lines,
        focused,
        disabled,
        ..
    } = context;
    let bar = vstack(())
        .absolute()
        .left(0.0)
        .top((LINE_HEIGHT - CARET_HEIGHT) / 2.0)
        .w(CARET_WIDTH)
        .h(CARET_HEIGHT)
        .bg(CARET_COLOR)
        .hidden(bind(move |runtime| {
            let here = read(runtime, lines, index, |line| line.caret_after) == Some(slot);
            !(here && focused.get(runtime) && !disabled.get(runtime))
        }));
    cx.build(vstack(bar).w(0.0).shrink(0.0).relative().self_stretch())
}

/// One run of text; marked runs are washed when selected and underlined while composing.
fn run(cx: &mut Cx, context: RowContext, index: usize, run: usize) -> (NodeId, NodeId) {
    let lines = context.lines;
    let marked = run == 1 || run == 2;
    let content = text(bind(move |runtime| {
        read(runtime, lines, index, |line| line.runs[run].clone())
    }))
    .shrink(0.0);
    if !marked {
        let node = cx.build(content);
        return (node, node);
    }
    let wash = bind(move |runtime| {
        if read(runtime, lines, index, |line| line.composing) {
            geometry::TRANSPARENT
        } else {
            SELECTION_COLOR
        }
    });
    let label = cx.build(content.bg(wash));
    let underline = cx.build(
        vstack(())
            .absolute()
            .left(0.0)
            .right(0.0)
            .bottom(0.0)
            .h(COMPOSITION_LINE)
            .bg(CARET_COLOR)
            .hidden(bind(move |runtime| {
                !read(runtime, lines, index, |line| line.composing)
            })),
    );
    let holder = cx.build(vstack(()).relative().shrink(0.0));
    cx.adopt_children(holder, vec![label, underline]);
    (holder, label)
}

/// Scrolls just enough to show the caret while it is on this line and the area has focus.
fn follow_caret(cx: &mut Cx, context: RowContext, index: usize, sizes: [Signal<Size>; RUNS]) {
    let RowContext {
        lines,
        focused,
        scroll,
        ..
    } = context;
    cx.effect(move |runtime| {
        let Some(slot) = read(runtime, lines, index, |line| line.caret_after) else {
            return;
        };
        let caret_x: f32 = sizes[..=slot]
            .iter()
            .map(|size| size.get(runtime).width)
            .sum();
        let view = scroll.size().get(runtime);
        scroll.content_size().get(runtime);
        if !focused.get(runtime) || view.height <= 0.0 {
            return;
        }
        let top = index as f32 * LINE_HEIGHT;
        let current = scroll.offset().with_untracked(runtime, |offset| *offset);
        let x = current
            .x
            .max(caret_x + CARET_WIDTH + 2.0 * PADDING - view.width)
            .min(caret_x)
            .max(0.0);
        let y = current
            .y
            .max(top + LINE_HEIGHT + 2.0 * PADDING - view.height)
            .min(top)
            .max(0.0);
        scroll.scroll_to_offset(runtime, Vector::new(x, y));
    });
}

pub(super) fn mount_row(cx: &mut Cx, context: RowContext, index: usize) -> NodeId {
    let built: [(NodeId, NodeId); RUNS] = std::array::from_fn(|part| run(cx, context, index, part));
    let texts = built.map(|(_, label)| label);
    for label in texts {
        cx.keep_text_layout(label);
    }
    let sizes = texts.map(|label| cx.observe_size(label));
    let first_caret = caret(cx, context, index, 0);
    let second_caret = caret(cx, context, index, 1);
    let [before, first, second, after] = built.map(|(outer, _)| outer);
    let row = cx.build(hstack(()).items_center().h(LINE_HEIGHT).shrink(0.0));
    cx.adopt_children(
        row,
        vec![before, first_caret, first, second_caret, second, after],
    );
    context.rows.update(cx, |rows| {
        if rows.len() <= index {
            rows.resize(index + 1, None);
        }
        rows[index] = Some(RowNodes { texts, sizes });
    });
    follow_caret(cx, context, index, sizes);
    row
}

/// The byte index in the drawn text nearest to `position`, relative to the content's corner.
pub(super) fn index_at(cx: &mut Cx, context: RowContext, position: Point) -> usize {
    let lines = context.lines.get(cx);
    let row = ((position.y - PADDING) / LINE_HEIGHT).max(0.0) as usize;
    let row = row.min(lines.len().saturating_sub(1));
    let Some(line) = lines.get(row) else {
        return 0;
    };
    let line_start: usize = lines[..row]
        .iter()
        .map(|line| {
            // The space that draws a selected break stands for the break itself.
            let marker = if line.composing {
                0
            } else {
                line.runs[2].len()
            };
            line.runs.iter().map(String::len).sum::<usize>() - marker + 1
        })
        .sum();
    let Some(nodes) = context
        .rows
        .with(cx, |rows| rows.get(row).copied().flatten())
    else {
        return line_start;
    };
    let x = position.x - PADDING;
    let (mut left, mut before) = (0.0, 0);
    let mut nearest = 0;
    for (part, drawn) in line.runs.iter().enumerate() {
        let is_break = part == 2 && !line.composing;
        if drawn.is_empty() || is_break {
            continue;
        }
        let width = nodes.sizes[part].get(cx).width;
        let hit = cx.hit_test_text(nodes.texts[part], Point::new(x - left, 0.0));
        nearest = before + hit.map_or(0, |hit| hit.caret());
        if x < left + width {
            break;
        }
        left += width;
        before += drawn.len();
    }
    line_start + nearest
}
