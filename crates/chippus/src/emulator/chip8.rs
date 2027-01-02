use std::ops::Range;

use crate::emulator::error::EmulatorError;
use crate::emulator::keyboard::{Chip8Key, Keypad};
use crate::emulator::quirks::Quirks;
use crate::emulator::rng::{RngSource, SplitMix64Rng};
use crate::emulator::screen::Screen;

pub const RAM_SIZE: usize = 4096;
pub const PROGRAM_START: usize = 0x200;
pub const MAX_ROM_SIZE: usize = RAM_SIZE - PROGRAM_START;
pub const STACK_CAPACITY: usize = 16;
pub const TIMER_HZ: f64 = 60.0;
pub const DEFAULT_CPU_HZ: u32 = 700;

const FONTSET: [u8; 80] = [
    0xF0, 0x90, 0x90, 0x90, 0xF0, // 0
    0x20, 0x60, 0x20, 0x20, 0x70, // 1
    0xF0, 0x10, 0xF0, 0x80, 0xF0, // 2
    0xF0, 0x10, 0xF0, 0x10, 0xF0, // 3
    0x90, 0x90, 0xF0, 0x10, 0x10, // 4
    0xF0, 0x80, 0xF0, 0x10, 0xF0, // 5
    0xF0, 0x80, 0xF0, 0x90, 0xF0, // 6
    0xF0, 0x10, 0x20, 0x40, 0x40, // 7
    0xF0, 0x90, 0xF0, 0x90, 0xF0, // 8
    0xF0, 0x90, 0xF0, 0x10, 0xF0, // 9
    0xF0, 0x90, 0xF0, 0x90, 0x90, // A
    0xE0, 0x90, 0xE0, 0x90, 0xE0, // B
    0xF0, 0x80, 0x80, 0x80, 0xF0, // C
    0xE0, 0x90, 0x90, 0x90, 0xE0, // D
    0xF0, 0x80, 0xF0, 0x80, 0xF0, // E
    0xF0, 0x80, 0xF0, 0x80, 0x80, // F
];

#[derive(Debug, Clone)]
pub struct CpuSnapshot<'a> {
    pub pc: u16,
    pub i: u16,
    pub v: [u8; 16],
    pub delay_timer: u8,
    pub sound_timer: u8,
    pub stack: &'a [u16],
    pub ram: &'a [u8; RAM_SIZE],
    pub code_range: Range<usize>,
    pub quirks: Quirks,
    pub keypad: &'a [bool; 16],
}

pub struct Emulator<R: RngSource = SplitMix64Rng> {
    ram: [u8; RAM_SIZE],
    stack: Vec<u16>,
    v: [u8; 16],
    i: u16,
    pc: u16,
    delay_timer: u8,
    sound_timer: u8,
    screen: Screen,
    keypad: Keypad,
    quirks: Quirks,
    waiting_key: Option<Chip8Key>,
    rom_len: usize,
    loaded_rom: Vec<u8>,
    rng: R,
}

impl Emulator<SplitMix64Rng> {
    pub fn new() -> Self {
        Self::with_quirks(Quirks::default())
    }

    pub fn with_quirks(quirks: Quirks) -> Self {
        Self::with_rng(SplitMix64Rng::from_entropy(), quirks)
    }

    pub fn with_seed(seed: u64, quirks: Quirks) -> Self {
        Self::with_rng(SplitMix64Rng::from_seed(seed), quirks)
    }
}

impl Default for Emulator<SplitMix64Rng> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: RngSource> Emulator<R> {
    pub fn with_rng(rng: R, quirks: Quirks) -> Self {
        let mut ram = [0u8; RAM_SIZE];
        ram[..FONTSET.len()].copy_from_slice(&FONTSET);

        Self {
            ram,
            stack: Vec::with_capacity(STACK_CAPACITY),
            v: [0; 16],
            i: 0,
            pc: PROGRAM_START as u16,
            delay_timer: 0,
            sound_timer: 0,
            screen: Screen::new(),
            keypad: Keypad::new(),
            quirks,
            waiting_key: None,
            rom_len: 0,
            loaded_rom: Vec::new(),
            rng,
        }
    }

    fn reset_machine_state(&mut self) {
        self.ram.fill(0);
        self.ram[..FONTSET.len()].copy_from_slice(&FONTSET);
        self.stack.clear();
        self.v.fill(0);
        self.i = 0;
        self.pc = PROGRAM_START as u16;
        self.delay_timer = 0;
        self.sound_timer = 0;
        self.screen.clear();
        self.keypad.release_all();
        self.waiting_key = None;
        self.rom_len = 0;
    }

    pub fn load_rom(&mut self, bytes: &[u8]) -> Result<(), EmulatorError> {
        if bytes.is_empty() {
            return Err(EmulatorError::RomEmpty);
        }
        if bytes.len() > MAX_ROM_SIZE {
            return Err(EmulatorError::RomTooLarge {
                size: bytes.len(),
                max: MAX_ROM_SIZE,
            });
        }

        self.reset_machine_state();
        self.ram[PROGRAM_START..PROGRAM_START + bytes.len()].copy_from_slice(bytes);
        self.rom_len = bytes.len();
        self.loaded_rom = bytes.to_vec();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.reset_machine_state();
        if !self.loaded_rom.is_empty() {
            let len = self.loaded_rom.len();
            self.ram[PROGRAM_START..PROGRAM_START + len].copy_from_slice(&self.loaded_rom);
            self.rom_len = len;
        }
    }

