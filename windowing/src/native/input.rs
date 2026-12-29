use geometry::{Point, Vector};
use input::{
    AxisSource, Modifiers, PointerButton, PointerEvent, PointerId, PointerType, TextInputEvent,
    WheelDelta, WheelEvent,
};
use winit::{
    dpi::PhysicalPosition,
    event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent as Event},
};

use super::keyboard;
use crate::{Clock, SystemClock, WindowEvent, dpi::ScaleFactor};

#[derive(Default)]
pub(super) struct Input {
    cursor: Point,
    modifiers: Modifiers,
    clock: SystemClock,
}

impl Input {
    pub fn translate(&mut self, event: Event, scale: ScaleFactor) -> Option<WindowEvent> {
        let position = |physical: PhysicalPosition<f64>| {
            let logical = physical.to_logical::<f32>(scale.get());
            Point::new(logical.x, logical.y)
        };
        let timestamp = self.clock.now();
        let mut mouse = PointerEvent {
            timestamp,
            modifiers: self.modifiers,
            ..PointerEvent::mouse(self.cursor)
        };
        Some(match event {
            Event::Focused(focused) => {
                if !focused {
                    self.modifiers = Modifiers::NONE;
                }
                WindowEvent::Focused(focused)
            }
            Event::ModifiersChanged(state) => {
                self.modifiers = keyboard::modifiers(state.state());
                WindowEvent::ModifiersChanged(self.modifiers)
            }
            Event::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } => {
                #[cfg(target_os = "android")]
                if let winit::keyboard::Key::Named(key) = event.logical_key {
                    if key == winit::keyboard::NamedKey::BrowserBack {
                        return (event.state == ElementState::Released)
                            .then_some(WindowEvent::CloseRequested);
                    }
                    keyboard::update_modifiers(&mut self.modifiers, key, event.state);
                }
                match event.state {
                    ElementState::Pressed => {
                        WindowEvent::KeyDown(keyboard::keyboard(event, self.modifiers))
                    }
                    ElementState::Released => {
                        WindowEvent::KeyUp(keyboard::keyboard(event, self.modifiers))
                    }
                }
            }
            Event::Ime(Ime::Commit(text)) => WindowEvent::TextInput(TextInputEvent::Commit(text)),
            Event::Ime(Ime::Preedit(text, cursor)) => {
                WindowEvent::TextInput(TextInputEvent::Preedit { text, cursor })
            }
            Event::Ime(Ime::Disabled) => WindowEvent::TextInput(TextInputEvent::Preedit {
                text: String::new(),
                cursor: None,
            }),
            Event::CursorEntered { .. } => WindowEvent::PointerEnter(mouse),
            Event::CursorLeft { .. } => WindowEvent::PointerLeave(mouse),
            Event::CursorMoved {
                position: physical, ..
            } => {
                self.cursor = position(physical);
                mouse.position = self.cursor;
                WindowEvent::PointerMove(mouse)
            }
            Event::MouseInput { state, button, .. } => {
                mouse.button = Some(match button {
                    MouseButton::Left => PointerButton::Primary,
                    MouseButton::Right => PointerButton::Secondary,
                    MouseButton::Middle => PointerButton::Auxiliary,
                    MouseButton::Back => PointerButton::Back,
                    MouseButton::Forward => PointerButton::Forward,
                    MouseButton::Other(value) => PointerButton::Other(u32::from(value)),
                });
                match state {
                    ElementState::Pressed => WindowEvent::PointerDown(mouse),
                    ElementState::Released => WindowEvent::PointerUp(mouse),
                }
            }
            Event::Touch(touch) => {
                let pointer = PointerEvent {
                    pointer_type: PointerType::Touch,
                    pointer_id: PointerId(touch.id.saturating_add(1)),
                    position: position(touch.location),
                    button: (touch.phase != TouchPhase::Moved).then_some(PointerButton::Primary),
                    ..mouse
                };
                match touch.phase {
                    TouchPhase::Started => WindowEvent::PointerDown(pointer),
                    TouchPhase::Moved => WindowEvent::PointerMove(pointer),
                    TouchPhase::Ended => WindowEvent::PointerUp(pointer),
                    TouchPhase::Cancelled => WindowEvent::PointerCancel(pointer),
                }
            }
            Event::MouseWheel { delta, phase, .. } => {
                // Winit describes content motion. CrownUI uses the scroll offset.
                let (source, delta) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => {
                        (AxisSource::Wheel, WheelDelta::Lines(Vector::new(-x, -y)))
                    }
                    MouseScrollDelta::PixelDelta(pixels) => {
                        let logical = position(pixels);
                        (
                            AxisSource::Finger,
                            WheelDelta::Pixels(Vector::new(-logical.x, -logical.y)),
                        )
                    }
                };
                WindowEvent::Wheel(WheelEvent {
                    delta,
                    source,
                    stop: matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled)
                        && delta.to_pixels(1.0) == Vector::ZERO,
                    position: self.cursor,
                    modifiers: self.modifiers,
                    timestamp,
                })
            }
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests;
