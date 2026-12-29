use std::ops::Range;

use geometry::{Size, Vector};
use reactive::{Runtime, Signal};

use crate::{Cx, NodeId, handler::Listener, item_layout::ItemLayout, style_prop::StyleProp};

/// Where an index-based lazy list placed its items, so a handle can find one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ItemPlacement {
    pub(crate) layout: ItemLayout,
    pub(crate) columns: usize,
    pub(crate) count: usize,
}

impl ItemPlacement {
    fn content_height(&self) -> f32 {
        let rows = ItemLayout::row_count(self.count, self.columns);
        self.layout.content_height(rows)
    }

    fn row_of(&self, index: usize) -> usize {
        index.min(self.count.saturating_sub(1)) / self.columns.max(1)
    }
}

/// Reads and drives one scroll container from app code: create it with
/// [`ScrollHandle::new`], hand it to `scroll_view`, `lazy_list` or `lazy_grid`, then scroll with
/// [`scroll_to_offset`](Self::scroll_to_offset), [`scroll_to_index`](Self::scroll_to_index) or
/// [`ensure_visible`](Self::ensure_visible) and read which part is in view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScrollHandle {
    offset: Signal<Vector>,
    size: Signal<Size>,
    content: Signal<Size>,
    columns: Signal<usize>,
    placement: Signal<Option<ItemPlacement>>,
}

impl ScrollHandle {
    /// A handle for one scroll container, at the top.
    pub fn new(runtime: &mut Runtime) -> Self {
        Self {
            offset: runtime.signal(Vector::ZERO),
            size: runtime.signal(Size::ZERO),
            content: runtime.signal(Size::ZERO),
            columns: runtime.signal(1),
            placement: runtime.signal(None),
        }
    }

    /// How far the content is scrolled.
    pub fn offset(self) -> Signal<Vector> {
        self.offset
    }

    /// Size of the visible area.
    pub fn size(self) -> Signal<Size> {
        self.size
    }

    /// Size of the scrolled content.
    pub fn content_size(self) -> Signal<Size> {
        self.content
    }

    /// How many columns a lazy grid currently lays its items out in (1 for a list), e.g. to move
    /// a selection a row up with the arrow keys.
    pub fn columns(self) -> Signal<usize> {
        self.columns
    }

    /// Scrolls to `offset`, kept inside the content.
    pub fn scroll_to_offset(self, runtime: &mut Runtime, offset: Vector) {
        let size = self.size.with_untracked(runtime, |size| *size);
        let content = self.extent(runtime);
        let clamped = Vector::new(
            offset.x.clamp(0.0, (content.width - size.width).max(0.0)),
            offset.y.clamp(0.0, (content.height - size.height).max(0.0)),
        );
        if self
            .offset
            .with_untracked(runtime, |current| *current != clamped)
        {
            self.offset.set(runtime, clamped);
        }
    }

    /// Scrolls a lazy list or grid so the row holding item `index` is at the top.
    pub fn scroll_to_index(self, runtime: &mut Runtime, index: usize) {
        let Some(placement) = self
            .placement
            .with_untracked(runtime, |placement| *placement)
        else {
            return;
        };
        let top = placement.layout.row_top(placement.row_of(index)) - placement.layout.padding;
        let x = self.offset.with_untracked(runtime, |offset| offset.x);
        self.scroll_to_offset(runtime, Vector::new(x, top));
    }

    /// Scrolls a lazy list or grid as little as needed to show item `index` whole.
    pub fn ensure_visible(self, runtime: &mut Runtime, index: usize) {
        let Some(placement) = self
            .placement
            .with_untracked(runtime, |placement| *placement)
        else {
            return;
        };
        if placement.count == 0 {
            return;
        }
        let layout = placement.layout;
        let top = layout.row_top(placement.row_of(index));
        let bottom = top + layout.height;
        let offset = self.offset.with_untracked(runtime, |offset| *offset);
        let height = self.size.with_untracked(runtime, |size| size.height);
        let (min_y, max_y) = if layout.height <= height {
            (bottom - height, top)
        } else {
            (top, bottom - height)
        };
        if !min_y.is_finite() || !max_y.is_finite() || min_y > max_y {
            return;
        }
        let y = offset.y.clamp(min_y, max_y);
        if y == offset.y {
            return;
        }
        self.scroll_to_offset(runtime, Vector::new(offset.x, y));
    }

