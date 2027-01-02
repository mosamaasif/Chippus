use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chippus::app::{App, AppCommand, AppConfig, AppView};
use chippus::emulator::Chip8Key;
use chippus::platform::{
    CompositeError, CompositeFrontend, ControlFlow, CursorIcon, ElementState, FrameContext,
    Frontend, KeyCode, LogicalSize, MouseButton, PhysicalSize, PlatformEvent, RenderBackend,
    RenderOutput, ScrollDelta, SurfaceHandle, WindowBackend, WindowConfig, WindowEventHandler,
    WindowSurface,
};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};

#[derive(Debug)]
struct MockError(&'static str);

impl fmt::Display for MockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl std::error::Error for MockError {}

#[derive(Default)]
struct SurfaceState {
    size: PhysicalSize,
    scale_factor: f64,
    cursors: Vec<CursorIcon>,
    redraws: usize,
}

struct MockSurface {
    state: Arc<Mutex<SurfaceState>>,
}

impl HasWindowHandle for MockSurface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl HasDisplayHandle for MockSurface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        Err(HandleError::Unavailable)
    }
}

impl WindowSurface for MockSurface {
    fn physical_size(&self) -> PhysicalSize {
        self.state.lock().unwrap().size
    }

    fn scale_factor(&self) -> f64 {
        self.state.lock().unwrap().scale_factor
    }

    fn set_cursor(&self, cursor: CursorIcon) {
        self.state.lock().unwrap().cursors.push(cursor);
    }

    fn request_redraw(&self) {
        self.state.lock().unwrap().redraws += 1;
    }
}

enum ScriptStep {
    Event(PlatformEvent),
    Redraw(Duration),
    DestroySurface,
}

struct MockWindowBackend {
    surface_state: Arc<Mutex<SurfaceState>>,
    steps: Vec<ScriptStep>,
    recorded_config: Arc<Mutex<Option<WindowConfig>>>,
    saw_exit: Arc<Mutex<bool>>,
}

impl WindowBackend for MockWindowBackend {
    type Error = MockError;

    fn run(
        self,
        config: WindowConfig,
        handler: &mut dyn WindowEventHandler,
    ) -> Result<(), Self::Error> {
        *self.recorded_config.lock().unwrap() = Some(config);
        let surface = SurfaceHandle::new(MockSurface {
            state: Arc::clone(&self.surface_state),
        });
        if handler.on_surface_created(surface) == ControlFlow::Exit {
            *self.saw_exit.lock().unwrap() = true;
            return Ok(());
        }

        for step in self.steps {
            let flow = match step {
                ScriptStep::Event(ev) => handler.on_event(ev),
                ScriptStep::Redraw(dt) => handler.on_redraw(dt),
                ScriptStep::DestroySurface => {
                    handler.on_surface_destroyed();
                    ControlFlow::Continue
                }
            };
            if flow == ControlFlow::Exit {
                *self.saw_exit.lock().unwrap() = true;
                break;
            }
        }

        handler.on_surface_destroyed();
        Ok(())
    }
}

struct RenderObservation {
    events: Vec<PlatformEvent>,
    resizes: Vec<(PhysicalSize, f64)>,
    frames: Vec<(Duration, Duration, PhysicalSize, f64, bool, bool)>,
    key_4_states: Vec<bool>,
    dropped: bool,
}

struct PlannedOutput {
    commands: Vec<AppCommand>,
    cursor: Option<CursorIcon>,
    wants_keyboard: bool,
}

struct MockRenderBackend {
    obs: Arc<Mutex<RenderObservation>>,
    scripted_outputs: Vec<PlannedOutput>,
    fail_on_frame: Option<usize>,
    frame_index: usize,
}

impl RenderBackend for MockRenderBackend {
    type Error = MockError;

    fn handle_event(&mut self, event: &PlatformEvent) {
        self.obs.lock().unwrap().events.push(event.clone());
    }

    fn resize(&mut self, size: PhysicalSize, scale_factor: f64) {
        self.obs.lock().unwrap().resizes.push((size, scale_factor));
    }

