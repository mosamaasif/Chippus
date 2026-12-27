use rand::prelude::ThreadRng;
use rand::Rng;
use std::fs;
use std::path::PathBuf;

use crate::emulator::keyboard::Keyboard;
use crate::emulator::screen::Screen;

pub const DEFAULT_CPU_FREQ_HZ: f32 = 500.0;
const TIMER_FREQ_HZ: f32 = 60.0;
const TIMER_PERIOD: f32 = 1.0 / TIMER_FREQ_HZ;
const MAX_FRAME_DT: f32 = 0.1;

pub struct Emulator {
    pub ram: [u8; 4096], // The actual Memory or RAM
    pub stack: Vec<u16>, // 16 entires of 16 bits each
    pub v: [u8; 16],     // 8-bit 16 registers (v0-vF)
    pub i: u16,          // The 16-bit Index Register
    pub pc: u16,         // 16-bit program counter
    pub delay_timer: u8, // 8-bit delay timer
    pub sound_timer: u8, // 8-bit sound timer
    pub cpu_freq_hz: f32,
    timer_acc: f32,      // accumulated time for 60Hz delay/sound timers
    cpu_acc: f32,        // accumulated time for CPU cycles

    pub screen: Screen,     // screen structure
    pub keyboard: Keyboard, // keyboard structure
    pub pause: bool,        // a way to pause emulator,
    rom_len: usize,         // size of rom loaded into memory or length of code
    rng: ThreadRng,
}

