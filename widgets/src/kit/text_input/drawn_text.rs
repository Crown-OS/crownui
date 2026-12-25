use geometry::{Point, Size};
use graphics::TextHit;
use reactive::Signal;
use view::{Cx, NodeId};

use super::editor::{Editor, Segment};
use crate::util::mask::unmasked_index;

/// The text of a field as it is drawn: one run before, one inside and one after the selection.
#[derive(Clone, Copy)]
pub(super) struct DrawnText {
    pub(super) editor: Editor,
    pub(super) before: NodeId,
    pub(super) selected: NodeId,
    pub(super) after: NodeId,
    pub(super) before_size: Signal<Size>,
    pub(super) selected_size: Signal<Size>,
}

impl DrawnText {
    /// The character of the value drawn `x` pixels along the text.
    pub(super) fn hit_test(self, cx: &mut Cx, x: f32) -> TextHit {
        let selected_x = self.before_size.get(cx).width;
        let after_x = selected_x + self.selected_size.get(cx).width;
        let (segment, node, node_x) = if x < selected_x {
            (Segment::Before, self.before, 0.0)
        } else if x < after_x {
            (Segment::Selected, self.selected, selected_x)
        } else {
            (Segment::After, self.after, after_x)
        };
        let hit = cx
            .hit_test_text(node, Point::new(x - node_x, 0.0))
            .unwrap_or(TextHit {
                cluster: 0..0,
                trailing: false,
            });
        let range = self.editor.segment_range(cx, segment);
        self.editor.value.with(cx, |text| {
            let part = &text[range.clone()];
            let index = |drawn: usize| {
                range.start
                    + if self.editor.secret {
                        unmasked_index(part, drawn)
                    } else {
                        drawn.min(part.len())
                    }
            };
            TextHit {
                cluster: index(hit.cluster.start)..index(hit.cluster.end),
                trailing: hit.trailing,
            }
        })
    }
}
