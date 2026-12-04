use std::{collections::HashMap, time::Duration};

use geometry::{Point, Vector};
use input::{PointerEvent, PointerId, PointerType, WheelDelta, WheelEvent, WheelSource};
use sctk::{
    reexports::client::{
        Connection, QueueHandle,
        protocol::wl_pointer::{AxisSource, WlPointer},
    },
    seat::pointer::{
        AxisScroll, PointerEvent as SctkPointerEvent, PointerEventKind, PointerHandler,
    },
};

use super::keymap::{pointer_button_from_evdev, sctk_cursor};
use crate::{
    WindowEvent,
    wayland::{event_loop::WaylandPlatform, window::surface_window_id},
};

const STEPS_PER_LINE: f32 = 120.0;

/// The axis events of one pointer frame, merged; `wl_pointer` reports the source, the deltas and
/// the stop as separate events in one frame.
#[derive(Default)]
struct FrameAxis {
    horizontal: AxisScroll,
    vertical: AxisScroll,
    source: Option<AxisSource>,
    timestamp: Duration,
    position: Point,
}

impl FrameAxis {
    fn merge(
        &mut self,
        horizontal: &AxisScroll,
        vertical: &AxisScroll,
        source: Option<AxisSource>,
        time: Duration,
        position: Point,
    ) {
        self.position = position;
        self.horizontal.absolute += horizontal.absolute;
        self.horizontal.discrete += horizontal.discrete;
        self.horizontal.value120 += horizontal.value120;
        self.horizontal.stop |= horizontal.stop;
        self.vertical.absolute += vertical.absolute;
        self.vertical.discrete += vertical.discrete;
        self.vertical.value120 += vertical.value120;
        self.vertical.stop |= vertical.stop;
        if source.is_some() {
            self.source = source;
        }
        if time > Duration::ZERO {
            self.timestamp = time;
        }
    }

    fn is_scrolling(&self) -> bool {
        !self.horizontal.is_none() || !self.vertical.is_none()
    }
}

fn wheel_source(source: AxisSource) -> WheelSource {
    match source {
        AxisSource::Wheel | AxisSource::WheelTilt => WheelSource::Wheel,
        AxisSource::Finger => WheelSource::Finger,
        AxisSource::Continuous => WheelSource::Continuous,
        _ => WheelSource::Wheel,
    }
}

fn wheel_delta(horizontal: &AxisScroll, vertical: &AxisScroll) -> WheelDelta {
    if horizontal.value120 != 0 || vertical.value120 != 0 {
        WheelDelta::Lines(Vector::new(
            horizontal.value120 as f32 / STEPS_PER_LINE,
            vertical.value120 as f32 / STEPS_PER_LINE,
        ))
    } else if horizontal.discrete != 0 || vertical.discrete != 0 {
        WheelDelta::Lines(Vector::new(
            horizontal.discrete as f32,
            vertical.discrete as f32,
        ))
    } else {
        WheelDelta::Pixels(Vector::new(
            horizontal.absolute as f32,
            vertical.absolute as f32,
        ))
    }
}

fn event_time(kind: &PointerEventKind) -> Duration {
    let millis = match kind {
        PointerEventKind::Motion { time }
        | PointerEventKind::Press { time, .. }
        | PointerEventKind::Release { time, .. }
        | PointerEventKind::Axis { time, .. } => *time,
        PointerEventKind::Enter { .. } | PointerEventKind::Leave { .. } => 0,
    };
    Duration::from_millis(u64::from(millis))
}

impl WaylandPlatform {
    pub(crate) fn apply_cursor_changes(&mut self) {
        for (window_id, window) in &mut self.windows {
            let Some(icon) = window.take_cursor_change() else {
                continue;
            };
            self.seats
                .iter()
                .filter(|devices| devices.pointer_focus == Some(*window_id))
                .filter_map(|devices| devices.pointer.as_ref())
                .for_each(|pointer| {
                    let _ = pointer.set_cursor(&self.connection, sctk_cursor(icon));
                });
        }
    }

    fn pointer_event(&self, event: &SctkPointerEvent) -> PointerEvent {
        PointerEvent {
            pointer_id: PointerId::MOUSE,
            pointer_type: PointerType::Mouse,
            position: Point::new(event.position.0 as f32, event.position.1 as f32),
            button: match event.kind {
                PointerEventKind::Press { button, .. }
                | PointerEventKind::Release { button, .. } => {
                    Some(pointer_button_from_evdev(button))
                }
                _ => None,
            },
            modifiers: self.modifiers,
            timestamp: event_time(&event.kind),
        }
    }
}

impl PointerHandler for WaylandPlatform {
    fn pointer_frame(
        &mut self,
        connection: &Connection,
        _: &QueueHandle<Self>,
        pointer: &WlPointer,
        events: &[SctkPointerEvent],
    ) {
        let Some(seat_index) = self.seats.iter().position(|devices| {
            devices
                .pointer
                .as_ref()
                .is_some_and(|themed| themed.pointer() == pointer)
        }) else {
            return;
        };

        let mut axis_frames: HashMap<_, FrameAxis> = HashMap::new();
        for event in events {
            let window_id = surface_window_id(&event.surface);
            let pointer_event = self.pointer_event(event);
            let Some(window) = self.windows.get_mut(&window_id) else {
                continue;
            };
            let devices = &mut self.seats[seat_index];
            let window_event = match event.kind {
                PointerEventKind::Enter { .. } => {
                    devices.pointer_focus = Some(window_id);
                    if let Some(themed) = &devices.pointer {
                        let _ = themed.set_cursor(connection, sctk_cursor(window.cursor()));
                    }
                    WindowEvent::PointerEnter(pointer_event)
                }
                PointerEventKind::Leave { .. } => {
                    devices.pointer_focus = None;
                    WindowEvent::PointerLeave(pointer_event)
                }
                PointerEventKind::Motion { .. } => WindowEvent::PointerMove(pointer_event),
                PointerEventKind::Press { serial, .. } => {
                    self.input_serial = serial;
                    window.record_button_press(devices.seat.clone(), serial);
                    WindowEvent::PointerDown(pointer_event)
                }
                PointerEventKind::Release { .. } => WindowEvent::PointerUp(pointer_event),
                PointerEventKind::Axis {
                    ref horizontal,
                    ref vertical,
                    source,
                    ..
                } => {
                    if source.is_some() {
                        devices.last_axis_source = source;
                    }
                    let time = event_time(&event.kind);
                    axis_frames.entry(window_id).or_default().merge(
                        horizontal,
                        vertical,
                        source,
                        time,
                        pointer_event.position,
                    );
                    continue;
                }
            };
            self.push_window_event(window_id, window_event);
        }

        for (window_id, axis) in axis_frames {
            if !axis.is_scrolling() {
                continue;
            }
            let Some(seat) = self.seats.get(seat_index) else {
                continue;
            };
            let source = seat.last_axis_source.unwrap_or(AxisSource::Wheel);
            let position = axis.position;
            let modifiers = self.modifiers;
            self.push_window_event(
                window_id,
                WindowEvent::Wheel(WheelEvent {
                    delta: wheel_delta(&axis.horizontal, &axis.vertical),
                    position,
                    modifiers,
                    source: wheel_source(source),
                    stop: axis.horizontal.stop || axis.vertical.stop,
                    timestamp: axis.timestamp,
                }),
            );
        }
    }
}
