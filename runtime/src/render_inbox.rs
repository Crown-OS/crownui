use std::{
    ops::ControlFlow,
    time::{Duration, Instant},
};

use crossbeam_channel::{Receiver, RecvTimeoutError, TryRecvError};
use graphics::Renderer;
use windowing::SurfaceState;

use crate::{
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
    pub(crate) has_presented: bool,
    pub(crate) ui_waits_for_frames: bool,
    /// The UI thread started to wait for frames and may have missed the report of the last one.
    pub(crate) owes_wake: bool,
}

impl RenderInbox {
    /// The compositor reports an unmapped window as hidden until it gets the first buffer.
    pub(crate) fn wants_frame(&self, tree: &RenderTree) -> bool {
        self.has_viewport
            && (!self.paused || !self.has_presented)
            && (self.dirty || tree.is_animating())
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

    /// Applies messages as they arrive until `deadline`; breaks when [`Self::drain`] would.
    pub(crate) fn drain_until<R: Renderer>(
        &mut self,
        deadline: Instant,
        receiver: &Receiver<RenderMessage<R::TextLayout>>,
        tree: &mut RenderTree,
        renderer: &mut R,
        epoch: Instant,
    ) -> ControlFlow<()> {
        loop {
            match receiver.recv_deadline(deadline) {
                Ok(message) => self.receive(message, tree, renderer, epoch.elapsed())?,
                Err(RecvTimeoutError::Timeout) => return ControlFlow::Continue(()),
                Err(RecvTimeoutError::Disconnected) => return ControlFlow::Break(()),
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
                self.dirty = true;
            }
            RenderMessage::AnimationFrames(waiting) => {
                self.ui_waits_for_frames = waiting;
                self.owes_wake = waiting;
            }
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
            RenderMessage::Batch(batch) => {
                let (ops, surface_state, releases) = batch.upload(renderer);
                if let Some(state) = surface_state {
                    merge_surface_state(&mut self.pending_surface, state);
                }
                tree.apply(ops, now, renderer);
                tree.release_when_unused(releases);
                self.dirty = true;
            }
        }
        if self.paused && self.has_presented {
            tree.discard_unseen(renderer);
        }
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use geometry::TRANSPARENT;
    use graphics::{ImageId, RecordingRenderer};
    use view::{ImageUpload, NodeKey, RenderContent, RenderOp};
    use windowing::{
        SurfaceGeometry,
        dpi::{LogicalSize, ScaleFactor},
    };

    use super::*;
    use crate::RenderBatch;

    #[test]
    fn a_hidden_window_draws_once_to_map_then_waits_for_visibility() {
        use RenderMessage::{Paused, Viewport};

        let viewport = SurfaceGeometry {
            size: LogicalSize::new(640, 480),
            scale: ScaleFactor::IDENTITY,
        };
        for messages in [
            [Viewport(viewport), Paused(true)],
            [Paused(true), Viewport(viewport)],
        ] {
            let mut inbox = RenderInbox::default();
            let mut tree = RenderTree::default();
            let mut renderer = RecordingRenderer::default();
            for message in messages {
                let _ = inbox.receive(message, &mut tree, &mut renderer, Duration::ZERO);
            }
            assert!(inbox.wants_frame(&tree));
            tree.prepare(Duration::ZERO, &mut renderer);
            assert!(
                inbox.wants_frame(&tree),
                "a frame that failed does not map the window"
            );
            inbox.has_presented = true;
            assert!(!inbox.wants_frame(&tree));
            let _ = inbox.receive(Paused(false), &mut tree, &mut renderer, Duration::ZERO);
            assert!(inbox.wants_frame(&tree));
        }
    }

    #[test]
    fn a_wait_applies_the_messages_that_arrive_and_ends_at_a_shutdown() {
        let mut inbox = RenderInbox::default();
        let mut tree = RenderTree::default();
        let mut renderer = RecordingRenderer::default();
        let (sender, receiver) = crossbeam_channel::unbounded();
        let start = Instant::now();
        let mut wait =
            |limit| inbox.drain_until(start + limit, &receiver, &mut tree, &mut renderer, start);
        let _ = sender.send(RenderMessage::AnimationFrames(true));
        assert!(wait(Duration::ZERO).is_continue());
        let _ = sender.send(RenderMessage::Paused(true));
        let _ = sender.send(RenderMessage::Shutdown);
        assert!(wait(Duration::from_secs(60)).is_break());
        assert!(inbox.ui_waits_for_frames && inbox.paused);
    }

    #[test]
    fn a_hidden_window_keeps_only_what_its_next_frame_draws() {
        let mut inbox = RenderInbox {
            has_viewport: true,
            has_presented: true,
            paused: true,
            ..RenderInbox::default()
        };
        let mut tree = RenderTree::default();
        let mut renderer = RecordingRenderer::default();
        let root = NodeKey(1);
        for update in 0..50_u64 {
            let image = ImageId(update);
            let batch = RenderBatch {
                ops: vec![
                    RenderOp::SetRoot(root),
                    RenderOp::Content(root, RenderContent::Image(image)),
                ],
                text_uploads: Vec::new(),
                text_releases: Vec::new(),
                images: vec![ImageUpload {
                    id: image,
                    width: 1,
                    height: 1,
                    rgba: vec![0; 4],
                }],
                image_releases: update.checked_sub(1).map(ImageId).into_iter().collect(),
                surface: None,
            };
            let _ = inbox.receive(
                RenderMessage::Batch(Box::new(batch)),
                &mut tree,
                &mut renderer,
                Duration::ZERO,
            );
        }
        assert_eq!(renderer.image_count(), 1);
    }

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
}