    pub fn step_instruction(&mut self) -> Result<(), EmulatorError> {
        let pc = self.pc as usize;
        if pc + 1 >= RAM_SIZE {
            return Err(EmulatorError::ProgramCounterOutOfBounds(self.pc));
        }

        let instruction = u16::from_be_bytes([self.ram[pc], self.ram[pc + 1]]);
        let prev_pc = self.pc;
        self.pc = self.pc.wrapping_add(2);

        let n1 = ((instruction & 0xF000) >> 12) as u8;
        let x = ((instruction & 0x0F00) >> 8) as usize;
        let y = ((instruction & 0x00F0) >> 4) as usize;
        let n = (instruction & 0x000F) as usize;
        let n3 = ((instruction & 0x00F0) >> 4) as u8;
        let n4 = (instruction & 0x000F) as u8;
        let kk = (instruction & 0x00FF) as u8;
        let nnn = instruction & 0x0FFF;

        match (n1, n3, n4) {
            // 00E0: CLS
            (0x0, 0xE, 0x0) if x == 0 => self.screen.clear(),
            // 00EE: RET
            (0x0, 0xE, 0xE) if x == 0 => match self.stack.pop() {
                Some(addr) => self.pc = addr,
                None => {
                    self.pc = prev_pc;
                    return Err(EmulatorError::StackUnderflow);
                }
            },
            // 0nnn: SYS addr (ignored on modern interpreters)
            (0x0, _, _) => {}

            // 1nnn: JP addr
            (0x1, _, _) => self.pc = nnn,

            // 2nnn: CALL addr
            (0x2, _, _) => {
                if self.stack.len() >= STACK_CAPACITY {
                    self.pc = prev_pc;
                    return Err(EmulatorError::StackOverflow);
                }
                self.stack.push(self.pc);
                self.pc = nnn;
            }

            // 3xkk: SE Vx, byte
            (0x3, _, _) => {
                if self.v[x] == kk {
                    self.pc = self.pc.wrapping_add(2);
                }
            }

            // 4xkk: SNE Vx, byte
            (0x4, _, _) => {
                if self.v[x] != kk {
                    self.pc = self.pc.wrapping_add(2);
                }
            }

            // 5xy0: SE Vx, Vy
            (0x5, _, 0x0) => {
                if self.v[x] == self.v[y] {
                    self.pc = self.pc.wrapping_add(2);
                }
            }

            // 6xkk: LD Vx, byte
            (0x6, _, _) => self.v[x] = kk,

            // 7xkk: ADD Vx, byte
            (0x7, _, _) => self.v[x] = self.v[x].wrapping_add(kk),

            // 8xy0: LD Vx, Vy
            (0x8, _, 0x0) => self.v[x] = self.v[y],

            // 8xy1: OR Vx, Vy
            (0x8, _, 0x1) => {
                self.v[x] |= self.v[y];
                if self.quirks.vf_reset {
                    self.v[0xF] = 0;
                }
            }

            // 8xy2: AND Vx, Vy
            (0x8, _, 0x2) => {
                self.v[x] &= self.v[y];
                if self.quirks.vf_reset {
                    self.v[0xF] = 0;
                }
            }

            // 8xy3: XOR Vx, Vy
            (0x8, _, 0x3) => {
                self.v[x] ^= self.v[y];
                if self.quirks.vf_reset {
                    self.v[0xF] = 0;
                }
            }

            // 8xy4: ADD Vx, Vy
            (0x8, _, 0x4) => {
                let (res, carry) = self.v[x].overflowing_add(self.v[y]);
                self.v[x] = res;
                self.v[0xF] = u8::from(carry);
            }

            // 8xy5: SUB Vx, Vy
            (0x8, _, 0x5) => {
                let (res, borrow) = self.v[x].overflowing_sub(self.v[y]);
                self.v[x] = res;
                self.v[0xF] = u8::from(!borrow);
            }

            // 8xy6: SHR Vx {, Vy}
            (0x8, _, 0x6) => {
                let src = if self.quirks.shifting_uses_vy {
                    self.v[y]
                } else {
                    self.v[x]
                };
                let flag = src & 0x01;
                self.v[x] = src >> 1;
                self.v[0xF] = flag;
            }

            // 8xy7: SUBN Vx, Vy
            (0x8, _, 0x7) => {
                let (res, borrow) = self.v[y].overflowing_sub(self.v[x]);
                self.v[x] = res;
                self.v[0xF] = u8::from(!borrow);
            }

            // 8xyE: SHL Vx {, Vy}
            (0x8, _, 0xE) => {
                let src = if self.quirks.shifting_uses_vy {
                    self.v[y]
                } else {
                    self.v[x]
                };
                let flag = (src & 0x80) >> 7;
                self.v[x] = src << 1;
                self.v[0xF] = flag;
            }

            // 9xy0: SNE Vx, Vy
            (0x9, _, 0x0) => {
                if self.v[x] != self.v[y] {
                    self.pc = self.pc.wrapping_add(2);
                }
            }

            // Annn: LD I, addr
            (0xA, _, _) => self.i = nnn,

            // Bnnn: JP V0, addr (or Bxnn: JP Vx, xnn when jumping_uses_vx)
            (0xB, _, _) => {
                let offset = if self.quirks.jumping_uses_vx {
                    u16::from(self.v[x])
                } else {
                    u16::from(self.v[0])
                };
                self.pc = nnn.wrapping_add(offset) & 0x0FFF;
            }

            // Cxkk: RND Vx, byte
            (0xC, _, _) => self.v[x] = self.rng.next_u8() & kk,

            // Dxyn: DRW Vx, Vy, nibble
            (0xD, _, _) => {
                let start = (self.i as usize).min(RAM_SIZE);
                let end = start.saturating_add(n).min(RAM_SIZE);
                let collided = self.screen.draw_sprite(
                    self.v[x],
                    self.v[y],
                    &self.ram[start..end],
                    self.quirks.clip_sprites,
                );
                self.v[0xF] = u8::from(collided);
            }

            // Ex9E: SKP Vx
            (0xE, 0x9, 0xE) => {
                if self.keypad.is_pressed(Chip8Key::from_u8_masked(self.v[x])) {
                    self.pc = self.pc.wrapping_add(2);
                }
            }

            // ExA1: SKNP Vx
            (0xE, 0xA, 0x1) => {
                if !self.keypad.is_pressed(Chip8Key::from_u8_masked(self.v[x])) {
                    self.pc = self.pc.wrapping_add(2);
                }
            }

            // Fx07: LD Vx, DT
            (0xF, 0x0, 0x7) => self.v[x] = self.delay_timer,

            // Fx0A: LD Vx, K
            (0xF, 0x0, 0xA) => {
                if self.quirks.wait_for_key_release {
                    match self.waiting_key {
                        None => {
                            if let Some(key) = self.keypad.first_pressed() {
                                self.waiting_key = Some(key);
                            }
                            self.pc = prev_pc;
                        }
                        Some(key) => {
                            if self.keypad.is_pressed(key) {
                                self.pc = prev_pc;
                            } else {
                                self.v[x] = key.as_u8();
                                self.waiting_key = None;
                            }
                        }
                    }
                } else {
                    self.waiting_key = None;
                    if let Some(key) = self.keypad.first_pressed() {
                        self.v[x] = key.as_u8();
                    } else {
                        self.pc = prev_pc;
                    }
                }
            }

            // Fx15: LD DT, Vx
            (0xF, 0x1, 0x5) => self.delay_timer = self.v[x],

            // Fx18: LD ST, Vx
            (0xF, 0x1, 0x8) => self.sound_timer = self.v[x],

            // Fx1E: ADD I, Vx
            (0xF, 0x1, 0xE) => self.i = self.i.wrapping_add(u16::from(self.v[x])) & 0x0FFF,

            // Fx29: LD F, Vx
            (0xF, 0x2, 0x9) => self.i = u16::from(self.v[x] & 0x0F) * 5,

            // Fx33: LD B, Vx
            (0xF, 0x3, 0x3) => {
                let value = self.v[x];
                let base = self.i as usize;
                let digits = [value / 100, (value / 10) % 10, value % 10];
                for (offset, digit) in digits.into_iter().enumerate() {
                    if let Some(slot) = base.checked_add(offset).and_then(|idx| self.ram.get_mut(idx))
                    {
                        *slot = digit;
                    }
                }
            }

            // Fx55: LD [I], Vx
            (0xF, 0x5, 0x5) => {
                let base = self.i as usize;
                for reg in 0..=x {
                    if let Some(slot) = base.checked_add(reg).and_then(|idx| self.ram.get_mut(idx))
                    {
                        *slot = self.v[reg];
                    }
                }
                if self.quirks.memory_increment_i {
                    self.i = self.i.wrapping_add((x + 1) as u16) & 0x0FFF;
                }
            }

            // Fx65: LD Vx, [I]
            (0xF, 0x6, 0x5) => {
                let base = self.i as usize;
                for reg in 0..=x {
                    if let Some(&byte) = base.checked_add(reg).and_then(|idx| self.ram.get(idx)) {
                        self.v[reg] = byte;
                    }
                }
                if self.quirks.memory_increment_i {
                    self.i = self.i.wrapping_add((x + 1) as u16) & 0x0FFF;
                }
            }

            _ => {
                self.pc = prev_pc;
                return Err(EmulatorError::InvalidInstruction(instruction));
            }
        }

        Ok(())
    }

