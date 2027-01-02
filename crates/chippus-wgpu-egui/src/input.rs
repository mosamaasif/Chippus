use chippus::platform::{
    CursorIcon, ElementState, FrameContext, KeyCode, Modifiers, MouseButton, PlatformEvent,
    ScrollDelta,
};

/// Accumulates backend-agnostic [`PlatformEvent`]s and converts them into `egui 0.38` [`egui::RawInput`].
pub struct EguiInputState {
    events: Vec<egui::Event>,
    pointer_pos: Option<egui::Pos2>,
    modifiers: egui::Modifiers,
    focused: bool,
}

impl Default for EguiInputState {
    fn default() -> Self {
        Self {
            events: Vec::new(),
            pointer_pos: None,
            modifiers: egui::Modifiers::NONE,
            focused: true,
        }
    }
}

impl EguiInputState {
    pub fn push_event(&mut self, event: &PlatformEvent) {
        match event {
            PlatformEvent::Resized(_)
            | PlatformEvent::ScaleFactorChanged { .. }
            | PlatformEvent::CloseRequested => {}
            PlatformEvent::Focused(focused) => {
                self.focused = *focused;
                self.events.push(egui::Event::WindowFocused(*focused));
            }
            PlatformEvent::ModifiersChanged(modifiers) => {
                self.modifiers = map_modifiers(*modifiers);
                self.events
                    .push(egui::Event::ModifiersChanged(self.modifiers));
            }
            PlatformEvent::PointerMoved { x, y } => {
                let pos = egui::pos2(*x, *y);
                self.pointer_pos = Some(pos);
                self.events.push(egui::Event::PointerMoved(pos));
            }
            PlatformEvent::PointerButton { button, state } => {
                let pos = self.pointer_pos.unwrap_or(egui::Pos2::ZERO);
                self.events.push(egui::Event::PointerButton {
                    pos,
                    button: map_mouse_button(*button),
                    pressed: matches!(state, ElementState::Pressed),
                    modifiers: self.modifiers,
                });
            }
            PlatformEvent::PointerLeft => {
                self.pointer_pos = None;
                self.events.push(egui::Event::PointerGone);
            }
            PlatformEvent::MouseWheel(delta) => {
                let (unit, delta) = match *delta {
                    ScrollDelta::Lines { x, y } => (egui::MouseWheelUnit::Line, egui::vec2(x, y)),
                    ScrollDelta::Pixels { x, y } => (egui::MouseWheelUnit::Point, egui::vec2(x, y)),
                };
                self.events.push(egui::Event::MouseWheel {
                    unit,
                    delta,
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: self.modifiers,
                });
            }
            PlatformEvent::Key {
                physical,
                logical,
                state,
                repeat,
                text,
            } => {
                let pressed = matches!(state, ElementState::Pressed);
                let physical_key = physical.map(map_key);
                let logical_key = logical.map(map_key);
                if let Some(key) = logical_key.or(physical_key) {
                    self.events.push(egui::Event::Key {
                        key,
                        physical_key,
                        pressed,
                        repeat: *repeat,
                        modifiers: self.modifiers,
                    });
                }
                if pressed
                    && let Some(text) = text
                    && is_emittable_text(text)
                {
                    self.events.push(egui::Event::Text(text.clone()));
                }
            }
        }
    }

