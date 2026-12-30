use input::{Key, KeyboardEvent, Modifiers, NamedKey, PhysicalKey};
use winit::{
    event::{ElementState, KeyEvent},
    keyboard::{Key as WinitKey, ModifiersState, NamedKey as Name, PhysicalKey as Code},
};

pub(super) fn modifiers(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift_key: state.shift_key(),
        ctrl_key: state.control_key(),
        alt_key: state.alt_key(),
        meta_key: state.super_key(),
    }
}

// Winit on Android sends key events without separate modifier updates.
#[cfg(any(target_os = "android", test))]
pub(super) fn update_modifiers(modifiers: &mut Modifiers, key: Name, state: ElementState) {
    let held = state == ElementState::Pressed;
    match key {
        Name::Shift => modifiers.shift_key = held,
        Name::Super | Name::Meta => modifiers.meta_key = held,
        Name::Control => modifiers.ctrl_key = held,
        Name::Alt => modifiers.alt_key = held,
        _ => {}
    }
}

pub(super) fn keyboard(event: KeyEvent, modifiers: Modifiers) -> KeyboardEvent {
    KeyboardEvent {
        key: logical(&event.logical_key),
        code: physical(event.physical_key),
        modifiers,
        repeat: event.repeat,
        text: event
            .text
            .filter(|_| event.state == ElementState::Pressed)
            .map(String::from),
    }
}

#[cfg(not(target_os = "android"))]
fn physical(code: Code) -> PhysicalKey {
    use winit::platform::scancode::PhysicalKeyExtScancode;
    PhysicalKey(code.to_scancode().unwrap_or_default())
}

#[cfg(target_os = "android")]
fn physical(code: Code) -> PhysicalKey {
    // Android supplies key codes instead of platform scan codes through winit.
    use winit::keyboard::NativeKeyCode;
    PhysicalKey(match code {
        Code::Code(code) => code as u32,
        Code::Unidentified(NativeKeyCode::Android(value)) => value,
        _ => 0,
    })
}

fn logical(key: &WinitKey) -> Key {
    match key {
        WinitKey::Character(text) => text
            .chars()
            .next()
            .map_or(Key::Unidentified, Key::Character),
        WinitKey::Named(name) => Key::Named(match name {
            Name::Super | Name::Meta => NamedKey::Meta,
            Name::Enter => NamedKey::Enter,
            Name::Tab => NamedKey::Tab,
            Name::Space => NamedKey::Space,
            Name::Backspace => NamedKey::Backspace,
            Name::Delete => NamedKey::Delete,
            Name::Escape => NamedKey::Escape,
            Name::ArrowUp => NamedKey::ArrowUp,
            Name::ArrowDown => NamedKey::ArrowDown,
            Name::ArrowLeft => NamedKey::ArrowLeft,
            Name::ArrowRight => NamedKey::ArrowRight,
            Name::Home => NamedKey::Home,
            Name::End => NamedKey::End,
            Name::PageUp => NamedKey::PageUp,
            Name::PageDown => NamedKey::PageDown,
            Name::Insert => NamedKey::Insert,
            Name::Shift => NamedKey::Shift,
            Name::Control => NamedKey::Control,
            Name::Alt => NamedKey::Alt,
            Name::CapsLock => NamedKey::CapsLock,
            Name::ContextMenu => NamedKey::ContextMenu,
            Name::PrintScreen => NamedKey::PrintScreen,
            name if (Name::F1..=Name::F24).contains(name) => {
                NamedKey::F((*name as u32 - Name::F1 as u32 + 1) as u8)
            }
            _ => return Key::Unidentified,
        }),
        _ => Key::Unidentified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_modifiers_release_independently() {
        let mut held = Modifiers::NONE;
        update_modifiers(&mut held, Name::Shift, ElementState::Pressed);
        update_modifiers(&mut held, Name::Control, ElementState::Pressed);
        update_modifiers(&mut held, Name::Shift, ElementState::Released);
        assert!(held.ctrl_key && !held.shift_key);
    }

    #[test]
    fn layout_characters_and_shortcut_keys() {
        assert_eq!(
            logical(&WinitKey::Character("å".into())),
            Key::Character('å')
        );
        for (name, expected) in [
            (Name::Super, NamedKey::Meta),
            (Name::ArrowLeft, NamedKey::ArrowLeft),
            (Name::F1, NamedKey::F(1)),
            (Name::F24, NamedKey::F(24)),
        ] {
            assert_eq!(logical(&WinitKey::Named(name)), Key::Named(expected));
        }
        assert_eq!(logical(&WinitKey::Named(Name::F25)), Key::Unidentified);
        let held = modifiers(ModifiersState::SUPER | ModifiersState::SHIFT);
        assert!(held.shift_key && held.meta_key && !held.alt_key && !held.ctrl_key);
    }
}