    fn render(
        &mut self,
        ctx: &FrameContext,
        view: &AppView<'_>,
    ) -> Result<RenderOutput, Self::Error> {
        let idx = self.frame_index;
        self.frame_index += 1;
        if self.fail_on_frame == Some(idx) {
            return Err(MockError("injected render failure"));
        }

        let mut obs = self.obs.lock().unwrap();
        obs.frames.push((
            ctx.dt,
            ctx.elapsed,
            ctx.physical_size,
            ctx.scale_factor,
            view.framebuffer_dirty,
            view.paused,
        ));
        obs.key_4_states.push(view.cpu.keypad[Chip8Key::KEY_4.index()]);
        drop(obs);

        if idx < self.scripted_outputs.len() {
            let planned = &self.scripted_outputs[idx];
            Ok(RenderOutput {
                commands: planned.commands.clone(),
                cursor: planned.cursor,
                wants_keyboard: planned.wants_keyboard,
            })
        } else {
            Ok(RenderOutput::default())
        }
    }
}

impl Drop for MockRenderBackend {
    fn drop(&mut self) {
        self.obs.lock().unwrap().dropped = true;
    }
}

fn default_window_config() -> WindowConfig {
    WindowConfig {
        title: "Headless Test".to_string(),
        size: LogicalSize {
            width: 800.0,
            height: 600.0,
        },
        min_size: None,
        resizable: true,
    }
}

#[test]
fn composite_frontend_wires_lifecycle_events_input_and_commands() {
    let surface_state = Arc::new(Mutex::new(SurfaceState {
        size: PhysicalSize {
            width: 640,
            height: 480,
        },
        scale_factor: 1.0,
        cursors: Vec::new(),
        redraws: 0,
    }));
    let obs = Arc::new(Mutex::new(RenderObservation {
        events: Vec::new(),
        resizes: Vec::new(),
        frames: Vec::new(),
        key_4_states: Vec::new(),
        dropped: false,
    }));
    let recorded_config = Arc::new(Mutex::new(None));
    let saw_exit = Arc::new(Mutex::new(false));

    let steps = vec![
        ScriptStep::Event(PlatformEvent::Resized(PhysicalSize {
            width: 1024,
            height: 768,
        })),
        ScriptStep::Event(PlatformEvent::ScaleFactorChanged {
            scale_factor: 2.0,
            new_inner_size: PhysicalSize {
                width: 2048,
                height: 1536,
            },
        }),
        // Press Q (maps to CHIP-8 key 4).
        ScriptStep::Event(PlatformEvent::Key {
            physical: Some(KeyCode::Q),
            logical: Some(KeyCode::Q),
            state: ElementState::Pressed,
            repeat: false,
            text: Some("q".to_string()),
        }),
        // Frame 0: key 4 is pressed; cursor set to PointingHand; renderer claims keyboard.
        ScriptStep::Redraw(Duration::from_millis(16)),
        // Focus loss releases keys even while wants_keyboard is true.
        ScriptStep::Event(PlatformEvent::Focused(false)),
        // Escape must be suppressed while wants_keyboard is true.
        ScriptStep::Event(PlatformEvent::Key {
            physical: Some(KeyCode::Escape),
            logical: Some(KeyCode::Escape),
            state: ElementState::Pressed,
            repeat: false,
            text: None,
        }),
        // Pointer and wheel events still reach the renderer.
        ScriptStep::Event(PlatformEvent::PointerButton {
            button: MouseButton::Primary,
            state: ElementState::Pressed,
        }),
        ScriptStep::Event(PlatformEvent::MouseWheel(ScrollDelta::Lines {
            x: 0.0,
            y: 1.0,
        })),
        // Frame 1: duplicate PointingHand cursor must be deduplicated; emits Pause; releases keyboard.
        ScriptStep::Redraw(Duration::from_millis(16)),
        // Frame 2: should observe paused == true; changes cursor to Text; emits Quit.
        ScriptStep::Redraw(Duration::from_millis(16)),
    ];

    let window = MockWindowBackend {
        surface_state: Arc::clone(&surface_state),
        steps,
        recorded_config: Arc::clone(&recorded_config),
        saw_exit: Arc::clone(&saw_exit),
    };

    let obs_for_factory = Arc::clone(&obs);
    let factory = move |_surface: SurfaceHandle| -> Result<MockRenderBackend, MockError> {
        Ok(MockRenderBackend {
            obs: Arc::clone(&obs_for_factory),
            scripted_outputs: vec![
                PlannedOutput {
                    commands: Vec::new(),
                    cursor: Some(CursorIcon::PointingHand),
                    wants_keyboard: true,
                },
                PlannedOutput {
                    commands: vec![AppCommand::Pause],
                    cursor: Some(CursorIcon::PointingHand),
                    wants_keyboard: false,
                },
                PlannedOutput {
                    commands: vec![AppCommand::Quit],
                    cursor: Some(CursorIcon::Text),
                    wants_keyboard: false,
                },
            ],
            fail_on_frame: None,
            frame_index: 0,
        })
    };

    let mut app = App::with_roms(AppConfig::default(), Vec::new());
    app.load_rom_bytes("idle", PathBuf::from("idle.ch8"), &[0x12, 0x00])
        .unwrap();

    let frontend = CompositeFrontend::new(window, default_window_config(), factory);
    chippus::run(app, frontend).expect("composite frontend run succeeds");

    assert_eq!(
        recorded_config.lock().unwrap().as_ref().unwrap().title,
        "Headless Test"
    );
    assert!(*saw_exit.lock().unwrap());
    assert_eq!(
        surface_state.lock().unwrap().cursors,
        vec![CursorIcon::PointingHand, CursorIcon::Text]
    );

    let obs = obs.lock().unwrap();
    assert!(obs.dropped);
    assert_eq!(
        obs.resizes,
        vec![
            (
                PhysicalSize {
                    width: 1024,
                    height: 768
                },
                1.0
            ),
            (
                PhysicalSize {
                    width: 2048,
                    height: 1536
                },
                2.0
            ),
        ]
    );
    assert_eq!(obs.events.len(), 7);
    assert_eq!(obs.frames.len(), 3);
    assert_eq!(obs.key_4_states, vec![true, false, false]);
    assert!(!obs.frames[0].5);
    assert!(!obs.frames[1].5);
    assert!(obs.frames[2].5);
}

