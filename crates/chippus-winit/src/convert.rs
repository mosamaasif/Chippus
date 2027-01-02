//! Conversion helpers translating `winit 0.30` input and cursor types into
//! platform-agnostic `chippus::platform` types.

use chippus::platform::{CursorIcon, ElementState, KeyCode, Modifiers, MouseButton, ScrollDelta};
use winit::event::{
    ElementState as WinitElementState, MouseButton as WinitMouseButton, MouseScrollDelta,
};
use winit::keyboard::{Key, KeyCode as WinitKeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::CursorIcon as WinitCursorIcon;

/// Converts a `winit` physical key into a `chippus` [`KeyCode`].
pub(crate) fn physical_key(key: PhysicalKey) -> Option<KeyCode> {
    let PhysicalKey::Code(code) = key else {
        return None;
    };

    Some(match code {
        WinitKeyCode::Digit0 => KeyCode::Key0,
        WinitKeyCode::Digit1 => KeyCode::Key1,
        WinitKeyCode::Digit2 => KeyCode::Key2,
        WinitKeyCode::Digit3 => KeyCode::Key3,
        WinitKeyCode::Digit4 => KeyCode::Key4,
        WinitKeyCode::Digit5 => KeyCode::Key5,
        WinitKeyCode::Digit6 => KeyCode::Key6,
        WinitKeyCode::Digit7 => KeyCode::Key7,
        WinitKeyCode::Digit8 => KeyCode::Key8,
        WinitKeyCode::Digit9 => KeyCode::Key9,
        WinitKeyCode::KeyA => KeyCode::A,
        WinitKeyCode::KeyB => KeyCode::B,
        WinitKeyCode::KeyC => KeyCode::C,
        WinitKeyCode::KeyD => KeyCode::D,
        WinitKeyCode::KeyE => KeyCode::E,
        WinitKeyCode::KeyF => KeyCode::F,
        WinitKeyCode::KeyG => KeyCode::G,
        WinitKeyCode::KeyH => KeyCode::H,
        WinitKeyCode::KeyI => KeyCode::I,
        WinitKeyCode::KeyJ => KeyCode::J,
        WinitKeyCode::KeyK => KeyCode::K,
        WinitKeyCode::KeyL => KeyCode::L,
        WinitKeyCode::KeyM => KeyCode::M,
        WinitKeyCode::KeyN => KeyCode::N,
        WinitKeyCode::KeyO => KeyCode::O,
        WinitKeyCode::KeyP => KeyCode::P,
        WinitKeyCode::KeyQ => KeyCode::Q,
        WinitKeyCode::KeyR => KeyCode::R,
        WinitKeyCode::KeyS => KeyCode::S,
        WinitKeyCode::KeyT => KeyCode::T,
        WinitKeyCode::KeyU => KeyCode::U,
        WinitKeyCode::KeyV => KeyCode::V,
        WinitKeyCode::KeyW => KeyCode::W,
        WinitKeyCode::KeyX => KeyCode::X,
        WinitKeyCode::KeyY => KeyCode::Y,
        WinitKeyCode::KeyZ => KeyCode::Z,
        WinitKeyCode::Escape => KeyCode::Escape,
        WinitKeyCode::Enter => KeyCode::Enter,
        WinitKeyCode::Tab => KeyCode::Tab,
        WinitKeyCode::Backspace => KeyCode::Backspace,
        WinitKeyCode::Delete => KeyCode::Delete,
        WinitKeyCode::Space => KeyCode::Space,
        WinitKeyCode::Insert => KeyCode::Insert,
        WinitKeyCode::Home => KeyCode::Home,
        WinitKeyCode::End => KeyCode::End,
        WinitKeyCode::PageUp => KeyCode::PageUp,
        WinitKeyCode::PageDown => KeyCode::PageDown,
        WinitKeyCode::ArrowUp => KeyCode::ArrowUp,
        WinitKeyCode::ArrowDown => KeyCode::ArrowDown,
        WinitKeyCode::ArrowLeft => KeyCode::ArrowLeft,
        WinitKeyCode::ArrowRight => KeyCode::ArrowRight,
        WinitKeyCode::F1 => KeyCode::F1,
        WinitKeyCode::F2 => KeyCode::F2,
        WinitKeyCode::F3 => KeyCode::F3,
        WinitKeyCode::F4 => KeyCode::F4,
        WinitKeyCode::F5 => KeyCode::F5,
        WinitKeyCode::F6 => KeyCode::F6,
        WinitKeyCode::F7 => KeyCode::F7,
        WinitKeyCode::F8 => KeyCode::F8,
        WinitKeyCode::F9 => KeyCode::F9,
        WinitKeyCode::F10 => KeyCode::F10,
        WinitKeyCode::F11 => KeyCode::F11,
        WinitKeyCode::F12 => KeyCode::F12,
        WinitKeyCode::Minus => KeyCode::Minus,
        WinitKeyCode::Equal => KeyCode::Equal,
        WinitKeyCode::BracketLeft => KeyCode::BracketLeft,
        WinitKeyCode::BracketRight => KeyCode::BracketRight,
        WinitKeyCode::Backslash => KeyCode::Backslash,
        WinitKeyCode::Semicolon => KeyCode::Semicolon,
        WinitKeyCode::Quote => KeyCode::Quote,
        WinitKeyCode::Comma => KeyCode::Comma,
        WinitKeyCode::Period => KeyCode::Period,
        WinitKeyCode::Slash => KeyCode::Slash,
        WinitKeyCode::Backquote => KeyCode::Backquote,
        _ => return None,
    })
}

/// Converts a `winit` logical key into a `chippus` [`KeyCode`].
pub(crate) fn logical_key(key: &Key) -> Option<KeyCode> {
    Some(match key.as_ref() {
        Key::Named(named) => match named {
            NamedKey::Escape => KeyCode::Escape,
            NamedKey::Enter => KeyCode::Enter,
            NamedKey::Tab => KeyCode::Tab,
            NamedKey::Backspace => KeyCode::Backspace,
            NamedKey::Delete => KeyCode::Delete,
            NamedKey::Space => KeyCode::Space,
            NamedKey::Insert => KeyCode::Insert,
            NamedKey::Home => KeyCode::Home,
            NamedKey::End => KeyCode::End,
            NamedKey::PageUp => KeyCode::PageUp,
            NamedKey::PageDown => KeyCode::PageDown,
            NamedKey::ArrowUp => KeyCode::ArrowUp,
            NamedKey::ArrowDown => KeyCode::ArrowDown,
            NamedKey::ArrowLeft => KeyCode::ArrowLeft,
            NamedKey::ArrowRight => KeyCode::ArrowRight,
            NamedKey::F1 => KeyCode::F1,
            NamedKey::F2 => KeyCode::F2,
            NamedKey::F3 => KeyCode::F3,
            NamedKey::F4 => KeyCode::F4,
            NamedKey::F5 => KeyCode::F5,
            NamedKey::F6 => KeyCode::F6,
            NamedKey::F7 => KeyCode::F7,
            NamedKey::F8 => KeyCode::F8,
            NamedKey::F9 => KeyCode::F9,
            NamedKey::F10 => KeyCode::F10,
            NamedKey::F11 => KeyCode::F11,
            NamedKey::F12 => KeyCode::F12,
            _ => return None,
        },
        Key::Character(ch) => match ch {
            "0" => KeyCode::Key0,
            "1" => KeyCode::Key1,
            "2" => KeyCode::Key2,
            "3" => KeyCode::Key3,
            "4" => KeyCode::Key4,
            "5" => KeyCode::Key5,
            "6" => KeyCode::Key6,
            "7" => KeyCode::Key7,
            "8" => KeyCode::Key8,
            "9" => KeyCode::Key9,
            "a" | "A" => KeyCode::A,
            "b" | "B" => KeyCode::B,
            "c" | "C" => KeyCode::C,
            "d" | "D" => KeyCode::D,
            "e" | "E" => KeyCode::E,
            "f" | "F" => KeyCode::F,
            "g" | "G" => KeyCode::G,
            "h" | "H" => KeyCode::H,
            "i" | "I" => KeyCode::I,
            "j" | "J" => KeyCode::J,
            "k" | "K" => KeyCode::K,
            "l" | "L" => KeyCode::L,
            "m" | "M" => KeyCode::M,
            "n" | "N" => KeyCode::N,
            "o" | "O" => KeyCode::O,
            "p" | "P" => KeyCode::P,
            "q" | "Q" => KeyCode::Q,
            "r" | "R" => KeyCode::R,
            "s" | "S" => KeyCode::S,
            "t" | "T" => KeyCode::T,
            "u" | "U" => KeyCode::U,
            "v" | "V" => KeyCode::V,
            "w" | "W" => KeyCode::W,
            "x" | "X" => KeyCode::X,
            "y" | "Y" => KeyCode::Y,
            "z" | "Z" => KeyCode::Z,
            " " => KeyCode::Space,
            "-" => KeyCode::Minus,
            "=" => KeyCode::Equal,
            "[" => KeyCode::BracketLeft,
            "]" => KeyCode::BracketRight,
            "\\" => KeyCode::Backslash,
            ";" => KeyCode::Semicolon,
            "'" => KeyCode::Quote,
            "," => KeyCode::Comma,
            "." => KeyCode::Period,
            "/" => KeyCode::Slash,
            "`" => KeyCode::Backquote,
            _ => return None,
        },
        Key::Unidentified(_) | Key::Dead(_) => return None,
    })
}

/// Converts a `winit` press/release state into a `chippus` [`ElementState`].
pub(crate) fn element_state(state: WinitElementState) -> ElementState {
    match state {
        WinitElementState::Pressed => ElementState::Pressed,
        WinitElementState::Released => ElementState::Released,
    }
}

/// Converts a `winit` mouse button into a `chippus` [`MouseButton`].
pub(crate) fn mouse_button(button: WinitMouseButton) -> Option<MouseButton> {
    Some(match button {
        WinitMouseButton::Left => MouseButton::Primary,
        WinitMouseButton::Right => MouseButton::Secondary,
        WinitMouseButton::Middle => MouseButton::Middle,
        WinitMouseButton::Back => MouseButton::Back,
        WinitMouseButton::Forward => MouseButton::Forward,
        WinitMouseButton::Other(_) => return None,
    })
}

/// Converts `winit` modifier flags into a `chippus` [`Modifiers`].
pub(crate) fn modifiers(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        ctrl: state.control_key(),
        alt: state.alt_key(),
        logo: state.super_key(),
    }
}