    pub fn take_raw_input(
        &mut self,
        ctx: &FrameContext,
        max_texture_side: usize,
    ) -> egui::RawInput {
        let scale = if ctx.scale_factor.is_finite() && ctx.scale_factor > 0.0 {
            ctx.scale_factor as f32
        } else {
            1.0
        };
        let screen_size = egui::vec2(
            ctx.physical_size.width as f32 / scale,
            ctx.physical_size.height as f32 / scale,
        );

        let mut raw_input = egui::RawInput {
            viewport_id: egui::ViewportId::ROOT,
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, screen_size)),
            time: Some(ctx.elapsed.as_secs_f64()),
            predicted_dt: ctx.dt.as_secs_f32().clamp(1.0 / 240.0, 0.1),
            events: std::mem::take(&mut self.events),
            focused: self.focused,
            max_texture_side: Some(max_texture_side),
            ..Default::default()
        };
        raw_input.viewports.insert(
            egui::ViewportId::ROOT,
            egui::ViewportInfo {
                native_pixels_per_point: Some(scale),
                focused: Some(self.focused),
                ..Default::default()
            },
        );
        raw_input
    }
}

fn is_emittable_text(text: &str) -> bool {
    !text.is_empty() && !text.chars().all(char::is_control)
}

pub fn map_modifiers(modifiers: Modifiers) -> egui::Modifiers {
    let mac_cmd = cfg!(target_os = "macos") && modifiers.logo;
    let command = if cfg!(target_os = "macos") {
        modifiers.logo
    } else {
        modifiers.ctrl
    };
    egui::Modifiers {
        alt: modifiers.alt,
        ctrl: modifiers.ctrl,
        shift: modifiers.shift,
        mac_cmd,
        command,
    }
}

pub fn map_mouse_button(button: MouseButton) -> egui::PointerButton {
    match button {
        MouseButton::Primary => egui::PointerButton::Primary,
        MouseButton::Secondary => egui::PointerButton::Secondary,
        MouseButton::Middle => egui::PointerButton::Middle,
        MouseButton::Back => egui::PointerButton::Extra1,
        MouseButton::Forward => egui::PointerButton::Extra2,
    }
}

pub fn map_key(key: KeyCode) -> egui::Key {
    match key {
        KeyCode::Key0 => egui::Key::Num0,
        KeyCode::Key1 => egui::Key::Num1,
        KeyCode::Key2 => egui::Key::Num2,
        KeyCode::Key3 => egui::Key::Num3,
        KeyCode::Key4 => egui::Key::Num4,
        KeyCode::Key5 => egui::Key::Num5,
        KeyCode::Key6 => egui::Key::Num6,
        KeyCode::Key7 => egui::Key::Num7,
        KeyCode::Key8 => egui::Key::Num8,
        KeyCode::Key9 => egui::Key::Num9,
        KeyCode::A => egui::Key::A,
        KeyCode::B => egui::Key::B,
        KeyCode::C => egui::Key::C,
        KeyCode::D => egui::Key::D,
        KeyCode::E => egui::Key::E,
        KeyCode::F => egui::Key::F,
        KeyCode::G => egui::Key::G,
        KeyCode::H => egui::Key::H,
        KeyCode::I => egui::Key::I,
        KeyCode::J => egui::Key::J,
        KeyCode::K => egui::Key::K,
        KeyCode::L => egui::Key::L,
        KeyCode::M => egui::Key::M,
        KeyCode::N => egui::Key::N,
        KeyCode::O => egui::Key::O,
        KeyCode::P => egui::Key::P,
        KeyCode::Q => egui::Key::Q,
        KeyCode::R => egui::Key::R,
        KeyCode::S => egui::Key::S,
        KeyCode::T => egui::Key::T,
        KeyCode::U => egui::Key::U,
        KeyCode::V => egui::Key::V,
        KeyCode::W => egui::Key::W,
        KeyCode::X => egui::Key::X,
        KeyCode::Y => egui::Key::Y,
        KeyCode::Z => egui::Key::Z,
        KeyCode::Escape => egui::Key::Escape,
        KeyCode::Enter => egui::Key::Enter,
        KeyCode::Tab => egui::Key::Tab,
        KeyCode::Backspace => egui::Key::Backspace,
        KeyCode::Delete => egui::Key::Delete,
        KeyCode::Space => egui::Key::Space,
        KeyCode::Insert => egui::Key::Insert,
        KeyCode::Home => egui::Key::Home,
        KeyCode::End => egui::Key::End,
        KeyCode::PageUp => egui::Key::PageUp,
        KeyCode::PageDown => egui::Key::PageDown,
        KeyCode::ArrowUp => egui::Key::ArrowUp,
        KeyCode::ArrowDown => egui::Key::ArrowDown,
        KeyCode::ArrowLeft => egui::Key::ArrowLeft,
        KeyCode::ArrowRight => egui::Key::ArrowRight,
        KeyCode::F1 => egui::Key::F1,
        KeyCode::F2 => egui::Key::F2,
        KeyCode::F3 => egui::Key::F3,
        KeyCode::F4 => egui::Key::F4,
        KeyCode::F5 => egui::Key::F5,
        KeyCode::F6 => egui::Key::F6,
        KeyCode::F7 => egui::Key::F7,
        KeyCode::F8 => egui::Key::F8,
        KeyCode::F9 => egui::Key::F9,
        KeyCode::F10 => egui::Key::F10,
        KeyCode::F11 => egui::Key::F11,
        KeyCode::F12 => egui::Key::F12,
        KeyCode::Minus => egui::Key::Minus,
        KeyCode::Equal => egui::Key::Equals,
        KeyCode::BracketLeft => egui::Key::OpenBracket,
        KeyCode::BracketRight => egui::Key::CloseBracket,
        KeyCode::Backslash => egui::Key::Backslash,
        KeyCode::Semicolon => egui::Key::Semicolon,
        KeyCode::Quote => egui::Key::Quote,
        KeyCode::Comma => egui::Key::Comma,
        KeyCode::Period => egui::Key::Period,
        KeyCode::Slash => egui::Key::Slash,
        KeyCode::Backquote => egui::Key::Backtick,
    }
}

