use std::collections::HashMap;

use crossbeam_channel::Receiver;
use graphics::{ImageId, Renderer, StreamFrame};
use view::StreamedFrame;

use crate::render::RenderTree;

/// The latest frame of each live image since the last drawn frame. Older frames are dropped
/// unseen, so a paused or slow window never uploads more than one frame per stream.
#[derive(Debug, Default)]
pub(crate) struct StreamInbox {
    latest: HashMap<ImageId, StreamFrame>,
}

impl StreamInbox {
    pub(crate) fn stash(&mut self, streamed: StreamedFrame) {
        self.latest.insert(streamed.image, streamed.frame);
    }

    /// Stashes every frame already sent.
    pub(crate) fn take(&mut self, frames: &Receiver<StreamedFrame>) {
        for streamed in frames.try_iter() {
            self.stash(streamed);
        }
    }

    /// Whether a stashed frame changes an image that `tree` draws. The others wait for a frame
    /// drawn for another reason, such as the one that first shows their image.
    pub(crate) fn changes(&self, tree: &RenderTree) -> bool {
        self.latest.keys().any(|image| tree.draws_image(*image))
    }

    /// Uploads every stashed frame and marks what draws it for re-recording. Frames of images the
    /// renderer no longer holds (their stream's component unmounted) are dropped.
    pub(crate) fn apply<R: Renderer>(&mut self, tree: &mut RenderTree, renderer: &mut R) {
        for (image, frame) in self.latest.drain() {
            if renderer.replace_image(image, frame).is_ok() {
                tree.image_changed(image);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use geometry::Rect;
    use graphics::{GraphicsError, RecordingRenderer};
    use view::{NodeKey, RenderContent, RenderOp};

    use super::*;

    #[test]
    fn a_frame_pushed_before_its_image_shows_is_drawn_once_it_does() -> Result<(), GraphicsError> {
        let mut streams = StreamInbox::default();
        let mut tree = RenderTree::default();
        let mut renderer = RecordingRenderer::default();
        let (image, preview) = (ImageId(7), NodeKey(1));
        for width in [2, 4] {
            let frame = StreamFrame::new(width, 1, vec![0; width as usize * 4])?;
            streams.stash(StreamedFrame { image, frame });
        }
        assert!(!streams.changes(&tree));

        renderer.upload_image(image, 1, 1, &[0; 4])?;
        let shown = [
            RenderOp::SetRoot(preview),
            RenderOp::Frame(preview, Rect::from_xywh(0.0, 0.0, 40.0, 10.0), None),
            RenderOp::Content(preview, RenderContent::Image(image)),
        ];
        tree.apply(shown, Duration::ZERO, &mut renderer);
        assert!(streams.changes(&tree));
        streams.apply(&mut tree, &mut renderer);
        assert_eq!(renderer.image_size(image), Some((4, 1)));
        assert!(!streams.changes(&tree));
        Ok(())
    }
}
