use std::sync::mpsc::Receiver;

use sctk::{
    data_device_manager::data_source::DragSource as WaylandDragSource,
    reexports::client::protocol::wl_data_source::WlDataSource,
};

use super::{dnd_action::to_wayland_actions, drag_icon::DragIconSurface};
use crate::{
    DndAction, DragOutcome, DragSource, WindowEvent, WindowId, wayland::event_loop::WaylandPlatform,
};

/// A drag this client started, alive until the compositor reports how it ended.
pub(crate) struct ActiveDrag {
    window: WindowId,
    source: WaylandDragSource,
    items: Vec<(String, Vec<u8>)>,
    _icon: Option<DragIconSurface>,
    pub(crate) action: DndAction,
    pub(super) writes: Vec<Receiver<()>>,
}

impl ActiveDrag {
    pub(crate) fn is(&self, source: &WlDataSource) -> bool {
        self.source.inner() == source
    }

    pub(crate) fn bytes(&self, mime_type: &str) -> Option<&[u8]> {
        self.items
            .iter()
            .find(|(offered, _)| offered == mime_type)
            .map(|(_, bytes)| bytes.as_slice())
    }
}

impl WaylandPlatform {
    /// Starts dragging `source` out of `window` with the compositor drawing its icon; needs a
    /// held pointer button, otherwise the compositor cancels it at once.
    pub fn start_drag(&mut self, window: WindowId, source: DragSource) {
        let device = self
            .seats
            .iter()
            .find_map(|devices| devices.data_device.as_ref());
        let (Some(manager), Some(device), Some(origin)) = (
            self.standard.data_device.as_ref(),
            device,
            self.windows.get(&window),
        ) else {
            self.push_window_event(window, WindowEvent::DragEnded(DragOutcome::Cancelled));
            return;
        };
        let drag_source = manager.create_drag_and_drop_source(
            &self.queue_handle,
            source.items.iter().map(|(mime_type, _)| mime_type.as_str()),
            to_wayland_actions(source.actions),
        );
        let icon = source
            .icon
            .as_ref()
            .and_then(|icon| DragIconSurface::new(self, icon));
        drag_source.start_drag(
            device,
            origin.wl_surface(),
            icon.as_ref().map(DragIconSurface::surface),
            self.input_serial,
        );
        if let Some(icon) = &icon {
            icon.present();
        }
        self.drag = Some(ActiveDrag {
            window,
            source: drag_source,
            items: source.items,
            writes: Vec::new(),
            _icon: icon,
            action: source.actions.iter().next().unwrap_or_default(),
        });
    }

    /// Ends the drag that `source` belongs to, if it is the current one.
    pub(crate) fn end_drag(&mut self, source: &WlDataSource, outcome: DragOutcome) {
        if let Some(drag) = self.drag.take_if(|drag| drag.is(source)) {
            let outcome = checked_outcome(outcome, &drag.writes);
            self.push_window_event(drag.window, WindowEvent::DragEnded(outcome));
        }
    }
}

/// A finished move lets the source delete its original. EOF alone does not prove
/// that a writer sent all the bytes before its deadline.
fn checked_outcome(outcome: DragOutcome, writes: &[Receiver<()>]) -> DragOutcome {
    if outcome == DragOutcome::Dropped(DndAction::Move)
        && (writes.is_empty() || writes.iter().any(|write| write.try_recv().is_err()))
    {
        return DragOutcome::Cancelled;
    }
    outcome
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn a_move_requires_every_write_to_complete() -> anyhow::Result<()> {
        let moved = DragOutcome::Dropped(DndAction::Move);
        let (writer, pending) = mpsc::channel();
        assert_eq!(checked_outcome(moved, &[]), DragOutcome::Cancelled);
        assert_eq!(checked_outcome(moved, &[pending]), DragOutcome::Cancelled);
        drop(writer);
        let (writer, failed) = mpsc::channel();
        drop(writer);
        let (writer, complete) = mpsc::channel();
        writer.send(())?;
        assert_eq!(
            checked_outcome(moved, &[complete, failed]),
            DragOutcome::Cancelled
        );
        let (writer, complete) = mpsc::channel();
        writer.send(())?;
        assert_eq!(checked_outcome(moved, &[complete]), moved);
        Ok(())
    }
}