    pub fn tick_timers(&mut self) {
        self.delay_timer = self.delay_timer.saturating_sub(1);
        self.sound_timer = self.sound_timer.saturating_sub(1);
    }

    pub fn pc(&self) -> u16 {
        self.pc
    }

    pub fn i(&self) -> u16 {
        self.i
    }

    pub fn registers(&self) -> &[u8; 16] {
        &self.v
    }

    pub fn delay_timer(&self) -> u8 {
        self.delay_timer
    }

    pub fn sound_timer(&self) -> u8 {
        self.sound_timer
    }

    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    pub fn clear_screen_dirty(&mut self) {
        self.screen.clear_dirty();
    }

    pub fn keypad(&self) -> &Keypad {
        &self.keypad
    }

    pub fn quirks(&self) -> Quirks {
        self.quirks
    }

    pub fn is_beep_active(&self) -> bool {
        self.sound_timer > 0
    }

    pub fn set_key(&mut self, key: Chip8Key, pressed: bool) {
        self.keypad.set(key, pressed);
    }

    pub fn release_all_keys(&mut self) {
        self.keypad.release_all();
    }

    pub fn set_quirks(&mut self, quirks: Quirks) {
        self.quirks = quirks;
        if !quirks.wait_for_key_release {
            self.waiting_key = None;
        }
    }

