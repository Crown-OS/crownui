use super::*;
use winit::event::{DeviceId, Touch};

const SCALE: ScaleFactor = ScaleFactor::from_120ths(150);

#[test]
fn mouse_button_and_wheel_use_last_scaled_cursor() {
    let mut state = Input::default();
    let device_id = DeviceId::dummy();
    state.translate(
        Event::CursorMoved {
            device_id,
            position: PhysicalPosition::new(250., 125.),
        },
        SCALE,
    );
    let press = state.translate(
        Event::MouseInput {
            device_id,
            state: ElementState::Pressed,
            button: MouseButton::Right,
        },
        SCALE,
    );
    assert!(
        matches!(press, Some(WindowEvent::PointerDown(pointer)) if pointer.position == Point::new(200.,100.) && pointer.button == Some(PointerButton::Secondary))
    );
    for (delta, expected, stop, phase) in [
        (
            MouseScrollDelta::LineDelta(1., -2.),
            WheelDelta::Lines(Vector::new(-1., 2.)),
            false,
            TouchPhase::Moved,
        ),
        (
            MouseScrollDelta::PixelDelta(PhysicalPosition::new(-20., 10.)),
            WheelDelta::Pixels(Vector::new(16., -8.)),
            false,
            TouchPhase::Moved,
        ),
        (
            MouseScrollDelta::PixelDelta(PhysicalPosition::default()),
            WheelDelta::Pixels(Vector::ZERO),
            true,
            TouchPhase::Ended,
        ),
    ] {
        let event = state.translate(
            Event::MouseWheel {
                device_id,
                delta,
                phase,
            },
            SCALE,
        );
        assert!(
            matches!(event, Some(WindowEvent::Wheel(wheel)) if wheel.delta == expected && wheel.stop == stop && wheel.position == Point::new(200.,100.))
        );
    }
}

#[test]
fn simultaneous_touch_contacts_retain_ids_across_cancel_and_release() {
    let mut state = Input::default();
    let mut send = |id, phase| {
        state.translate(
            Event::Touch(Touch {
                device_id: DeviceId::dummy(),
                phase,
                location: PhysicalPosition::new(25., 50.),
                force: None,
                id,
            }),
            SCALE,
        )
    };
    for id in 0..2 {
        assert!(
            matches!(send(id, TouchPhase::Started), Some(WindowEvent::PointerDown(pointer)) if pointer.pointer_id == PointerId(id + 1) && pointer.position == Point::new(20.,40.))
        );
    }
    assert!(
        matches!(send(0, TouchPhase::Cancelled), Some(WindowEvent::PointerCancel(pointer)) if pointer.pointer_id == PointerId(1))
    );
    assert!(
        matches!(send(1, TouchPhase::Ended), Some(WindowEvent::PointerUp(pointer)) if pointer.pointer_id == PointerId(2))
    );
}

#[test]
fn ime_preserves_unicode_byte_offsets_and_commits_once() {
    let mut state = Input::default();
    let cursor = Some((0, 3));
    assert_eq!(
        state.translate(Event::Ime(Ime::Preedit("あ".into(), cursor)), SCALE),
        Some(WindowEvent::TextInput(TextInputEvent::Preedit {
            text: "あ".into(),
            cursor
        }))
    );
    assert_eq!(
        state.translate(Event::Ime(Ime::Commit("あ".into())), SCALE),
        Some(WindowEvent::TextInput(TextInputEvent::Commit("あ".into())))
    );
    assert!(!matches!(
        state.translate(Event::Ime(Ime::Disabled), SCALE),
        Some(WindowEvent::TextInput(TextInputEvent::Commit(_)))
    ));
}
