//! Text layouts and images stay with the renderer until the last node that draws them is gone.

use std::time::Duration;

use geometry::{Point, Rect, Size};
use graphics::{
    BoundaryId, Composition, DrawList, GraphicsError, ImageId, Renderer, StreamFrame, TextLayoutId,
};
use runtime::RenderTree;
use view::{NodeKey, RenderContent, RenderOp};

const PAGE: NodeKey = NodeKey(1);
const FIRST: NodeKey = NodeKey(2);
const SECOND: NodeKey = NodeKey(3);
const TEXT: TextLayoutId = TextLayoutId(7);
const IMAGE: ImageId = ImageId(9);

/// What the tree gave back.
#[derive(Default)]
struct Released {
    texts: Vec<TextLayoutId>,
    images: Vec<ImageId>,
}

impl Renderer for Released {
    type TextLayout = ();

    fn set_viewport(&mut self, _: u32, _: u32, _: f32) {}
    fn upload_text(&mut self, _: TextLayoutId, (): ()) {}
    fn release_text(&mut self, id: TextLayoutId) {
        self.texts.push(id);
    }
    fn upload_image(&mut self, _: ImageId, _: u32, _: u32, _: &[u8]) -> Result<(), GraphicsError> {
        Ok(())
    }
    fn replace_image(&mut self, _: ImageId, _: StreamFrame) -> Result<(), GraphicsError> {
        Ok(())
    }
    fn release_image(&mut self, id: ImageId) {
        self.images.push(id);
    }
    fn record_boundary(&mut self, _: BoundaryId, _: &DrawList) {}
    fn release_boundary(&mut self, _: BoundaryId) {}
    fn render(&mut self, _: &Composition) -> Result<(), GraphicsError> {
        Ok(())
    }
}

fn text() -> RenderContent {
    RenderContent::Text {
        layout: TEXT,
        origin: Point::ZERO,
        size: Size::new(40.0, 16.0),
    }
}

/// A canvas that draws both the text and the image, each twice.
fn canvas() -> RenderContent {
    let mut list = DrawList::new();
    for place in [0.0, 20.0] {
        list.text(TEXT, Point::new(place, 0.0));
        list.image(IMAGE, Rect::from_xywh(place, 0.0, 10.0, 10.0));
    }
    RenderContent::Canvas(list)
}

fn is_released(tree: &mut RenderTree, op: RenderOp) -> (bool, bool) {
    let mut released = Released::default();
    tree.apply([op], Duration::ZERO, &mut released);
    tree.prepare(Duration::ZERO, &mut released);
    assert!(released.texts.len() <= 1 && released.images.len() <= 1);
    (
        released.texts.contains(&TEXT),
        released.images.contains(&IMAGE),
    )
}

#[test]
fn a_shared_text_or_image_is_released_with_its_last_node() {
    for (first, second) in [
        (text(), text()),
        (RenderContent::Image(IMAGE), RenderContent::Image(IMAGE)),
        (text(), canvas()),
        (canvas(), RenderContent::Image(IMAGE)),
        (canvas(), canvas()),
    ] {
        let mut tree = RenderTree::default();
        tree.apply(
            [
                RenderOp::SetRoot(PAGE),
                RenderOp::SetChildren(PAGE, vec![FIRST, SECOND]),
                RenderOp::Content(FIRST, first),
                RenderOp::Content(SECOND, second.clone()),
            ],
            Duration::ZERO,
            &mut Released::default(),
        );
        tree.release_text_when_unused([TEXT]);
        tree.release_images_when_unused([IMAGE]);
        let (with_text, with_image) = match second {
            RenderContent::Text { .. } => (true, false),
            RenderContent::Image(_) => (false, true),
            _ => (true, true),
        };

        let again = RenderOp::Content(SECOND, second);
        let kept = is_released(&mut tree, again);
        assert!(!(kept.0 && with_text) && !(kept.1 && with_image));
        let kept = is_released(&mut tree, RenderOp::Content(FIRST, RenderContent::None));
        assert!(!(kept.0 && with_text) && !(kept.1 && with_image));
        let gone = is_released(&mut tree, RenderOp::Remove(SECOND, None));
        assert_eq!(gone, (with_text, with_image));
    }
}