/// Returns a positive, finite scale factor, falling back to `1.0` if invalid.
pub(crate) fn safe_scale_factor(scale_factor: f64) -> f64 {
    if scale_factor.is_finite() && scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    }
}

/// Converts a `winit` scroll delta, scaling pixel deltas into logical units.
pub(crate) fn scroll_delta(delta: MouseScrollDelta, scale_factor: f64) -> ScrollDelta {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => ScrollDelta::Lines { x, y },
        MouseScrollDelta::PixelDelta(position) => {
            let scale = safe_scale_factor(scale_factor);
            ScrollDelta::Pixels {
                x: (position.x / scale) as f32,
                y: (position.y / scale) as f32,
            }
        }
    }
}

/// Maps a `chippus` [`CursorIcon`] to a `winit` cursor icon, or `None` to hide it.
pub(crate) fn cursor_icon(cursor: CursorIcon) -> Option<WinitCursorIcon> {
    Some(match cursor {
        CursorIcon::Default => WinitCursorIcon::Default,
        CursorIcon::PointingHand => WinitCursorIcon::Pointer,
        CursorIcon::Text => WinitCursorIcon::Text,
        CursorIcon::ResizeHorizontal => WinitCursorIcon::EwResize,
        CursorIcon::ResizeVertical => WinitCursorIcon::NsResize,
        CursorIcon::ResizeNwSe => WinitCursorIcon::NwseResize,
        CursorIcon::ResizeNeSw => WinitCursorIcon::NeswResize,
        CursorIcon::Grab => WinitCursorIcon::Grab,
        CursorIcon::Grabbing => WinitCursorIcon::Grabbing,
        CursorIcon::Crosshair => WinitCursorIcon::Crosshair,
        CursorIcon::NotAllowed => WinitCursorIcon::NotAllowed,
        CursorIcon::None => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::PhysicalPosition;
    use winit::keyboard::NativeKeyCode;

    #[test]
    fn converts_physical_keys() {
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::Digit0)),
            Some(KeyCode::Key0)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::Digit9)),
            Some(KeyCode::Key9)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::KeyA)),
            Some(KeyCode::A)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::KeyZ)),
            Some(KeyCode::Z)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::Escape)),
            Some(KeyCode::Escape)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::F12)),
            Some(KeyCode::F12)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::Backquote)),
            Some(KeyCode::Backquote)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::BracketLeft)),
            Some(KeyCode::BracketLeft)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::BracketRight)),
            Some(KeyCode::BracketRight)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::Backslash)),
            Some(KeyCode::Backslash)
        );
        assert_eq!(
            physical_key(PhysicalKey::Code(WinitKeyCode::ShiftLeft)),
            None
        );
        assert_eq!(
            physical_key(PhysicalKey::Unidentified(NativeKeyCode::Unidentified)),
            None
        );
    }

    #[test]
    fn converts_logical_keys() {
        assert_eq!(logical_key(&Key::Named(NamedKey::Enter)), Some(KeyCode::Enter));
        assert_eq!(
            logical_key(&Key::Named(NamedKey::ArrowUp)),
            Some(KeyCode::ArrowUp)
        );
        assert_eq!(
            logical_key(&Key::Named(NamedKey::PageDown)),
            Some(KeyCode::PageDown)
        );
        assert_eq!(logical_key(&Key::Named(NamedKey::F1)), Some(KeyCode::F1));
        assert_eq!(logical_key(&Key::Named(NamedKey::Shift)), None);

        assert_eq!(
            logical_key(&Key::Character("q".into())),
            Some(KeyCode::Q)
        );
        assert_eq!(
            logical_key(&Key::Character("Q".into())),
            Some(KeyCode::Q)
        );
        assert_eq!(
            logical_key(&Key::Character("4".into())),
            Some(KeyCode::Key4)
        );
        assert_eq!(
            logical_key(&Key::Character(" ".into())),
            Some(KeyCode::Space)
        );
        assert_eq!(
            logical_key(&Key::Character("/".into())),
            Some(KeyCode::Slash)
        );
        assert_eq!(logical_key(&Key::Character("é".into())), None);
        assert_eq!(logical_key(&Key::Dead(Some('^'))), None);
    }

    #[test]
    fn converts_element_state_and_mouse_buttons() {
        assert_eq!(
            element_state(WinitElementState::Pressed),
            ElementState::Pressed
        );
        assert_eq!(
            element_state(WinitElementState::Released),
            ElementState::Released
        );

        assert_eq!(
            mouse_button(WinitMouseButton::Left),
            Some(MouseButton::Primary)
        );
        assert_eq!(
            mouse_button(WinitMouseButton::Right),
            Some(MouseButton::Secondary)
        );
        assert_eq!(
            mouse_button(WinitMouseButton::Middle),
            Some(MouseButton::Middle)
        );
        assert_eq!(
            mouse_button(WinitMouseButton::Back),
            Some(MouseButton::Back)
        );
        assert_eq!(
            mouse_button(WinitMouseButton::Forward),
            Some(MouseButton::Forward)
        );
        assert_eq!(mouse_button(WinitMouseButton::Other(8)), None);
    }

    #[test]
    fn converts_modifiers() {
        assert_eq!(modifiers(ModifiersState::empty()), Modifiers::default());

        let state = ModifiersState::SHIFT | ModifiersState::CONTROL;
        assert_eq!(
            modifiers(state),
            Modifiers {
                shift: true,
                ctrl: true,
                alt: false,
                logo: false,
            }
        );

        let all = ModifiersState::SHIFT
            | ModifiersState::CONTROL
            | ModifiersState::ALT
            | ModifiersState::SUPER;
        assert_eq!(
            modifiers(all),
            Modifiers {
                shift: true,
                ctrl: true,
                alt: true,
                logo: true,
            }
        );
    }

    #[test]
    fn converts_scroll_delta_with_dpi_scaling() {
        assert_eq!(
            scroll_delta(MouseScrollDelta::LineDelta(1.5, -2.0), 2.0),
            ScrollDelta::Lines { x: 1.5, y: -2.0 }
        );
        assert_eq!(
            scroll_delta(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(30.0, -60.0)),
                2.0
            ),
            ScrollDelta::Pixels { x: 15.0, y: -30.0 }
        );
        assert_eq!(
            scroll_delta(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(12.0, -24.0)),
                0.0
            ),
            ScrollDelta::Pixels { x: 12.0, y: -24.0 }
        );
        assert_eq!(
            scroll_delta(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(10.0, 20.0)),
                f64::NAN
            ),
            ScrollDelta::Pixels { x: 10.0, y: 20.0 }
        );
    }

    #[test]
    fn converts_cursor_icons() {
        assert_eq!(
            cursor_icon(CursorIcon::Default),
            Some(WinitCursorIcon::Default)
        );
        assert_eq!(
            cursor_icon(CursorIcon::PointingHand),
            Some(WinitCursorIcon::Pointer)
        );
        assert_eq!(cursor_icon(CursorIcon::Text), Some(WinitCursorIcon::Text));
        assert_eq!(
            cursor_icon(CursorIcon::ResizeHorizontal),
            Some(WinitCursorIcon::EwResize)
        );
        assert_eq!(
            cursor_icon(CursorIcon::ResizeVertical),
            Some(WinitCursorIcon::NsResize)
        );
        assert_eq!(
            cursor_icon(CursorIcon::ResizeNwSe),
            Some(WinitCursorIcon::NwseResize)
        );
        assert_eq!(
            cursor_icon(CursorIcon::ResizeNeSw),
            Some(WinitCursorIcon::NeswResize)
        );
        assert_eq!(cursor_icon(CursorIcon::Grab), Some(WinitCursorIcon::Grab));
        assert_eq!(
            cursor_icon(CursorIcon::Grabbing),
            Some(WinitCursorIcon::Grabbing)
        );
        assert_eq!(
            cursor_icon(CursorIcon::Crosshair),
            Some(WinitCursorIcon::Crosshair)
        );
        assert_eq!(
            cursor_icon(CursorIcon::NotAllowed),
            Some(WinitCursorIcon::NotAllowed)
        );
        assert_eq!(cursor_icon(CursorIcon::None), None);
    }
}
