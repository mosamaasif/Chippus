# Chippus

A CHIP-8 emulator with a decoupled GUI workspace, written in Rust 2024.

[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://github.com/mosamaasif/Chippus/blob/master/LICENSE)

## About

Chippus is a [CHIP-8](https://en.wikipedia.org/wiki/CHIP-8) emulator written in Rust with a clean 4-crate workspace architecture that separates the pure emulator and application core from windowing and rendering backends. It ships with 80+ bundled ROMs (games, demos, hi-res programs, and tests), an interactive debugger, configurable CPU clock speed, COSMAC VIP / SUPER-CHIP quirk presets, and live display tinting.

## Demo

![Chippus Demo](images/demo.gif)

## Features

- Full CHIP-8 instruction set emulation with configurable COSMAC VIP and SUPER-CHIP quirk presets
- Zero-GPU core crate (`chippus`) with backend-agnostic window, surface, render, and frontend traits
- `egui` + `wgpu` UI with resizable ROM browser, CPU debugger/disassembly view, about/keypad panel, and live error banner
- Pause, Start/Resume, Step, Reset, CPU clock control (`60`–`5000 Hz`), and real-time display tint picker
- 80+ bundled ROMs (games, demos, hi-res, and utility programs)
- Drop additional `.ch8` ROMs into the `roms/` folder and they appear automatically

## Workspace Architecture

| Crate | Path | Dependencies | Role |
|---|---|---|---|
| `chippus` | `crates/chippus` | `raw-window-handle` only | CHIP-8 emulator core, `App` coordinator, ROM discovery, `KeyMap`, and platform traits |
| `chippus-winit` | `crates/chippus-winit` | `chippus`, `winit 0.30.13` | Windowing and event-loop backend (no GPU or UI dependencies) |
| `chippus-wgpu-egui` | `crates/chippus-wgpu-egui` | `chippus`, `wgpu 30.0`, `egui 0.38.1`, `egui-wgpu 0.38.1`, `pollster 1.0` | `wgpu` + `egui` rendering and UI backend (no `winit` dependency) |
| `chippus-app` | `crates/chippus-app` | `chippus`, `chippus-winit`, `chippus-wgpu-egui` | Thin binary composition root producing `chippus` |

### Built With

- [Rust](https://www.rust-lang.org) — Edition 2024 (MSRV 1.95+)
- [winit](https://github.com/rust-windowing/winit) (`0.30.13`) — window management and input events
- [wgpu](https://wgpu.rs/) (`30.0`) — modern cross-platform GPU rendering
- [egui](https://github.com/emilk/egui) (`0.38.1`) & `egui-wgpu` (`0.38.1`) — immediate-mode UI and nearest-neighbor display rendering
- [pollster](https://github.com/zesterer/pollster) (`1.0`) — lightweight async executor for GPU initialization

## Swapping Backends

`chippus::run` accepts any implementation of `chippus::platform::Frontend`. You can either implement `Frontend` directly (e.g., for headless runners, web canvases, or terminal UIs), or mix and match independent backends through `CompositeFrontend`:

```rust
use chippus::app::{App, AppConfig};
use chippus::platform::{CompositeFrontend, LogicalSize, WindowConfig};

let app = App::new(AppConfig::default());
let window_config = WindowConfig {
    title: "Chippus".to_string(),
    size: LogicalSize { width: 1360.0, height: 760.0 },
    min_size: Some(LogicalSize { width: 900.0, height: 520.0 }),
    resizable: true,
};

let frontend = CompositeFrontend::new(
    MyWindowBackend::new(),      // impl WindowBackend
    window_config,
    MyRenderBackendFactory::new(), // impl RenderBackendFactory (or FnMut(SurfaceHandle) -> Result<R, E>)
);

chippus::run(app, frontend)?;
```

- Swap **windowing** (e.g., SDL, GLFW, custom headless harness) by implementing `WindowBackend` and `WindowSurface`.
- Swap **rendering/UI** (e.g., OpenGL, softbuffer, custom shaders) by implementing `RenderBackend` and `RenderBackendFactory` (or passing a closure).
- Swap **everything** by implementing `Frontend` directly.

See `crates/chippus/tests/swappable_backends.rs` for complete headless mock implementations of both patterns.

## Keypad Mapping (COSMAC VIP)

| Keyboard | CHIP-8 Keypad |
|---|---|
| `1` `2` `3` `4` | `1` `2` `3` `C` |
| `Q` `W` `E` `R` | `4` `5` `6` `D` |
| `A` `S` `D` `F` | `7` `8` `9` `E` |
| `Z` `X` `C` `V` | `A` `0` `B` `F` |

Press `Escape` (when a UI widget does not have keyboard focus) to exit.

## Getting Started

### Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) `1.95+` (Edition 2024)

### Building & Running

```sh
git clone https://github.com/mosamaasif/Chippus.git
cd Chippus
cargo run
```

Select a ROM from the ROM browser sidebar on the right to start running it. Use the toolbar to pause/resume, step through instructions, reset, adjust CPU speed, switch COSMAC VIP / SUPER-CHIP quirks, and pick a display tint color.

To add more ROMs, place `.ch8` files in the `roms/` folder (subdirectories become categories) and relaunch.

### Testing

```sh
cargo test --workspace
```

## License

Distributed under the MIT License. See [LICENSE](LICENSE) for details.