#[test]
fn composite_frontend_escape_exits_when_renderer_does_not_want_keyboard() {
    let surface_state = Arc::new(Mutex::new(SurfaceState {
        size: PhysicalSize {
            width: 320,
            height: 240,
        },
        scale_factor: 1.0,
        cursors: Vec::new(),
        redraws: 0,
    }));
    let obs = Arc::new(Mutex::new(RenderObservation {
        events: Vec::new(),
        resizes: Vec::new(),
        frames: Vec::new(),
        key_4_states: Vec::new(),
        dropped: false,
    }));
    let saw_exit = Arc::new(Mutex::new(false));
    let window = MockWindowBackend {
        surface_state,
        steps: vec![ScriptStep::Event(PlatformEvent::Key {
            physical: Some(KeyCode::Escape),
            logical: None,
            state: ElementState::Pressed,
            repeat: false,
            text: None,
        })],
        recorded_config: Arc::new(Mutex::new(None)),
        saw_exit: Arc::clone(&saw_exit),
    };
    let obs_for_factory = Arc::clone(&obs);
    let factory = move |_surface: SurfaceHandle| -> Result<MockRenderBackend, MockError> {
        Ok(MockRenderBackend {
            obs: Arc::clone(&obs_for_factory),
            scripted_outputs: Vec::new(),
            fail_on_frame: None,
            frame_index: 0,
        })
    };

    let app = App::with_roms(AppConfig::default(), Vec::new());
    chippus::run(app, CompositeFrontend::new(window, default_window_config(), factory)).unwrap();
    assert!(*saw_exit.lock().unwrap());
    assert!(obs.lock().unwrap().dropped);
}

