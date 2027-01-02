use std::collections::HashMap;

use crate::emulator::Chip8Key;
use crate::platform::KeyCode;

/// Maps host [`KeyCode`] values to CHIP-8 hexadecimal keypad keys.
#[derive(Debug, Clone)]
pub struct KeyMap {
    bindings: HashMap<KeyCode, Chip8Key>,
}

impl KeyMap {
    /// Standard COSMAC VIP layout:
    /// - `1 2 3 4` -> `1 2 3 C`
    /// - `Q W E R` -> `4 5 6 D`
    /// - `A S D F` -> `7 8 9 E`
    /// - `Z X C V` -> `A 0 B F`
    pub fn cosmac_vip() -> Self {
        let bindings = HashMap::from([
            (KeyCode::Key1, Chip8Key::KEY_1),
            (KeyCode::Key2, Chip8Key::KEY_2),
            (KeyCode::Key3, Chip8Key::KEY_3),
            (KeyCode::Key4, Chip8Key::KEY_C),
            (KeyCode::Q, Chip8Key::KEY_4),
            (KeyCode::W, Chip8Key::KEY_5),
            (KeyCode::E, Chip8Key::KEY_6),
            (KeyCode::R, Chip8Key::KEY_D),
            (KeyCode::A, Chip8Key::KEY_7),
            (KeyCode::S, Chip8Key::KEY_8),
            (KeyCode::D, Chip8Key::KEY_9),
            (KeyCode::F, Chip8Key::KEY_E),
            (KeyCode::Z, Chip8Key::KEY_A),
            (KeyCode::X, Chip8Key::KEY_0),
            (KeyCode::C, Chip8Key::KEY_B),
            (KeyCode::V, Chip8Key::KEY_F),
        ]);
        Self { bindings }
    }

    pub fn map(&self, key: KeyCode) -> Option<Chip8Key> {
        self.bindings.get(&key).copied()
    }

    pub fn set(&mut self, host_key: KeyCode, chip8_key: Chip8Key) {
        self.bindings.insert(host_key, chip8_key);
    }
}

impl Default for KeyMap {
    fn default() -> Self {
        Self::cosmac_vip()
    }
}