    /// The items of a lazy list or grid whose rows are at least partly in view, e.g. to load
    /// thumbnails for the visible page only.
    pub fn visible_range(self, runtime: &mut Runtime) -> Range<usize> {
        let Some(placement) = self.placement.get(runtime) else {
            return 0..0;
        };
        let offset = self.offset.get(runtime).y;
        let extent = self.size.get(runtime).height;
        let rows = ItemLayout::row_count(placement.count, placement.columns);
        let visible = placement.layout.visible_rows(offset, extent, rows, 0);
        let columns = placement.columns.max(1);
        visible.start * columns..(visible.end * columns).min(placement.count)
    }

    /// Makes `viewport`, a scroll container around `content`, follow this handle: its content
    /// offset is the handle's offset, and wheel scrolling updates it. Called by scroll containers.
    pub fn attach(self, cx: &mut Cx, viewport: NodeId, content: NodeId) {
        cx.follow_size(viewport, self.size);
        cx.follow_size(content, self.content);
        let offset = self.offset;
        cx.effect(move |runtime| {
            let (size, content) = (self.size.get(runtime), self.content.get(runtime));
            if size.height > 0.0 && content.height > 0.0 {
                let offset = offset.with_untracked(runtime, |offset| *offset);
                self.scroll_to_offset(runtime, offset);
            }
        });
        cx.bind_style(viewport, move |runtime| {
            StyleProp::ContentOffset(offset.get(runtime))
        });
        cx.add_listener(
            viewport,
            Listener::Scroll(Box::new(move |cx, _| {
                // The event also bubbles up from scroll containers inside this one.
                let Some(own) = cx.tree.get(viewport) else {
                    return;
                };
                let scrolled = own.style.visual.content_offset;
                if offset.with_untracked(cx, |current| *current != scrolled) {
                    offset.set(cx, scrolled);
                }
            })),
        );
    }

    pub(crate) fn place_items(self, runtime: &mut Runtime, placement: ItemPlacement) {
        if self
            .placement
            .with_untracked(runtime, |current| *current != Some(placement))
        {
            self.placement.set(runtime, Some(placement));
        }
        if self
            .columns
            .with_untracked(runtime, |columns| *columns != placement.columns)
        {
            self.columns.set(runtime, placement.columns);
        }
    }

    fn extent(self, runtime: &mut Runtime) -> Size {
        let observed = self.content.with_untracked(runtime, |content| *content);
        match self
            .placement
            .with_untracked(runtime, |placement| *placement)
        {
            Some(placement) => Size::new(observed.width, placement.content_height()),
            None => observed,
        }
    }
}