pub fn map_cursor(cursor: egui::CursorIcon) -> CursorIcon {
    match cursor {
        egui::CursorIcon::Default
        | egui::CursorIcon::ContextMenu
        | egui::CursorIcon::Help
        | egui::CursorIcon::Progress
        | egui::CursorIcon::Wait
        | egui::CursorIcon::Cell
        | egui::CursorIcon::Alias
        | egui::CursorIcon::Copy
        | egui::CursorIcon::ZoomIn
        | egui::CursorIcon::ZoomOut => CursorIcon::Default,
        egui::CursorIcon::PointingHand => CursorIcon::PointingHand,
        egui::CursorIcon::Text | egui::CursorIcon::VerticalText => CursorIcon::Text,
        egui::CursorIcon::ResizeHorizontal
        | egui::CursorIcon::ResizeEast
        | egui::CursorIcon::ResizeWest
        | egui::CursorIcon::ResizeColumn => CursorIcon::ResizeHorizontal,
        egui::CursorIcon::ResizeVertical
        | egui::CursorIcon::ResizeNorth
        | egui::CursorIcon::ResizeSouth
        | egui::CursorIcon::ResizeRow => CursorIcon::ResizeVertical,
        egui::CursorIcon::ResizeNwSe
        | egui::CursorIcon::ResizeNorthWest
        | egui::CursorIcon::ResizeSouthEast => CursorIcon::ResizeNwSe,
        egui::CursorIcon::ResizeNeSw
        | egui::CursorIcon::ResizeNorthEast
        | egui::CursorIcon::ResizeSouthWest => CursorIcon::ResizeNeSw,
        egui::CursorIcon::Grab | egui::CursorIcon::Move | egui::CursorIcon::AllScroll => {
            CursorIcon::Grab
        }
        egui::CursorIcon::Grabbing => CursorIcon::Grabbing,
        egui::CursorIcon::Crosshair => CursorIcon::Crosshair,
        egui::CursorIcon::NotAllowed | egui::CursorIcon::NoDrop => CursorIcon::NotAllowed,
        egui::CursorIcon::None => CursorIcon::None,
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use chippus::platform::PhysicalSize;

    use super::*;

    fn frame_ctx() -> FrameContext {
        FrameContext {
            dt: Duration::from_secs_f64(1.0 / 60.0),
            elapsed: Duration::from_secs_f64(2.5),
            physical_size: PhysicalSize {
                width: 1600,
                height: 900,
            },
            scale_factor: 2.0,
        }
    }

    #[test]
    fn modifiers_and_pointer_events_translate_correctly() {
        let mut state = EguiInputState::default();
        let mods = Modifiers {
            shift: true,
            ctrl: true,
            alt: false,
            logo: false,
        };
        state.push_event(&PlatformEvent::ModifiersChanged(mods));
        state.push_event(&PlatformEvent::PointerMoved { x: 120.5, y: 45.25 });
        state.push_event(&PlatformEvent::PointerButton {
            button: MouseButton::Secondary,
            state: ElementState::Pressed,
        });
        state.push_event(&PlatformEvent::PointerLeft);

        let raw = state.take_raw_input(&frame_ctx(), 8192);
        let expected_mods = map_modifiers(mods);

        assert_eq!(raw.viewport_id, egui::ViewportId::ROOT);
        assert_eq!(
            raw.screen_rect,
            Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(800.0, 450.0)
            ))
        );
        assert_eq!(raw.max_texture_side, Some(8192));
        assert_eq!(raw.time, Some(2.5));
        assert_eq!(
            raw.viewports
                .get(&egui::ViewportId::ROOT)
                .and_then(|v| v.native_pixels_per_point),
            Some(2.0)
        );
        assert_eq!(
            raw.events,
            vec![
                egui::Event::ModifiersChanged(expected_mods),
                egui::Event::PointerMoved(egui::pos2(120.5, 45.25)),
                egui::Event::PointerButton {
                    pos: egui::pos2(120.5, 45.25),
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: expected_mods,
                },
                egui::Event::PointerGone,
            ]
        );
    }

    #[test]
    fn wheel_events_translate_lines_and_pixels() {
        let mut state = EguiInputState::default();
        state.push_event(&PlatformEvent::MouseWheel(ScrollDelta::Lines {
            x: 1.0,
            y: -2.0,
        }));
        state.push_event(&PlatformEvent::MouseWheel(ScrollDelta::Pixels {
            x: 0.0,
            y: 16.0,
        }));

        let raw = state.take_raw_input(&frame_ctx(), 4096);
        assert_eq!(
            raw.events,
            vec![
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: egui::vec2(1.0, -2.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, 16.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        );
    }

    #[test]
    fn key_and_text_filtering_behavior() {
        let mut state = EguiInputState::default();
        // Printable press emits both Key and Text.
        state.push_event(&PlatformEvent::Key {
            physical: Some(KeyCode::A),
            logical: Some(KeyCode::A),
            state: ElementState::Pressed,
            repeat: false,
            text: Some("a".to_owned()),
        });
        // Release must NOT emit Text.
        state.push_event(&PlatformEvent::Key {
            physical: Some(KeyCode::A),
            logical: Some(KeyCode::A),
            state: ElementState::Released,
            repeat: false,
            text: Some("a".to_owned()),
        });
        // Control-only text must NOT emit Text.
        state.push_event(&PlatformEvent::Key {
            physical: Some(KeyCode::Enter),
            logical: Some(KeyCode::Enter),
            state: ElementState::Pressed,
            repeat: false,
            text: Some("\r\n".to_owned()),
        });
        // Empty text must NOT emit Text.
        state.push_event(&PlatformEvent::Key {
            physical: Some(KeyCode::Equal),
            logical: None,
            state: ElementState::Pressed,
            repeat: true,
            text: Some(String::new()),
        });

        let raw = state.take_raw_input(&frame_ctx(), 4096);
        assert_eq!(
            raw.events,
            vec![
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: Some(egui::Key::A),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::Text("a".to_owned()),
                egui::Event::Key {
                    key: egui::Key::A,
                    physical_key: Some(egui::Key::A),
                    pressed: false,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: Some(egui::Key::Enter),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::Key {
                    key: egui::Key::Equals,
                    physical_key: Some(egui::Key::Equals),
                    pressed: true,
                    repeat: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ]
        );
    }

    #[test]
    fn focus_updates_raw_input_and_viewport_info() {
        let mut state = EguiInputState::default();
        state.push_event(&PlatformEvent::Focused(false));
        let raw = state.take_raw_input(&frame_ctx(), 4096);
        assert!(!raw.focused);
        assert_eq!(
            raw.viewports
                .get(&egui::ViewportId::ROOT)
                .and_then(|v| v.focused),
            Some(false)
        );
        assert_eq!(raw.events, vec![egui::Event::WindowFocused(false)]);

        // Events are drained on take_raw_input, while focus state persists.
        let raw2 = state.take_raw_input(&frame_ctx(), 4096);
        assert!(!raw2.focused);
        assert!(raw2.events.is_empty());
    }

    #[test]
    fn cursor_mapping_covers_expected_icons() {
        assert_eq!(map_cursor(egui::CursorIcon::Default), CursorIcon::Default);
        assert_eq!(
            map_cursor(egui::CursorIcon::PointingHand),
            CursorIcon::PointingHand
        );
        assert_eq!(map_cursor(egui::CursorIcon::Text), CursorIcon::Text);
        assert_eq!(map_cursor(egui::CursorIcon::VerticalText), CursorIcon::Text);
        assert_eq!(
            map_cursor(egui::CursorIcon::ResizeHorizontal),
            CursorIcon::ResizeHorizontal
        );
        assert_eq!(
            map_cursor(egui::CursorIcon::ResizeColumn),
            CursorIcon::ResizeHorizontal
        );
        assert_eq!(
            map_cursor(egui::CursorIcon::ResizeVertical),
            CursorIcon::ResizeVertical
        );
        assert_eq!(
            map_cursor(egui::CursorIcon::ResizeRow),
            CursorIcon::ResizeVertical
        );
        assert_eq!(
            map_cursor(egui::CursorIcon::ResizeNwSe),
            CursorIcon::ResizeNwSe
        );
        assert_eq!(
            map_cursor(egui::CursorIcon::ResizeNeSw),
            CursorIcon::ResizeNeSw
        );
        assert_eq!(map_cursor(egui::CursorIcon::Grab), CursorIcon::Grab);
        assert_eq!(map_cursor(egui::CursorIcon::Move), CursorIcon::Grab);
        assert_eq!(map_cursor(egui::CursorIcon::Grabbing), CursorIcon::Grabbing);
        assert_eq!(
            map_cursor(egui::CursorIcon::Crosshair),
            CursorIcon::Crosshair
        );
        assert_eq!(
            map_cursor(egui::CursorIcon::NotAllowed),
            CursorIcon::NotAllowed
        );
        assert_eq!(map_cursor(egui::CursorIcon::NoDrop), CursorIcon::NotAllowed);
        assert_eq!(map_cursor(egui::CursorIcon::None), CursorIcon::None);
    }

    #[test]
    fn predicted_dt_is_clamped_and_invalid_scale_defaults_to_one() {
        let mut state = EguiInputState::default();
        let ctx = FrameContext {
            dt: Duration::from_secs(5),
            elapsed: Duration::from_secs(1),
            physical_size: PhysicalSize {
                width: 640,
                height: 320,
            },
            scale_factor: 0.0,
        };
        let raw = state.take_raw_input(&ctx, 2048);
        assert!((raw.predicted_dt - 0.1).abs() < f32::EPSILON);
        assert_eq!(
            raw.screen_rect,
            Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(640.0, 320.0)
            ))
        );
    }
}
