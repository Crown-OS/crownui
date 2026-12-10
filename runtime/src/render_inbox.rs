use std::{ops::ControlFlow, time::Duration};

use crossbeam_channel::{Receiver, TryRecvError};
use graphics::Renderer;
use view::ImageUpload;
use windowing::SurfaceState;

use crate::{
    batch::upload_image,
    render::RenderTree,
    render_thread::{RenderMessage, merge_surface_state},
};

/// What the render thread has taken in from the UI thread since its last frame.
#[derive(Debug, Default)]
pub(crate) struct RenderInbox {
    pub(crate) pending_surface: Option<SurfaceState>,
    pub(crate) dirty: bool,
    pub(crate) has_viewport: bool,
    pub(crate) paused: bool,
    pub(crate) ui_waits_for_frames: bool,
    /// Images that arrived while paused. They reach the renderer when the window shows again:
    /// a GPU upload that no frame follows is not cleaned up in full (Impeller on Vulkan frees
    /// an upload's command resources when a frame is presented), so a camera feed in a hidden
    /// window would fill GPU memory. Holding them here also drops a replaced image without
    /// ever uploading it.
    held_images: Vec<ImageUpload>,
}

impl RenderInbox {
    /// Whether a frame should be drawn now that `tree` is or is not animating.
    pub(crate) fn wants_frame(&self, tree: &RenderTree) -> bool {
        !self.paused && (self.dirty || tree.is_animating())
    }

    /// Applies every message already sent; breaks when the UI thread is gone or shut it down.
    pub(crate) fn drain<R: Renderer>(
        &mut self,
        receiver: &Receiver<RenderMessage<R::TextLayout>>,
        tree: &mut RenderTree,
        renderer: &mut R,
        now: Duration,
    ) -> ControlFlow<()> {
        loop {
            match receiver.try_recv() {
                Ok(message) => self.receive(message, tree, renderer, now)?,
                Err(TryRecvError::Empty) => return ControlFlow::Continue(()),
                Err(TryRecvError::Disconnected) => return ControlFlow::Break(()),
            }
        }
    }

    pub(crate) fn receive<R: Renderer>(
        &mut self,
        message: RenderMessage<R::TextLayout>,
        tree: &mut RenderTree,
        renderer: &mut R,
        now: Duration,
    ) -> ControlFlow<()> {
        match message {
            RenderMessage::Shutdown => return ControlFlow::Break(()),
            RenderMessage::Paused(paused) => {
                tracing::debug!(paused, "render paused");
                self.paused = paused;
                if !paused {
                    for image in self.held_images.drain(..) {
                        upload_image(renderer, &image);
                    }
                }
                self.dirty = true;
            }
            RenderMessage::AnimationFrames(waiting) => self.ui_waits_for_frames = waiting,
            RenderMessage::Viewport(geometry) => {
                let physical = geometry.physical_size();
                let scale = geometry.scale.get() as f32;
                tracing::debug!(physical.width, physical.height, scale, "render viewport");
                renderer.set_viewport(physical.width, physical.height, scale);
                merge_surface_state(
                    &mut self.pending_surface,
                    SurfaceState {
                        geometry: Some(geometry),
                        ..SurfaceState::default()
                    },
                );
                self.has_viewport = true;
                self.dirty = true;
            }
            RenderMessage::Batch(mut batch) => {
                if self.paused {
                    self.held_images.append(&mut batch.images);
                }
                let held = &mut self.held_images;
                batch.image_releases.retain(|id| {
                    let Some(index) = held.iter().position(|image| image.id == *id) else {
                        return true;
                    };
                    held.swap_remove(index);
                    false
                });
                let (ops, surface_state, releases) = batch.upload(renderer);
                if let Some(state) = surface_state {
                    merge_surface_state(&mut self.pending_surface, state);
                }
                tree.apply(ops, now, renderer);
                tree.release_when_unused(releases);
                // Free now, not with the next frame: a paused window draws no frames but
                // still gets uploads, and a camera feed would fill GPU memory in seconds.
                tree.flush_releases(renderer);
                self.dirty = true;
            }
        }
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use geometry::TRANSPARENT;
    use graphics::{ImageId, RecordingRenderer};
    use view::ImageUpload;
    use windowing::{
        SurfaceGeometry,
        dpi::{LogicalSize, ScaleFactor},
    };

    use super::*;

    #[test]
    fn a_new_viewport_is_committed_with_the_frame_drawn_for_it() {
        let mut inbox = RenderInbox::default();
        let mut tree = RenderTree::new(TRANSPARENT);
        let mut renderer = RecordingRenderer::default();
        let geometry = SurfaceGeometry {
            size: LogicalSize::new(1536, 960),
            scale: ScaleFactor::from_120ths(150),
        };
        let _ = inbox.receive(
            RenderMessage::Viewport(geometry),
            &mut tree,
            &mut renderer,
            Duration::ZERO,
        );
        merge_surface_state(&mut inbox.pending_surface, SurfaceState::default());

        assert_eq!(renderer.viewport(), (1920, 1200, 1.25));
        assert_eq!(
            inbox.pending_surface.and_then(|state| state.geometry),
            Some(geometry)
        );
    }

    fn frame_batch(
        upload: u64,
        release: Option<u64>,
    ) -> RenderMessage<graphics::RecordingTextLayout> {
        RenderMessage::Batch(Box::new(crate::batch::RenderBatch {
            ops: Vec::new(),
            text_uploads: Vec::new(),
            text_releases: Vec::new(),
            images: vec![ImageUpload {
                id: ImageId(upload),
                width: 1,
                height: 1,
                rgba: vec![0; 4],
            }],
            image_releases: release.map(ImageId).into_iter().collect(),
            surface: None,
        }))
    }

    #[test]
    fn a_paused_window_uploads_only_the_newest_image_when_it_shows_again() {
        let mut inbox = RenderInbox::default();
        let mut tree = RenderTree::new(TRANSPARENT);
        let mut renderer = RecordingRenderer::default();
        let _ = inbox.receive(
            RenderMessage::Paused(true),
            &mut tree,
            &mut renderer,
            Duration::ZERO,
        );
        let _ = inbox.receive(
            frame_batch(1, None),
            &mut tree,
            &mut renderer,
            Duration::ZERO,
        );
        for frame in 2..100 {
            let _ = inbox.receive(
                frame_batch(frame, Some(frame - 1)),
                &mut tree,
                &mut renderer,
                Duration::ZERO,
            );
        }

        assert_eq!(
            renderer.image_count(),
            0,
            "nothing reaches the GPU while paused"
        );
        let _ = inbox.receive(
            RenderMessage::Paused(false),
            &mut tree,
            &mut renderer,
            Duration::ZERO,
        );
        assert_eq!(renderer.image_count(), 1);
    }

    #[test]
    fn a_shown_window_frees_replaced_images_without_waiting_for_a_frame() {
        let mut inbox = RenderInbox::default();
        let mut tree = RenderTree::new(TRANSPARENT);
        let mut renderer = RecordingRenderer::default();
        let _ = inbox.receive(
            frame_batch(1, None),
            &mut tree,
            &mut renderer,
            Duration::ZERO,
        );
        for frame in 2..100 {
            let _ = inbox.receive(
                frame_batch(frame, Some(frame - 1)),
                &mut tree,
                &mut renderer,
                Duration::ZERO,
            );
        }

        assert_eq!(renderer.image_count(), 1);
    }
}