    pub fn snapshot(&self) -> CpuSnapshot<'_> {
        CpuSnapshot {
            pc: self.pc,
            i: self.i,
            v: self.v,
            delay_timer: self.delay_timer,
            sound_timer: self.sound_timer,
            stack: &self.stack,
            ram: &self.ram,
            code_range: PROGRAM_START..PROGRAM_START + self.rom_len,
            quirks: self.quirks,
            keypad: self.keypad.states(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emulator::quirks::QuirksPreset;

    struct FixedRng(u8);

    impl RngSource for FixedRng {
        fn next_u8(&mut self) -> u8 {
            self.0
        }
    }

    fn program(opcodes: &[u16]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(opcodes.len() * 2);
        for &op in opcodes {
            bytes.extend_from_slice(&op.to_be_bytes());
        }
        bytes
    }

    fn emu_with(opcodes: &[u16], quirks: Quirks) -> Emulator<SplitMix64Rng> {
        let mut emu = Emulator::with_seed(0xDEAD_BEEF_CAFE_BABE, quirks);
        emu.load_rom(&program(opcodes)).unwrap();
        emu
    }

    #[test]
    fn rom_validation_and_fontset() {
        let mut emu = Emulator::new();
        assert_eq!(emu.load_rom(&[]), Err(EmulatorError::RomEmpty));

        let too_large = vec![0u8; MAX_ROM_SIZE + 1];
        assert_eq!(
            emu.load_rom(&too_large),
            Err(EmulatorError::RomTooLarge {
                size: MAX_ROM_SIZE + 1,
                max: MAX_ROM_SIZE,
            })
        );

        let max_rom = vec![0u8; MAX_ROM_SIZE];
        assert!(emu.load_rom(&max_rom).is_ok());
        assert_eq!(emu.snapshot().code_range, PROGRAM_START..RAM_SIZE);
        assert_eq!(&emu.snapshot().ram[..FONTSET.len()], &FONTSET);
    }

    #[test]
    fn quirks_presets_round_trip() {
        let vip = Quirks::cosmac_vip();
        assert_eq!(vip, Quirks::default());
        assert!(vip.vf_reset);
        assert!(vip.memory_increment_i);
        assert!(vip.shifting_uses_vy);
        assert!(!vip.jumping_uses_vx);
        assert!(vip.clip_sprites);
        assert!(vip.wait_for_key_release);
        assert_eq!(vip.preset(), Some(QuirksPreset::CosmacVip));
        assert_eq!(Quirks::from_preset(QuirksPreset::CosmacVip), vip);

        let schip = Quirks::super_chip();
        assert!(!schip.vf_reset);
        assert!(!schip.memory_increment_i);
        assert!(!schip.shifting_uses_vy);
        assert!(schip.jumping_uses_vx);
        assert!(!schip.clip_sprites);
        assert!(!schip.wait_for_key_release);
        assert_eq!(schip.preset(), Some(QuirksPreset::SuperChip));
        assert_eq!(Quirks::from_preset(QuirksPreset::SuperChip), schip);

        let custom = Quirks {
            clip_sprites: false,
            ..vip
        };
        assert_eq!(custom.preset(), None);
    }

    #[test]
    fn control_flow_skips_and_stack() {
        let mut emu = emu_with(
            &[
                0x6005, // V0 = 5
                0x3005, // SE V0, 5 (skip)
                0x61AA, // skipped
                0x4006, // SNE V0, 6 (skip)
                0x61BB, // skipped
                0x6205, // V2 = 5
                0x5020, // SE V0, V2 (skip)
                0x61CC, // skipped
                0x9020, // SNE V0, V2 (no skip)
                0x6142, // V1 = 0x42
                0x2220, // CALL 0x220
                0x1230, // JP 0x230
            ],
            Quirks::cosmac_vip(),
        );
        // Subroutine at 0x220: V3 = 0x77, RET
        emu.ram[0x220..0x224].copy_from_slice(&program(&[0x6377, 0x00EE]));
        // SYS 0x123 at 0x230 (ignored), then RET on empty stack
        emu.ram[0x230..0x234].copy_from_slice(&program(&[0x0123, 0x00EE]));

        for _ in 0..8 {
            emu.step_instruction().unwrap();
        }
        assert_eq!(emu.registers()[1], 0x42);
        assert_eq!(emu.registers()[3], 0x00);
        assert_eq!(emu.pc(), 0x220);
        assert_eq!(emu.snapshot().stack, &[0x216]);

        emu.step_instruction().unwrap(); // 0x6377
        emu.step_instruction().unwrap(); // 0x00EE
        assert_eq!(emu.registers()[3], 0x77);
        assert_eq!(emu.pc(), 0x216);
        assert!(emu.snapshot().stack.is_empty());

        emu.step_instruction().unwrap(); // 0x1230
        assert_eq!(emu.pc(), 0x230);
        emu.step_instruction().unwrap(); // 0x0123 (ignored)
        assert_eq!(emu.pc(), 0x232);
        assert_eq!(emu.step_instruction(), Err(EmulatorError::StackUnderflow));
        assert_eq!(emu.pc(), 0x232);
    }

    #[test]
    fn stack_overflow_errors() {
        let mut emu = emu_with(&[0x2200], Quirks::cosmac_vip());
        for _ in 0..STACK_CAPACITY {
            emu.step_instruction().unwrap();
        }
        assert_eq!(emu.snapshot().stack.len(), STACK_CAPACITY);
        assert_eq!(emu.step_instruction(), Err(EmulatorError::StackOverflow));
        assert_eq!(emu.pc(), 0x200);
    }

    #[test]
    fn cls_and_add_byte_wrapping() {
        let mut emu = emu_with(&[0x60FE, 0x7005, 0x00E0], Quirks::cosmac_vip());
        emu.screen.draw_sprite(0, 0, &[0xFF], true);
        assert!(emu.screen().pixel(0, 0));
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        assert_eq!(emu.registers()[0], 0x03);
        emu.step_instruction().unwrap();
        assert!(!emu.screen().pixel(0, 0));
        assert!(emu.screen().is_dirty());
        emu.clear_screen_dirty();
        assert!(!emu.screen().is_dirty());
    }

    #[test]
    fn alu_and_regression_8xy2() {
        // COSMAC VIP: VF reset on OR/AND/XOR
        let mut emu = emu_with(
            &[
                0x60F0, // V0 = 0xF0
                0x613C, // V1 = 0x3C
                0x6F01, // VF = 1
                0x8012, // V0 &= V1 => 0x30, VF = 0 (regression: old code did V0 &= V0)
                0x6F01, // VF = 1
                0x8011, // V0 |= V1 => 0x3C, VF = 0
                0x6F01, // VF = 1
                0x8013, // V0 ^= V1 => 0x00, VF = 0
                0x8010, // V0 = V1 => 0x3C
            ],
            Quirks::cosmac_vip(),
        );
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        assert_eq!(emu.registers()[0], 0x30);
        assert_eq!(emu.registers()[0xF], 0);
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        assert_eq!(emu.registers()[0], 0x3C);
        assert_eq!(emu.registers()[0xF], 0);
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        assert_eq!(emu.registers()[0], 0x00);
        assert_eq!(emu.registers()[0xF], 0);
        emu.step_instruction().unwrap();
        assert_eq!(emu.registers()[0], 0x3C);

        // SUPER-CHIP: VF preserved on OR/AND/XOR
        let mut schip = emu_with(&[0x60F0, 0x613C, 0x6F01, 0x8012, 0x8011, 0x8013], Quirks::super_chip());
        for _ in 0..4 {
            schip.step_instruction().unwrap();
        }
        assert_eq!(schip.registers()[0], 0x30);
        assert_eq!(schip.registers()[0xF], 1);
        schip.step_instruction().unwrap();
        assert_eq!(schip.registers()[0xF], 1);
        schip.step_instruction().unwrap();
        assert_eq!(schip.registers()[0xF], 1);
    }

    #[test]
    fn add_sub_subn_flag_priority() {
        let mut emu = emu_with(
            &[
                0x60FF, 0x6102, 0x8014, // 0xFF + 0x02 = 0x01, VF = 1
                0x6205, 0x6303, 0x8235, // 5 - 3 = 2, VF = 1
                0x8325, // 3 - 2 = 1, VF = 1
                0x6401, 0x6504, 0x8455, // 1 - 4 = 0xFD, VF = 0
                0x8457, // 4 - 0xFD = 0x07, VF = 0
                0x6602, 0x6709, 0x8677, // 9 - 2 = 7, VF = 1
                // Flag wins when x == 0xF
                0x6FFF, 0x6802, 0x8F84, // VF = 1 (carry, not 0x01)
                0x6F03, 0x6805, 0x8F85, // VF = 0 (borrow, not 0xFE)
                0x6F03, 0x6805, 0x8F87, // VF = 1 (no borrow, not 0x02)
            ],
            Quirks::cosmac_vip(),
        );
        for _ in 0..3 {
            emu.step_instruction().unwrap();
        }
        assert_eq!((emu.registers()[0], emu.registers()[0xF]), (0x01, 1));
        for _ in 0..3 {
            emu.step_instruction().unwrap();
        }
        assert_eq!((emu.registers()[2], emu.registers()[0xF]), (2, 1));
        emu.step_instruction().unwrap();
        assert_eq!((emu.registers()[3], emu.registers()[0xF]), (1, 1));
        for _ in 0..3 {
            emu.step_instruction().unwrap();
        }
        assert_eq!((emu.registers()[4], emu.registers()[0xF]), (0xFD, 0));
        emu.step_instruction().unwrap();
        assert_eq!((emu.registers()[4], emu.registers()[0xF]), (0x07, 0));
        for _ in 0..3 {
            emu.step_instruction().unwrap();
        }
        assert_eq!((emu.registers()[6], emu.registers()[0xF]), (7, 1));
        for _ in 0..3 {
            emu.step_instruction().unwrap();
        }
        assert_eq!(emu.registers()[0xF], 1);
        for _ in 0..3 {
            emu.step_instruction().unwrap();
        }
        assert_eq!(emu.registers()[0xF], 0);
        for _ in 0..3 {
            emu.step_instruction().unwrap();
        }
        assert_eq!(emu.registers()[0xF], 1);
    }

    #[test]
    fn shift_quirks_and_vf_target_regression() {
        // COSMAC VIP: shift uses Vy, writes Vx then VF
        let mut vip = emu_with(
            &[
                0x6000, 0x6105, 0x8016, // V0 = 5 >> 1 = 2, VF = 1
                0x6281, 0x802E, // V0 = 0x81 << 1 = 0x02, VF = 1
                // x == 0xF regression: flag must win over shifted result (5 >> 1 == 2 != 1)
                0x6405, 0x8F46, // 5 >> 1 = 2, flag = 1 -> VF MUST be 1
                0x6580, 0x8F5E, // 0x80 << 1 = 0x00, flag = 1 -> VF MUST be 1
            ],
            Quirks::cosmac_vip(),
        );
        for _ in 0..3 {
            vip.step_instruction().unwrap();
        }
        assert_eq!((vip.registers()[0], vip.registers()[0xF]), (2, 1));
        vip.step_instruction().unwrap();
        vip.step_instruction().unwrap();
        assert_eq!((vip.registers()[0], vip.registers()[0xF]), (0x02, 1));
        vip.step_instruction().unwrap();
        vip.step_instruction().unwrap();
        assert_eq!(vip.registers()[0xF], 1);
        vip.step_instruction().unwrap();
        vip.step_instruction().unwrap();
        assert_eq!(vip.registers()[0xF], 1);

        // SUPER-CHIP: shift ignores Vy, shifts Vx in place; flag still wins when x == 0xF
        let mut schip = emu_with(
            &[
                0x600A, 0x6105, 0x8016, // V0 = 0x0A >> 1 = 5, VF = 0
                0x6081, 0x801E, // V0 = 0x81 << 1 = 2, VF = 1
                0x6F05, 0x8F16, // 5 >> 1 = 2, flag = 1 -> VF MUST be 1
                0x6F80, 0x8F1E, // 0x80 << 1 = 0, flag = 1 -> VF MUST be 1
            ],
            Quirks::super_chip(),
        );
        for _ in 0..3 {
            schip.step_instruction().unwrap();
        }
        assert_eq!((schip.registers()[0], schip.registers()[0xF]), (5, 0));
        schip.step_instruction().unwrap();
        schip.step_instruction().unwrap();
        assert_eq!((schip.registers()[0], schip.registers()[0xF]), (2, 1));
        schip.step_instruction().unwrap();
        schip.step_instruction().unwrap();
        assert_eq!(schip.registers()[0xF], 1);
        schip.step_instruction().unwrap();
        schip.step_instruction().unwrap();
        assert_eq!(schip.registers()[0xF], 1);
    }

    #[test]
    fn jump_offset_quirk_and_rng() {
        let mut vip = emu_with(&[0x6004, 0x6210, 0xB220], Quirks::cosmac_vip());
        for _ in 0..3 {
            vip.step_instruction().unwrap();
        }
        assert_eq!(vip.pc(), 0x224);

        let mut schip = emu_with(&[0x6004, 0x6210, 0xB220], Quirks::super_chip());
        for _ in 0..3 {
            schip.step_instruction().unwrap();
        }
        assert_eq!(schip.pc(), 0x230);

        let mut emu = Emulator::with_rng(FixedRng(0b1010_1111), Quirks::cosmac_vip());
        emu.load_rom(&program(&[0xC30F, 0xAFFF, 0x6010, 0xBFFF])).unwrap();
        emu.step_instruction().unwrap();
        assert_eq!(emu.registers()[3], 0x0F);
        emu.step_instruction().unwrap();
        assert_eq!(emu.i(), 0x0FFF);
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        assert_eq!(emu.pc(), 0x000F); // (0x0FFF + 0x10) & 0x0FFF
    }

    #[test]
    fn memory_ops_and_fx65_regression() {
        // COSMAC VIP increments I by x + 1
        let mut vip = emu_with(
            &[
                0xA400, // I = 0x400
                0x6012, 0x6134, 0x6256,
                0xF255, // store V0..=V2 at 0x400, I -> 0x403
                0x6000, 0x6100, 0x6200,
                0xA400, // I = 0x400
                0xF265, // load V0..=V2 from 0x400 (regression: old code matched Fx56), I -> 0x403
            ],
            Quirks::cosmac_vip(),
        );
        for _ in 0..5 {
            vip.step_instruction().unwrap();
        }
        assert_eq!(vip.i(), 0x403);
        assert_eq!(&vip.snapshot().ram[0x400..0x403], &[0x12, 0x34, 0x56]);
        for _ in 0..5 {
            vip.step_instruction().unwrap();
        }
        assert_eq!(vip.i(), 0x403);
        assert_eq!(&vip.registers()[..3], &[0x12, 0x34, 0x56]);

        // SUPER-CHIP does not increment I
        let mut schip = emu_with(
            &[
                0xA400, 0x60AB, 0x61CD, 0xF155, 0x6000, 0x6100, 0xF165,
            ],
            Quirks::super_chip(),
        );
        for _ in 0..4 {
            schip.step_instruction().unwrap();
        }
        assert_eq!(schip.i(), 0x400);
        for _ in 0..3 {
            schip.step_instruction().unwrap();
        }
        assert_eq!(schip.i(), 0x400);
        assert_eq!(&schip.registers()[..2], &[0xAB, 0xCD]);

        // Bounds checks on BCD, Fx55, Fx65, Dxyn, Fx1E, Fx29
        let mut bcd = emu_with(
            &[
                0x60EA, // 234
                0xA500,
                0xF033,
                0xAFFE, // near end of RAM (4094)
                0xF033, // must not panic
                0xF455, // must not panic
                0xF465, // must not panic
                0x61FF,
                0xF11E, // (0xFFE + 0xFF) & 0x0FFF = 0x0FD
                0x621A, // masked to 0x0A -> 0x0A * 5 = 50
                0xF229,
                0xAFFF,
                0xD005, // must not panic
            ],
            Quirks::super_chip(),
        );
        for _ in 0..3 {
            bcd.step_instruction().unwrap();
        }
        assert_eq!(&bcd.snapshot().ram[0x500..0x503], &[2, 3, 4]);
        for _ in 0..2 {
            bcd.step_instruction().unwrap();
        }
        assert_eq!(bcd.snapshot().ram[4094], 2);
        assert_eq!(bcd.snapshot().ram[4095], 3);
        bcd.step_instruction().unwrap(); // Fx55 at 4094 writes V0=234, V1=0
        assert_eq!(bcd.snapshot().ram[4094], 234);
        assert_eq!(bcd.snapshot().ram[4095], 0);
        bcd.step_instruction().unwrap(); // Fx65 at 4094 reads V0=234, V1=0 without panicking
        assert_eq!(&bcd.registers()[..2], &[234, 0]);
        bcd.step_instruction().unwrap(); // 0x61FF
        bcd.step_instruction().unwrap(); // 0xF11E
        assert_eq!(bcd.i(), 0x0FD);
        bcd.step_instruction().unwrap(); // 0x621A
        bcd.step_instruction().unwrap(); // 0xF229
        assert_eq!(bcd.i(), 50);
        bcd.step_instruction().unwrap(); // 0xAFFF
        bcd.step_instruction().unwrap(); // 0xD005 (must not panic)
    }

    #[test]
    fn keypad_skips_and_fx0a_press_vs_release() {
        let mut vip = emu_with(&[0x600A, 0xE09E, 0x6111, 0xE0A1, 0x6222, 0xF30A], Quirks::cosmac_vip());
        vip.step_instruction().unwrap(); // V0 = 0xA
        vip.set_key(Chip8Key::KEY_A, true);
        vip.step_instruction().unwrap(); // skip 0x6111
        assert_eq!(vip.pc(), 0x206);
        vip.set_key(Chip8Key::KEY_A, false);
        vip.step_instruction().unwrap(); // skip 0x6222
        assert_eq!(vip.pc(), 0x20A);

        // Fx0A wait for release
        vip.step_instruction().unwrap(); // nothing pressed -> stay at 0x20A
        assert_eq!(vip.pc(), 0x20A);
        vip.set_key(Chip8Key::KEY_5, true);
        vip.step_instruction().unwrap(); // latches KEY_5, still waits
        assert_eq!(vip.pc(), 0x20A);
        assert_eq!(vip.registers()[3], 0);
        vip.step_instruction().unwrap(); // still held
        assert_eq!(vip.pc(), 0x20A);
        vip.set_key(Chip8Key::KEY_5, false);
        vip.step_instruction().unwrap(); // released -> writes V3 and advances
        assert_eq!(vip.registers()[3], 0x5);
        assert_eq!(vip.pc(), 0x20C);

        // Fx0A immediate press (SUPER-CHIP)
        let mut schip = emu_with(&[0xF30A], Quirks::super_chip());
        schip.step_instruction().unwrap();
        assert_eq!(schip.pc(), 0x200);
        schip.set_key(Chip8Key::KEY_C, true);
        schip.step_instruction().unwrap();
        assert_eq!(schip.registers()[3], 0xC);
        assert_eq!(schip.pc(), 0x202);
    }

    #[test]
    fn sprite_clip_vs_wrap_and_collision() {
        // Clipping enabled (COSMAC VIP): sprite at (62, 31) clips pixels outside 64x32
        let mut vip = emu_with(&[0x603E, 0x611F, 0xA300, 0xD012], Quirks::cosmac_vip());
        vip.ram[0x300] = 0xF0; // 4 pixels wide starting at x=62 -> only 62,63 drawn
        vip.ram[0x301] = 0xFF; // row y=32 -> clipped completely
        vip.step_instruction().unwrap();
        vip.step_instruction().unwrap();
        vip.step_instruction().unwrap();
        vip.step_instruction().unwrap();
        assert!(vip.screen().pixel(62, 31));
        assert!(vip.screen().pixel(63, 31));
        assert!(!vip.screen().pixel(0, 31));
        assert!(!vip.screen().pixel(0, 0));
        assert_eq!(vip.registers()[0xF], 0);

        // Wrapping enabled (SUPER-CHIP): sprite wraps across right and bottom edges
        let mut schip = emu_with(&[0x603E, 0x611F, 0xA300, 0xD012, 0xD012], Quirks::super_chip());
        schip.ram[0x300] = 0xF0;
        schip.ram[0x301] = 0x80;
        for _ in 0..4 {
            schip.step_instruction().unwrap();
        }
        assert!(schip.screen().pixel(62, 31));
        assert!(schip.screen().pixel(63, 31));
        assert!(schip.screen().pixel(0, 31));
        assert!(schip.screen().pixel(1, 31));
        assert!(schip.screen().pixel(62, 0));
        assert_eq!(schip.registers()[0xF], 0);

        // Drawing same sprite again clears pixels and sets VF = 1
        schip.step_instruction().unwrap();
        assert!(!schip.screen().pixel(62, 31));
        assert!(!schip.screen().pixel(0, 31));
        assert!(!schip.screen().pixel(62, 0));
        assert_eq!(schip.registers()[0xF], 1);
    }

    #[test]
    fn timers_saturate_and_beep_active() {
        let mut emu = emu_with(&[0x6002, 0xF015, 0x6101, 0xF118, 0xF207], Quirks::cosmac_vip());
        for _ in 0..4 {
            emu.step_instruction().unwrap();
        }
        assert_eq!(emu.delay_timer(), 2);
        assert_eq!(emu.sound_timer(), 1);
        assert!(emu.is_beep_active());

        emu.tick_timers();
        assert_eq!(emu.delay_timer(), 1);
        assert_eq!(emu.sound_timer(), 0);
        assert!(!emu.is_beep_active());

        emu.tick_timers();
        assert_eq!(emu.delay_timer(), 0);
        assert_eq!(emu.sound_timer(), 0);

        emu.tick_timers(); // saturates at 0
        assert_eq!(emu.delay_timer(), 0);
        assert_eq!(emu.sound_timer(), 0);

        emu.step_instruction().unwrap();
        assert_eq!(emu.registers()[2], 0);
    }

    #[test]
    fn reset_preserves_rom_quirks_and_rng_and_reports_errors() {
        let quirks = Quirks::super_chip();
        let mut emu = emu_with(&[0x6042, 0xC1FF, 0x8018], quirks);
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        let first_rand = emu.registers()[1];
        assert_eq!(emu.registers()[0], 0x42);
        assert_eq!(emu.step_instruction(), Err(EmulatorError::InvalidInstruction(0x8018)));
        assert_eq!(emu.pc(), 0x204);

        emu.set_key(Chip8Key::KEY_3, true);
        emu.reset();
        assert_eq!(emu.pc(), PROGRAM_START as u16);
        assert_eq!(emu.registers()[0], 0);
        assert_eq!(emu.quirks(), quirks);
        assert!(!emu.keypad().is_pressed(Chip8Key::KEY_3));
        assert_eq!(emu.snapshot().code_range, PROGRAM_START..PROGRAM_START + 6);

        // RNG state preserved (advances rather than re-seeding)
        emu.step_instruction().unwrap();
        emu.step_instruction().unwrap();
        assert_ne!(emu.registers()[1], first_rand);

        // PC out of bounds error
        emu.pc = (RAM_SIZE - 1) as u16;
        assert_eq!(
            emu.step_instruction(),
            Err(EmulatorError::ProgramCounterOutOfBounds((RAM_SIZE - 1) as u16))
        );

        // Reset with no ROM loaded stays clean
        let mut empty = Emulator::with_quirks(Quirks::super_chip());
        empty.v[0] = 9;
        empty.reset();
        assert_eq!(empty.registers()[0], 0);
        assert_eq!(empty.quirks(), Quirks::super_chip());
        assert_eq!(empty.snapshot().code_range, PROGRAM_START..PROGRAM_START);
    }

    #[test]
    fn screen_and_keypad_edge_cases() {
        let mut screen = Screen::new();
        assert!(screen.is_dirty());
        screen.clear_dirty();
        assert!(!screen.is_dirty());
        assert!(!screen.pixel(Screen::WIDTH, 0));
        assert!(!screen.pixel(0, Screen::HEIGHT));
        assert!(!screen.draw_sprite(0, 0, &[0x00], true));
        assert!(!screen.is_dirty());
        assert_eq!(screen.pixels().len(), Screen::LEN);

        let mut keypad = Keypad::new();
        assert_eq!(keypad.first_pressed(), None);
        assert_eq!(Chip8Key::from_nibble(0x10), None);
        assert_eq!(Chip8Key::from_nibble(0x0F), Some(Chip8Key::KEY_F));
        assert_eq!(Chip8Key::from_u8_masked(0x2B), Chip8Key::KEY_B);
        keypad.set(Chip8Key::KEY_E, true);
        keypad.set(Chip8Key::KEY_2, true);
        assert_eq!(keypad.first_pressed(), Some(Chip8Key::KEY_2));
        keypad.release_all();
        assert_eq!(keypad.first_pressed(), None);
    }

    #[test]
    fn error_display_messages_are_non_empty() {
        let errors = [
            EmulatorError::RomEmpty,
            EmulatorError::RomTooLarge { size: 4000, max: 3584 },
            EmulatorError::StackOverflow,
            EmulatorError::StackUnderflow,
            EmulatorError::ProgramCounterOutOfBounds(0x0FFF),
            EmulatorError::InvalidInstruction(0xFFFF),
        ];
        for err in errors {
            assert!(!err.to_string().is_empty());
        }
    }
}
