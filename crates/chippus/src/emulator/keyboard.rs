#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Chip8Key(u8);

impl Chip8Key {
    pub const KEY_0: Self = Self(0x0);
    pub const KEY_1: Self = Self(0x1);
    pub const KEY_2: Self = Self(0x2);
    pub const KEY_3: Self = Self(0x3);
    pub const KEY_4: Self = Self(0x4);
    pub const KEY_5: Self = Self(0x5);
    pub const KEY_6: Self = Self(0x6);
    pub const KEY_7: Self = Self(0x7);
    pub const KEY_8: Self = Self(0x8);
    pub const KEY_9: Self = Self(0x9);
    pub const KEY_A: Self = Self(0xA);
    pub const KEY_B: Self = Self(0xB);
    pub const KEY_C: Self = Self(0xC);
    pub const KEY_D: Self = Self(0xD);
    pub const KEY_E: Self = Self(0xE);
    pub const KEY_F: Self = Self(0xF);

    pub const fn from_nibble(value: u8) -> Option<Self> {
        if value <= 0x0F {
            Some(Self(value))
        } else {
            None
        }
    }

    pub const fn from_u8_masked(value: u8) -> Self {
        Self(value & 0x0F)
    }

    pub const fn as_u8(self) -> u8 {
        self.0
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Clone, Default)]
pub struct Keypad {
    keys: [bool; 16],
}

impl Keypad {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: Chip8Key, pressed: bool) {
        self.keys[key.index()] = pressed;
    }

    pub fn is_pressed(&self, key: Chip8Key) -> bool {
        self.keys[key.index()]
    }

    pub fn first_pressed(&self) -> Option<Chip8Key> {
        self.keys
            .iter()
            .position(|&pressed| pressed)
            .map(|idx| Chip8Key(idx as u8))
    }

    pub fn release_all(&mut self) {
        self.keys.fill(false);
    }

    pub fn states(&self) -> &[bool; 16] {
        &self.keys
    }
}