impl Emulator {
    pub fn new() -> Emulator {
        let fonts = [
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

        let mut emu = Emulator {
            pc: 0x200 as u16,
            ram: [0u8; 4096],
            stack: Vec::new(),
            v: [0; 16],
            i: 0,
            delay_timer: 0,
            sound_timer: 0,
            cpu_freq_hz: DEFAULT_CPU_FREQ_HZ,
            screen: Screen::new(),
            keyboard: Keyboard::new(),
            pause: true,
            rom_len: 0,
            timer_acc: 0.0f32,
            cpu_acc: 0.0f32,
            rng: ThreadRng::default(),
        };

        emu.ram[..fonts.len()].copy_from_slice(&fonts[..]);

        emu
    }

    fn fetch_instruction(&self) -> u16 {
        (self.ram[(self.pc as usize)] as u16) << 8 | (self.ram[(self.pc as usize) + 1] as u16)
    }

    fn execute_instruction(&mut self, instruction: u16) {
        let nibbles = (
            ((instruction & 0xF000) >> 12) as u8,
            ((instruction & 0x0F00) >> 8) as u8,
            ((instruction & 0x00F0) >> 4) as u8,
            (instruction & 0x000F) as u8,
        );

        self.pc += 2;

        match nibbles {
            (0x0, 0x0, 0xE, _) => {
                match nibbles.3 {
                    // This is used to clear the screen (CLS) (00E0)
                    0 => self.screen.clear(),
                    // Returns from a subroutine (RET) (00EE)
                    0xE => {
                        if let Some(address) = self.stack.pop() {
                            self.pc = address
                        }
                    }
                    _ => (),
                }
            }

            // Jump to address nnn (JP addr) (1nnn)
            (0x1, _, _, _) => {
                self.pc = instruction & 0x0FFF;
            }

            // calls subroutine at address nnn(CALL addr) (2nnn)
            (0x2, _, _, _) => {
                self.stack.push(self.pc);
                self.pc = instruction & 0x0FFF;
            }

            // if value at register x is equal to kk, then skip next instruction (SE Vx, byte) (3xkk)
            (0x3, _, _, _) => {
                if self.v[nibbles.1 as usize] == ((instruction & 0x00FF) as u8) {
                    self.pc += 2;
                }
            }

            // if value at register x is not equal to kk, then skip next instruction (SNE Vx, byte) (4xkk)
            (0x4, _, _, _) => {
                if self.v[nibbles.1 as usize] != ((instruction & 0x00FF) as u8) {
                    self.pc += 2;
                }
            }

            // if value at register x is equal to register y, then skip next instruction (SE Vx, Vy) (5xy0)
            (0x5, _, _, 0x0) => {
                if self.v[nibbles.1 as usize] == self.v[nibbles.2 as usize] {
                    self.pc += 2;
                }
            }

            // put value kk into register x (LD Vx, byte) (6xkk)
            (0x6, _, _, _) => {
                self.v[nibbles.1 as usize] = (instruction & 0x00FF) as u8;
            }

            // add value kk into register x (ADD Vx, byte) (7xkk)
            (0x7, _, _, _) => {
                let x = nibbles.1 as usize;
                self.v[x] = self.v[x].wrapping_add((instruction & 0x00FF) as u8);
            }

            (0x8, _, _, _) => {
                match nibbles.3 {
                    // set value of register Vy into Vx (LD Vx, Vy) (8xy0)
                    0x0 => self.v[nibbles.1 as usize] = self.v[nibbles.2 as usize],
                    // OR value of register Vy with Vx and set in Vx (OR Vx, Vy) (8xy1)
                    0x1 => self.v[nibbles.1 as usize] |= self.v[nibbles.2 as usize],
                    // AND value of register Vy with Vx and set in Vx (AND Vx, Vy) (8xy2)
                    0x2 => self.v[nibbles.1 as usize] &= self.v[nibbles.1 as usize],
                    // XOR value of register Vy with Vx and set in Vx (XOR Vx, Vy) (8xy3)
                    0x3 => self.v[nibbles.1 as usize] ^= self.v[nibbles.2 as usize],
                    // ADD value of register Vy into Vx and set in Vx (ADD Vx, Vy) (8xy4)
                    0x4 => {
                        let x = nibbles.1 as usize;
                        let y = nibbles.2 as usize;
                        let (res, overflow) = self.v[x].overflowing_add(self.v[y]);

                        self.v[x] = res;
                        self.v[0xF] = overflow as u8;
                    }
                    // SUB value of register Vy from Vx and set in Vx (SUB Vx, Vy) (8xy5)
                    0x5 => {
                        let x = nibbles.1 as usize;
                        let y = nibbles.2 as usize;
                        let (res, overflow) = self.v[x].overflowing_sub(self.v[y]);

                        self.v[x] = res;
                        self.v[0xF] = !overflow as u8;
                    }
                    // Shift right Vx by 1 (SHR Vx) {, Vy} (8xy6)
                    0x6 => {
                        let x = nibbles.1 as usize;
                        self.v[0xF] = self.v[x] & 1;
                        self.v[x] >>= 1;
                    }
                    // SUB value of register Vx from Vy and set in Vx (SUBN Vx, Vy) (8xy7)
                    0x7 => {
                        let x = nibbles.1 as usize;
                        let y = nibbles.2 as usize;
                        let (res, overflow) = self.v[y].overflowing_sub(self.v[x]);

                        self.v[x] = res;
                        self.v[0xF] = !overflow as u8;
                    }
                    // Shift left Vx by 1 (SHL Vx) {, Vy} (8xyE)
                    0xE => {
                        let x = nibbles.1 as usize;
                        self.v[0xF] = self.v[x] >> 7;
                        self.v[x] <<= 1;
                    }
                    _ => (),
                }
            }

            (0x9, _, _, 0x0) => {
                if self.v[nibbles.1 as usize] != self.v[nibbles.2 as usize] {
                    self.pc += 2;
                }
            }

            // set i to nnn (LD I, addr) (Annn)
            (0xA, _, _, _) => {
                self.i = instruction & 0x0FFF;
            }

            // jump to v0 + nnn (JP v0, addr) (Annn)
            (0xB, _, _, _) => {
                self.pc = (instruction & 0x0FFF) + (self.v[0] as u16);
            }

            // random value AND kk and set value in Vx register (RNG Vx, byte) (Cxkk)
            (0xC, _, _, _) => {
                self.v[nibbles.1 as usize] = self.rng.gen::<u8>() & ((instruction & 0x00FF) as u8);
            }

            // display n-byte sprite starting at memory location I at (Vx, Vy), set VF = collision (DRW Vx, Vy, nibble) (Dxyn)
            (0xD, _, _, _) => {
                let x_coord = self.v[nibbles.1 as usize] as usize;
                let y_coord = self.v[nibbles.2 as usize] as usize;

                self.v[0xF] = self.screen.draw(
                    (x_coord, y_coord),
                    &self.ram[(self.i as usize)..((self.i + (nibbles.3 as u16)) as usize)],
                ) as u8;
            }

            (0xE, _, _, _) => {
                match (nibbles.2, nibbles.3) {
                    // if key with value Vx is pressed, skip next instruction (SKP Vx) (Ex9E)
                    (0x9, 0xE) => {
                        if self
                            .keyboard
                            .is_key_pressed(self.v[nibbles.1 as usize] as usize)
                        {
                            self.pc += 2;
                        }
                    }
                    // if key with value Vx is not pressed, skip next instruction (SKP Vx) (Ex9E)
                    (0xA, 0x1) => {
                        if !self
                            .keyboard
                            .is_key_pressed(self.v[nibbles.1 as usize] as usize)
                        {
                            self.pc += 2;
                        }
                    }
                    _ => (),
                }
            }

            (0xF, _, _, _) => {
                match (nibbles.2, nibbles.3) {
                    // value of delay timer in  Vx (LD Vx, DT) (Fx07)
                    (0x0, 0x7) => self.v[nibbles.1 as usize] = self.delay_timer,
                    // wait until key pressed, and store in  Vx (LD Vx, K) (Fx0A)
                    (0x0, 0xA) => {
                        if let Some(key) = self.keyboard.get_pressed_key() {
                            self.v[nibbles.1 as usize] = key;
                        } else {
                            self.pc -= 2; // move it back, so it stays on this instruction without halting thread
                        }
                    }
                    // set delay timer value equal to Vx (LD DT, Vx) (Fx15)
                    (0x1, 0x5) => {
                        self.delay_timer = self.v[nibbles.1 as usize];
                    }
                    // set sound timer equal to Vx (LD ST, Vx) (Fx18)
                    (0x1, 0x8) => {
                        self.sound_timer = self.v[nibbles.1 as usize];
                    }

                    // set i to i + Vx (ADD I, Vx) (Fx1E)
                    (0x1, 0xE) => {
                        self.i += self.v[nibbles.1 as usize] as u16;
                    }

                    // set i equal to location of sprite = Vx value (ADD I, Vx) (Fx29)
                    (0x2, 0x9) => {
                        self.i = self.v[nibbles.1 as usize] as u16 * 5;
                    }

                    // store BCD representation of Vx in memory locations I, I+1, and I+2 (LD B, Vx) (Fx33)
                    (0x3, 0x3) => {
                        let x = nibbles.1 as usize;
                        self.ram[self.i as usize] = self.v[x] / 100;
                        self.ram[(self.i as usize) + 1] = (self.v[x] / 10) % 10;
                        self.ram[(self.i as usize) + 2] = self.v[x] % 10;
                    }

                    // store register V0 to Vx values in memory starting from location at reg (LD[I], Vx) (Fx55)
                    (0x5, 0x5) => {
                        let x = nibbles.1 as u16;
                        self.ram[(self.i as usize)..((self.i + x + 1) as usize)]
                            .copy_from_slice(&self.v[0..((x + 1) as usize)]);
                        self.i += x + 1;
                    }

                    // store register V0 to Vx equal to values in memory starting from location at I (LD Vx, [I]) (Fx56)
                    (0x5, 0x6) => {
                        let x = nibbles.1 as u16;
                        self.v[0..((x + 1) as usize)].copy_from_slice(
                            &self.ram[(self.i as usize)..((self.i + x + 1) as usize)],
                        );
                        self.i += x + 1;
                    }
                    _ => (),
                }
            }

            // To enter a subroutine (SYS addr) (0nnn)
            (0, _, _, _) => {
                // ignoring 0nnn, this is for older computer.
            }

            _ => {}
        }
    }

    pub fn execute_cycle(&mut self, dt: f32) {
        if self.pause {
            return;
        }
        let dt = dt.clamp(0.0, MAX_FRAME_DT);

        self.update_timers(dt);

        if self.cpu_freq_hz > 0.0 {
            let cycle_period = 1.0 / self.cpu_freq_hz;
            self.cpu_acc += dt;
            while self.cpu_acc >= cycle_period {
                self.cpu_acc -= cycle_period;
                self.step_instruction();
            }
        }
    }

    /// Executes a single CHIP-8 instruction immediately (used by the STEP button).
    pub fn step_instruction(&mut self) {
        let instruction = self.fetch_instruction();
        self.execute_instruction(instruction);
    }

    pub fn load_rom(&mut self, romfile: &PathBuf) {
        // Reset emulator
        *self = Self::new();

        // Load ROM from file
        let contents = match fs::read(romfile) {
            Err(e) => {
                println!(
                    "Failed to read file: '{0}', [ERROR]: {1}",
                    romfile.display(),
                    e
                );
                std::process::exit(0)
            }
            Ok(f) => f,
        };

        // Copy rom in memory
        self.ram[(0x200 as usize)..(0x200 + contents.len() as usize)]
            .copy_from_slice(&contents[..]);
        self.rom_len = contents.len();

        self.pause = false;
        self.rng = rand::thread_rng();
    }

    pub fn code_memory_location(&self) -> (usize, usize) {
        (0x200, 0x200 + self.rom_len)
    }

    fn update_timers(&mut self, dt: f32) {
        if self.delay_timer == 0 && self.sound_timer == 0 {
            self.timer_acc = 0.0;
            return;
        }
        self.timer_acc += dt;
        while self.timer_acc >= TIMER_PERIOD {
            self.timer_acc -= TIMER_PERIOD;
            if self.delay_timer > 0 {
                self.delay_timer -= 1;
            }
            if self.sound_timer > 0 {
                self.sound_timer -= 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Loads a tiny ROM that increments V0 by 1 in an infinite loop:
    /// 0x200: 7001 (ADD V0, 1)
    /// 0x202: 1200 (JP 0x200)
    fn load_counter_loop(emu: &mut Emulator) {
        emu.ram[0x200] = 0x70;
        emu.ram[0x201] = 0x01;
        emu.ram[0x202] = 0x12;
        emu.ram[0x203] = 0x00;
        emu.rom_len = 4;
        emu.pc = 0x200;
        emu.pause = false;
    }

    #[test]
    fn cpu_and_timers_are_decoupled() {
        let mut emu = Emulator::new();
        load_counter_loop(&mut emu);
        emu.cpu_freq_hz = 600.0;
        emu.delay_timer = 100;
        emu.sound_timer = 100;

        // 0.1s at 600Hz CPU = 60 instructions = 30 iterations of (ADD V0,1; JP 0x200).
        // 0.1s at 60Hz timers = 6 ticks.
        for _ in 0..10 {
            emu.execute_cycle(0.01);
        }
        assert_eq!(emu.v[0], 30);
        assert!(
            emu.delay_timer == 94 || emu.delay_timer == 95,
            "unexpected delay_timer: {}",
            emu.delay_timer
        );
        assert_eq!(emu.sound_timer, emu.delay_timer);

        // Doubling CPU frequency changes instruction throughput without altering timer rate.
        let prev_v0 = emu.v[0];
        let prev_dt = emu.delay_timer;
        emu.cpu_freq_hz = 1200.0;
        for _ in 0..10 {
            emu.execute_cycle(0.01);
        }
        assert_eq!(emu.v[0] - prev_v0, 60);
        let timer_drop = prev_dt - emu.delay_timer;
        assert!(
            timer_drop == 6 || timer_drop == 5,
            "unexpected timer drop: {}",
            timer_drop
        );
    }

    #[test]
    fn timers_do_not_underflow() {
        let mut emu = Emulator::new();
        load_counter_loop(&mut emu);
        emu.delay_timer = 2;
        emu.sound_timer = 1;

        emu.execute_cycle(0.1);
        assert_eq!(emu.delay_timer, 0);
        assert_eq!(emu.sound_timer, 0);
    }

    #[test]
    fn step_instruction_runs_exactly_one_instruction() {
        let mut emu = Emulator::new();
        load_counter_loop(&mut emu);
        emu.pause = true;

        emu.step_instruction();
        assert_eq!(emu.v[0], 1);
        assert_eq!(emu.pc, 0x202);
    }
}