impl Cx {
    /// Makes `signal` follow `node`'s laid-out size, like [`Cx::observe_size`] with a signal the
    /// caller already holds.
    fn follow_size(&mut self, node: NodeId, signal: Signal<Size>) {
        match self.tree.get(node).and_then(|element| element.size_signal) {
            Some(existing) if existing != signal => {
                self.effect(move |runtime| {
                    let size = existing.get(runtime);
                    if signal.with_untracked(runtime, |current| *current != size) {
                        signal.set(runtime, size);
                    }
                });
            }
            Some(_) => {}
            None => {
                if let Some(element) = self.tree.get_mut(node) {
                    element.size_signal = Some(signal);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup_handle(
        layout: ItemLayout,
        columns: usize,
        count: usize,
        viewport: f32,
        y: f32,
    ) -> (Runtime, ScrollHandle) {
        let mut runtime = Runtime::new();
        let handle = ScrollHandle::new(&mut runtime);
        handle.size().set(&mut runtime, Size::new(400.0, viewport));
        handle.place_items(
            &mut runtime,
            ItemPlacement {
                layout,
                columns,
                count,
            },
        );
        handle.scroll_to_offset(&mut runtime, Vector::new(0.0, y));
        (runtime, handle)
    }

    #[test]
    fn ensure_visible_does_not_scroll_or_clip_already_visible_row_in_padded_grid() {
        let layout = ItemLayout::cells(Size::new(100.0, 100.0), (0.0, 0.0)).with_padding(20.0);
        let (mut runtime, handle) = setup_handle(layout, 3, 9, 110.0, 110.0);

        handle.ensure_visible(&mut runtime, 3);
        assert_eq!(handle.offset().get(&mut runtime).y, 110.0);
    }

    #[test]
    fn ensure_visible_scrolls_minimally_when_padded_row_is_partially_clipped() {
        let layout = ItemLayout::cells(Size::new(100.0, 100.0), (0.0, 0.0)).with_padding(20.0);

        // Row 1 is [120, 220]; viewport at 105 shows [105, 215], clipping bottom 5px.
        let (mut runtime, handle) = setup_handle(layout, 3, 9, 110.0, 105.0);
        handle.ensure_visible(&mut runtime, 3);
        assert_eq!(handle.offset().get(&mut runtime).y, 110.0);

        // Viewport at 130 shows [130, 240], clipping top 10px.
        let (mut runtime, handle) = setup_handle(layout, 3, 9, 110.0, 130.0);
        handle.ensure_visible(&mut runtime, 3);
        assert_eq!(handle.offset().get(&mut runtime).y, 120.0);
    }

    #[test]
    fn ensure_visible_reveals_partial_final_row_with_gap_and_padding() {
        let layout = ItemLayout::cells(Size::new(100.0, 100.0), (0.0, 10.0)).with_padding(20.0);
        // 10 items in 3 columns -> 4 rows; row 3 (item 9) spans [350, 450].
        let (mut runtime, handle) = setup_handle(layout, 3, 10, 110.0, 220.0);
        handle.ensure_visible(&mut runtime, 9);
        assert_eq!(handle.offset().get(&mut runtime).y, 340.0);
    }

    #[test]
    fn ensure_visible_handles_row_zero_and_oversized_rows_without_oscillating() {
        let layout = ItemLayout::cells(Size::new(100.0, 100.0), (0.0, 10.0)).with_padding(20.0);

        // Row 0 is [20, 120]; already visible in [10, 160].
        let (mut runtime, handle) = setup_handle(layout, 3, 9, 150.0, 10.0);
        handle.ensure_visible(&mut runtime, 0);
        assert_eq!(handle.offset().get(&mut runtime).y, 10.0);

        // Row 0 partially clipped at top when offset=50 -> minimal scroll to 20.
        let (mut runtime, handle) = setup_handle(layout, 3, 9, 150.0, 50.0);
        handle.ensure_visible(&mut runtime, 0);
        assert_eq!(handle.offset().get(&mut runtime).y, 20.0);

        // Oversized row: viewport 60 < row height 100. Row 1 spans [130, 230].
        let (mut runtime, handle) = setup_handle(layout, 3, 9, 60.0, 115.0);
        handle.ensure_visible(&mut runtime, 3);
        let after_first = handle.offset().get(&mut runtime).y;
        assert!(
            (130.0..=170.0).contains(&after_first),
            "oversized row must align inside [130, 170], not waste outer padding: {after_first}"
        );
        handle.ensure_visible(&mut runtime, 3);
        assert_eq!(
            handle.offset().get(&mut runtime).y,
            after_first,
            "repeated ensure_visible must be idempotent"
        );
    }

    #[test]
    fn ensure_visible_preserves_visibility_minimality_and_idempotence_across_grid_matrix() {
        let mut runtime = Runtime::new();
        let handle = ScrollHandle::new(&mut runtime);
        for padding in [0.0_f32, 12.0, 24.0] {
            for gap in [0.0_f32, 8.0] {
                for height in [40.0_f32, 100.0] {
                    let layout = ItemLayout::cells(Size::new(80.0, height), (0.0, gap))
                        .with_padding(padding);
                    for viewport in [30.0_f32, 40.0, 110.0, 260.0] {
                        let count = 10;
                        let columns = 3;
                        let rows = ItemLayout::row_count(count, columns);
                        let max_offset = (layout.content_height(rows) - viewport).max(0.0);
                        handle.size().set(&mut runtime, Size::new(400.0, viewport));
                        handle.place_items(
                            &mut runtime,
                            ItemPlacement {
                                layout,
                                columns,
                                count,
                            },
                        );
                        for index in [0_usize, 3, 9] {
                            let row = index / columns;
                            let top = layout.row_top(row);
                            let bottom = top + height;
                            for step in 0..=8 {
                                let start = (max_offset * step as f32 / 8.0).round();
                                handle.offset().set(&mut runtime, Vector::new(0.0, start));
                                handle.ensure_visible(&mut runtime, index);
                                let actual = handle.offset().get(&mut runtime).y;
                                assert!(
                                    actual >= 0.0 && actual <= max_offset,
                                    "out of bounds: {actual} not in [0, {max_offset}]"
                                );
                                if height <= viewport {
                                    assert!(
                                        actual <= top && actual + viewport >= bottom,
                                        "row [{top}, {bottom}] clipped at offset {actual} (viewport {viewport}, padding {padding}, gap {gap})"
                                    );
                                    if start <= top && start + viewport >= bottom {
                                        assert_eq!(
                                            actual, start,
                                            "already visible row [{top}, {bottom}] moved from {start} to {actual}"
                                        );
                                    }
                                }
                                handle.ensure_visible(&mut runtime, index);
                                assert_eq!(
                                    handle.offset().get(&mut runtime).y,
                                    actual,
                                    "ensure_visible must be idempotent"
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