#[test]
fn composite_frontend_propagates_init_and_render_errors() {
    let surface_state = Arc::new(Mutex::new(SurfaceState {
        size: PhysicalSize {
            width: 320,
            height: 240,
        },
        scale_factor: 1.0,
        cursors: Vec::new(),
        redraws: 0,
    }));
    let init_window = MockWindowBackend {
        surface_state: Arc::clone(&surface_state),
        steps: Vec::new(),
        recorded_config: Arc::new(Mutex::new(None)),
        saw_exit: Arc::new(Mutex::new(false)),
    };
    let init_err = chippus::run(
        App::with_roms(AppConfig::default(), Vec::new()),
        CompositeFrontend::new(init_window, default_window_config(), |_s| {
            Err::<MockRenderBackend, MockError>(MockError("init boom"))
        }),
    )
    .expect_err("init failure should propagate");
    assert!(matches!(init_err, CompositeError::RendererInit(MockError("init boom"))));

    let obs = Arc::new(Mutex::new(RenderObservation {
        events: Vec::new(),
        resizes: Vec::new(),
        frames: Vec::new(),
        key_4_states: Vec::new(),
        dropped: false,
    }));
    let render_window = MockWindowBackend {
        surface_state,
        steps: vec![ScriptStep::Redraw(Duration::from_millis(16))],
        recorded_config: Arc::new(Mutex::new(None)),
        saw_exit: Arc::new(Mutex::new(false)),
    };
    let obs_clone = Arc::clone(&obs);
    let render_err = chippus::run(
        App::with_roms(AppConfig::default(), Vec::new()),
        CompositeFrontend::new(render_window, default_window_config(), move |_s| {
            Ok::<MockRenderBackend, MockError>(MockRenderBackend {
                obs: Arc::clone(&obs_clone),
                scripted_outputs: Vec::new(),
                fail_on_frame: Some(0),
                frame_index: 0,
            })
        }),
    )
    .expect_err("render failure should propagate");
    assert!(matches!(render_err, CompositeError::Render(MockError("injected render failure"))));
    assert!(obs.lock().unwrap().dropped);
}

#[test]
fn composite_frontend_handles_surface_destroy_and_window_errors() {
    let surface_state = Arc::new(Mutex::new(SurfaceState {
        size: PhysicalSize {
            width: 320,
            height: 240,
        },
        scale_factor: 1.0,
        cursors: Vec::new(),
        redraws: 0,
    }));
    let obs = Arc::new(Mutex::new(RenderObservation {
        events: Vec::new(),
        resizes: Vec::new(),
        frames: Vec::new(),
        key_4_states: Vec::new(),
        dropped: false,
    }));
    let saw_exit = Arc::new(Mutex::new(false));
    let window = MockWindowBackend {
        surface_state,
        steps: vec![
            ScriptStep::Redraw(Duration::from_millis(16)),
            ScriptStep::DestroySurface,
            // Redraw after teardown must be a safe no-op.
            ScriptStep::Redraw(Duration::from_millis(16)),
        ],
        recorded_config: Arc::new(Mutex::new(None)),
        saw_exit: Arc::clone(&saw_exit),
    };
    let obs_clone = Arc::clone(&obs);
    chippus::run(
        App::with_roms(AppConfig::default(), Vec::new()),
        CompositeFrontend::new(window, default_window_config(), move |_s| {
            Ok::<MockRenderBackend, MockError>(MockRenderBackend {
                obs: Arc::clone(&obs_clone),
                scripted_outputs: Vec::new(),
                fail_on_frame: None,
                frame_index: 0,
            })
        }),
    )
    .expect("teardown followed by redraw should succeed");
    assert!(!*saw_exit.lock().unwrap());
    let obs = obs.lock().unwrap();
    assert!(obs.dropped);
    assert_eq!(obs.frames.len(), 1);

    struct FailingWindowBackend;
    impl WindowBackend for FailingWindowBackend {
        type Error = MockError;

        fn run(
            self,
            _config: WindowConfig,
            _handler: &mut dyn WindowEventHandler,
        ) -> Result<(), Self::Error> {
            Err(MockError("window boom"))
        }
    }

    let win_err = chippus::run(
        App::with_roms(AppConfig::default(), Vec::new()),
        CompositeFrontend::new(FailingWindowBackend, default_window_config(), |_s| {
            Err::<MockRenderBackend, MockError>(MockError("unused"))
        }),
    )
    .expect_err("window failure should propagate");
    assert!(matches!(win_err, CompositeError::Window(MockError("window boom"))));
}

#[test]
fn direct_frontend_runs_headless_without_window_or_renderer() {
    struct DirectHeadlessFrontend;

    impl Frontend for DirectHeadlessFrontend {
        type Error = MockError;

        fn run(self, mut app: App) -> Result<(), Self::Error> {
            app.load_rom_bytes("direct", PathBuf::from("direct.ch8"), &[0x70, 0x05, 0x12, 0x02])
                .map_err(|_| MockError("failed to load rom"))?;
            app.apply([AppCommand::Step]);
            assert_eq!(app.view().cpu.v[0], 5);
            assert_eq!(app.apply([AppCommand::Quit]), ControlFlow::Exit);
            Ok(())
        }
    }

    let app = App::with_roms(AppConfig::default(), Vec::new());
    chippus::run(app, DirectHeadlessFrontend).expect("direct frontend succeeds");
}
