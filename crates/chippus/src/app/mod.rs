mod keymap;
mod rom;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::emulator::{
    CpuSnapshot, DEFAULT_CPU_HZ, Emulator, EmulatorError, Quirks, QuirksPreset, Screen, TIMER_HZ,
};
use crate::platform::{ControlFlow, ElementState, KeyCode};

pub use keymap::KeyMap;
pub use rom::{RomEntry, discover_roms};

const MIN_CPU_HZ: u32 = 60;
const MAX_CPU_HZ: u32 = 5000;
const MAX_FRAME_DT_SECS: f64 = 0.1;

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub rom_dir: Option<PathBuf>,
    pub cpu_hz: u32,
    pub quirks: Quirks,
    pub keymap: KeyMap,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            rom_dir: None,
            cpu_hz: DEFAULT_CPU_HZ,
            quirks: Quirks::cosmac_vip(),
            keymap: KeyMap::cosmac_vip(),
        }
    }
}

pub struct AppView<'a> {
    pub cpu: CpuSnapshot<'a>,
    pub framebuffer: &'a [u8; Screen::LEN],
    pub framebuffer_dirty: bool,
    pub paused: bool,
    pub cpu_hz: u32,
    pub roms: &'a [RomEntry],
    pub active_rom: Option<&'a RomEntry>,
    pub last_error: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppCommand {
    LoadRom(PathBuf),
    Pause,
    Resume,
    Reset,
    Step,
    SetCpuHz(u32),
    SetQuirksPreset(QuirksPreset),
    SetQuirks(Quirks),
    ClearError,
    Quit,
}

/// Platform-independent Chippus application coordinator.
pub struct App {
    emulator: Emulator,
    keymap: KeyMap,
    roms: Vec<RomEntry>,
    active_rom: Option<RomEntry>,
    paused: bool,
    cpu_hz: u32,
    cpu_accum: f64,
    timer_accum: f64,
    last_error: Option<String>,
}

impl App {
    pub fn new(config: AppConfig) -> Self {
        let roms = discover_roms(config.rom_dir.as_deref());
        Self::with_roms(config, roms)
    }

    pub fn with_roms(config: AppConfig, roms: Vec<RomEntry>) -> Self {
        Self {
            emulator: Emulator::with_quirks(config.quirks),
            keymap: config.keymap,
            roms,
            active_rom: None,
            paused: false,
            cpu_hz: config.cpu_hz.clamp(MIN_CPU_HZ, MAX_CPU_HZ),
            cpu_accum: 0.0,
            timer_accum: 0.0,
            last_error: None,
        }
    }

    pub fn tick(&mut self, dt: Duration) {
        if self.paused || self.active_rom.is_none() {
            return;
        }

        let clamped_dt = dt.as_secs_f64().min(MAX_FRAME_DT_SECS);
        self.cpu_accum += clamped_dt * f64::from(self.cpu_hz);
        let steps = self.cpu_accum.floor() as usize;
        self.cpu_accum -= steps as f64;

        for _ in 0..steps {
            if let Err(err) = self.emulator.step_instruction() {
                self.paused = true;
                self.last_error = Some(err.to_string());
                self.cpu_accum = 0.0;
                self.timer_accum = 0.0;
                return;
            }
        }

        self.timer_accum += clamped_dt * TIMER_HZ;
        while self.timer_accum >= 1.0 {
            self.emulator.tick_timers();
            self.timer_accum -= 1.0;
        }
    }

    pub fn handle_key(&mut self, key: KeyCode, state: ElementState) {
        if let Some(chip8_key) = self.keymap.map(key) {
            self.emulator
                .set_key(chip8_key, state == ElementState::Pressed);
        }
    }

    pub fn release_all_keys(&mut self) {
        self.emulator.release_all_keys();
    }

    pub fn view(&self) -> AppView<'_> {
        let screen = self.emulator.screen();
        AppView {
            cpu: self.emulator.snapshot(),
            framebuffer: screen.pixels(),
            framebuffer_dirty: screen.is_dirty(),
            paused: self.paused,
            cpu_hz: self.cpu_hz,
            roms: &self.roms,
            active_rom: self.active_rom.as_ref(),
            last_error: self.last_error.as_deref(),
        }
    }

    pub fn frame_presented(&mut self) {
        self.emulator.clear_screen_dirty();
    }

    pub fn load_rom_bytes(
        &mut self,
        name: impl Into<String>,
        path: PathBuf,
        bytes: &[u8],
    ) -> Result<(), EmulatorError> {
        self.emulator.load_rom(bytes)?;
        let category = self
            .roms
            .iter()
            .find(|entry| entry.path == path)
            .and_then(|entry| entry.category.clone());
        self.active_rom = Some(RomEntry {
            name: name.into(),
            category,
            path,
        });
        self.paused = false;
        self.cpu_accum = 0.0;
        self.timer_accum = 0.0;
        self.last_error = None;
        Ok(())
    }

    pub fn apply<I: IntoIterator<Item = AppCommand>>(&mut self, commands: I) -> ControlFlow {
        for command in commands {
            match command {
                AppCommand::LoadRom(path) => self.load_rom_from_path(&path),
                AppCommand::Pause => {
                    self.paused = true;
                }
                AppCommand::Resume => {
                    self.paused = false;
                }
                AppCommand::Reset => {
                    self.emulator.reset();
                    self.cpu_accum = 0.0;
                    self.timer_accum = 0.0;
                    self.last_error = None;
                }
                AppCommand::Step => {
                    self.paused = true;
                    if let Err(err) = self.emulator.step_instruction() {
                        self.last_error = Some(err.to_string());
                    }
                }
                AppCommand::SetCpuHz(hz) => {
                    self.cpu_hz = hz.clamp(MIN_CPU_HZ, MAX_CPU_HZ);
                }
                AppCommand::SetQuirksPreset(preset) => {
                    self.emulator.set_quirks(Quirks::from_preset(preset));
                }
                AppCommand::SetQuirks(quirks) => {
                    self.emulator.set_quirks(quirks);
                }
                AppCommand::ClearError => {
                    self.last_error = None;
                }
                AppCommand::Quit => return ControlFlow::Exit,
            }
        }
        ControlFlow::Continue
    }

    fn load_rom_from_path(&mut self, path: &Path) {
        let bytes = match fs::read(path) {
            Ok(bytes) => bytes,
            Err(err) => {
                self.paused = true;
                self.last_error = Some(format!("Failed to read ROM '{}': {err}", path.display()));
                return;
            }
        };

        let name = path
            .file_stem()
            .or_else(|| path.file_name())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();

        if let Err(err) = self.load_rom_bytes(name, path.to_path_buf(), &bytes) {
            self.paused = true;
            self.last_error = Some(err.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use crate::emulator::Chip8Key;

    use super::*;

    struct TempDirGuard(PathBuf);

    impl TempDirGuard {
        fn new(label: &str) -> Self {
            let unique = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let dir = std::env::temp_dir().join(format!(
                "chippus_test_{label}_{}_{unique}",
                std::process::id()
            ));
            fs::create_dir_all(&dir).expect("create temp test dir");
            Self(dir)
        }
    }

    impl Drop for TempDirGuard {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn keymap_cosmac_vip_and_override() {
        let mut map = KeyMap::cosmac_vip();
        assert_eq!(map.map(KeyCode::Key1), Some(Chip8Key::KEY_1));
        assert_eq!(map.map(KeyCode::Key4), Some(Chip8Key::KEY_C));
        assert_eq!(map.map(KeyCode::Q), Some(Chip8Key::KEY_4));
        assert_eq!(map.map(KeyCode::R), Some(Chip8Key::KEY_D));
        assert_eq!(map.map(KeyCode::A), Some(Chip8Key::KEY_7));
        assert_eq!(map.map(KeyCode::F), Some(Chip8Key::KEY_E));
        assert_eq!(map.map(KeyCode::Z), Some(Chip8Key::KEY_A));
        assert_eq!(map.map(KeyCode::X), Some(Chip8Key::KEY_0));
        assert_eq!(map.map(KeyCode::C), Some(Chip8Key::KEY_B));
        assert_eq!(map.map(KeyCode::V), Some(Chip8Key::KEY_F));
        assert_eq!(map.map(KeyCode::Space), None);

        map.set(KeyCode::Space, Chip8Key::KEY_5);
        assert_eq!(map.map(KeyCode::Space), Some(Chip8Key::KEY_5));
    }

    #[test]
    fn discover_roms_scans_categories_and_sorts() {
        let tmp = TempDirGuard::new("roms");
        let root = &tmp.0;
        fs::create_dir_all(root.join("games")).unwrap();
        fs::create_dir_all(root.join("demos/sub")).unwrap();

        fs::write(root.join("zeta.CH8"), [0x00, 0xE0]).unwrap();
        fs::write(root.join("alpha.ch8"), [0x00, 0xE0]).unwrap();
        fs::write(root.join("notes.txt"), b"ignore me").unwrap();
        fs::write(root.join("games/pong.ch8"), [0x00, 0xE0]).unwrap();
        fs::write(root.join("games/brick.ch8"), [0x00, 0xE0]).unwrap();
        fs::write(root.join("demos/sub/maze.ch8"), [0x00, 0xE0]).unwrap();

        let roms = discover_roms(Some(root));
        let summary: Vec<(Option<&str>, &str)> = roms
            .iter()
            .map(|r| (r.category.as_deref(), r.name.as_str()))
            .collect();

        assert_eq!(
            summary,
            vec![
                (None, "alpha"),
                (None, "zeta"),
                (Some("demos/sub"), "maze"),
                (Some("games"), "brick"),
                (Some("games"), "pong"),
            ]
        );
    }

    #[test]
    fn discover_roms_empty_existing_dir_returns_empty() {
        let tmp = TempDirGuard::new("empty_roms");
        assert!(discover_roms(Some(&tmp.0)).is_empty());
    }

    #[test]
    fn tick_respects_cpu_hz_timer_hz_and_dt_clamping() {
        // 0x6064: LD V0, 100
        // 0xF015: LD DT, V0
        // 0xF018: LD ST, V0
        // 0x7101: ADD V1, 1  (at 0x206)
        // 0x1206: JP 0x206
        let rom = [
            0x60, 0x64, 0xF0, 0x15, 0xF0, 0x18, 0x71, 0x01, 0x12, 0x06,
        ];
        let mut app = App::with_roms(
            AppConfig {
                cpu_hz: 600,
                ..AppConfig::default()
            },
            Vec::new(),
        );
        app.load_rom_bytes("rate", PathBuf::from("rate.ch8"), &rom)
            .unwrap();

        // Advance by 0.05s at 600 Hz => 30 instructions, 3 timer ticks.
        app.tick(Duration::from_millis(50));
        let view = app.view();
        assert_eq!(view.cpu.v[0], 100);
        // First 3 instructions set timers; 27 remaining instructions split across 14 ADD+13 JP.
        assert_eq!(view.cpu.v[1], 14);
        assert_eq!(view.cpu.delay_timer, 97);
        assert_eq!(view.cpu.sound_timer, 97);

        // Large dt (5s) must be clamped to 0.1s => 60 instructions, 6 timer ticks.
        app.tick(Duration::from_secs(5));
        let view = app.view();
        assert_eq!(view.cpu.v[1], 44);
        assert_eq!(view.cpu.delay_timer, 91);
        assert_eq!(view.cpu.sound_timer, 91);
    }

    #[test]
    fn tick_does_nothing_when_paused_or_without_rom() {
        let mut app = App::with_roms(AppConfig::default(), Vec::new());
        app.tick(Duration::from_millis(50));
        assert_eq!(app.view().cpu.pc, 0x200);

        let rom = [0x70, 0x01, 0x12, 0x00];
        app.load_rom_bytes("pause", PathBuf::from("pause.ch8"), &rom)
            .unwrap();
        assert_eq!(app.apply([AppCommand::Pause]), ControlFlow::Continue);
        app.tick(Duration::from_millis(50));
        assert_eq!(app.view().cpu.v[0], 0);
        assert_eq!(app.view().cpu.pc, 0x200);
    }

    #[test]
    fn apply_handles_commands_and_captures_errors_without_exiting() {
        let tmp = TempDirGuard::new("apply");
        let empty_path = tmp.0.join("empty.ch8");
        fs::write(&empty_path, []).unwrap();
        let bad_opcode_path = tmp.0.join("bad.ch8");
        fs::write(&bad_opcode_path, [0xFF, 0xFF]).unwrap();

        let mut app = App::with_roms(AppConfig::default(), Vec::new());

        // Missing file records error and continues.
        let flow = app.apply([AppCommand::LoadRom(tmp.0.join("missing.ch8"))]);
        assert_eq!(flow, ControlFlow::Continue);
        assert!(app.view().last_error.is_some());
        assert!(app.view().paused);

        assert_eq!(app.apply([AppCommand::ClearError]), ControlFlow::Continue);
        assert!(app.view().last_error.is_none());

        // Empty ROM records error and continues.
        let flow = app.apply([AppCommand::LoadRom(empty_path)]);
        assert_eq!(flow, ControlFlow::Continue);
        assert!(app.view().last_error.is_some());
        assert!(app.view().active_rom.is_none());

        // Invalid opcode during tick pauses and records error.
        let flow = app.apply([AppCommand::LoadRom(bad_opcode_path)]);
        assert_eq!(flow, ControlFlow::Continue);
        assert!(app.view().last_error.is_none());
        assert!(!app.view().paused);
        app.tick(Duration::from_millis(16));
        assert!(app.view().paused);
        assert!(app.view().last_error.is_some());

        // Reset clears error and rewinds PC.
        assert_eq!(app.apply([AppCommand::Reset]), ControlFlow::Continue);
        assert!(app.view().last_error.is_none());
        assert_eq!(app.view().cpu.pc, 0x200);

        // Load valid ROM and exercise Step, Pause, Resume, SetCpuHz, SetQuirksPreset, Quit.
        let rom = [0x70, 0x01, 0x12, 0x00];
        app.load_rom_bytes("ok", PathBuf::from("ok.ch8"), &rom)
            .unwrap();
        assert_eq!(app.apply([AppCommand::Step]), ControlFlow::Continue);
        assert!(app.view().paused);
        assert_eq!(app.view().cpu.v[0], 1);

        assert_eq!(app.apply([AppCommand::Resume]), ControlFlow::Continue);
        assert!(!app.view().paused);

        assert_eq!(app.apply([AppCommand::SetCpuHz(10)]), ControlFlow::Continue);
        assert_eq!(app.view().cpu_hz, MIN_CPU_HZ);
        assert_eq!(
            app.apply([AppCommand::SetCpuHz(99_999)]),
            ControlFlow::Continue
        );
        assert_eq!(app.view().cpu_hz, MAX_CPU_HZ);

        assert_eq!(
            app.apply([AppCommand::SetQuirksPreset(QuirksPreset::SuperChip)]),
            ControlFlow::Continue
        );
        assert_eq!(app.view().cpu.quirks, Quirks::super_chip());

        assert_eq!(app.apply([AppCommand::Quit]), ControlFlow::Exit);
    }

    #[test]
    fn key_events_and_frame_presented() {
        // 0xA000: LD I, 0x000
        // 0xD015: DRW V0, V1, 5
        let rom = [0xA0, 0x00, 0xD0, 0x15];
        let mut app = App::with_roms(AppConfig::default(), Vec::new());
        app.load_rom_bytes("draw", PathBuf::from("draw.ch8"), &rom)
            .unwrap();

        app.handle_key(KeyCode::Q, ElementState::Pressed);
        assert!(app.view().cpu.keypad[Chip8Key::KEY_4.index()]);
        app.release_all_keys();
        assert!(!app.view().cpu.keypad[Chip8Key::KEY_4.index()]);

        app.apply([AppCommand::Step, AppCommand::Step]);
        assert!(app.view().framebuffer_dirty);
        app.frame_presented();
        assert!(!app.view().framebuffer_dirty);
    }
}
