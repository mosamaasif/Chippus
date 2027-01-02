//! `winit 0.30` windowing backend for `chippus`.

mod convert;

use std::fmt;
use std::sync::Arc;
use std::time::Instant;

use chippus::platform::{
    ControlFlow, CursorIcon, PhysicalSize, PlatformEvent, SurfaceHandle, WindowBackend,
    WindowConfig, WindowEventHandler, WindowSurface,
};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize as WinitLogicalSize;
use winit::error::{EventLoopError, OsError};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow as WinitControlFlow, EventLoop};
use winit::raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle,
};
use winit::window::{Window, WindowId};

/// Errors produced by the `winit` windowing backend.
#[derive(Debug)]
pub enum WinitError {
    /// Failed to create or run the event loop.
    EventLoop(EventLoopError),
    /// Failed to create the OS window.
    Window(OsError),
}

impl fmt::Display for WinitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EventLoop(err) => write!(f, "winit event loop error: {err}"),
            Self::Window(err) => write!(f, "winit window error: {err}"),
        }
    }
}

impl std::error::Error for WinitError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::EventLoop(err) => Some(err),
            Self::Window(err) => Some(err),
        }
    }
}

impl From<EventLoopError> for WinitError {
    fn from(err: EventLoopError) -> Self {
        Self::EventLoop(err)
    }
}

impl From<OsError> for WinitError {
    fn from(err: OsError) -> Self {
        Self::Window(err)
    }
}

/// [`WindowBackend`] implementation backed by `winit 0.30`.
#[derive(Debug, Default)]
pub struct WinitWindowBackend;

impl WinitWindowBackend {
    /// Creates a new `winit` windowing backend.
    pub fn new() -> Self {
        Self
    }
}

struct WinitSurface(Arc<Window>);

impl HasWindowHandle for WinitSurface {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for WinitSurface {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}

impl WindowSurface for WinitSurface {
    fn physical_size(&self) -> PhysicalSize {
        let size = self.0.inner_size();
        PhysicalSize {
            width: size.width,
            height: size.height,
        }
    }

    fn scale_factor(&self) -> f64 {
        self.0.scale_factor()
    }

    fn set_cursor(&self, cursor: CursorIcon) {
        match convert::cursor_icon(cursor) {
            Some(icon) => {
                self.0.set_cursor_visible(true);
                self.0.set_cursor(icon);
            }
            None => {
                self.0.set_cursor_visible(false);
            }
        }
    }

    fn request_redraw(&self) {
        self.0.request_redraw();
    }

    fn pre_present_notify(&self) {
        self.0.pre_present_notify();
    }
}

impl WindowBackend for WinitWindowBackend {
    type Error = WinitError;

    fn run(
        self,
        config: WindowConfig,
        handler: &mut dyn WindowEventHandler,
    ) -> Result<(), Self::Error> {
        let event_loop = EventLoop::new()?;
        event_loop.set_control_flow(WinitControlFlow::Poll);

        let mut runner = WinitRunner {
            config,
            handler,
            window: None,
            last_frame: Instant::now(),
            window_error: None,
        };

        event_loop.run_app(&mut runner)?;

        if let Some(err) = runner.window_error {
            return Err(WinitError::Window(err));
        }

        Ok(())
    }
}

struct WinitRunner<'a> {
    config: WindowConfig,
    handler: &'a mut dyn WindowEventHandler,
    window: Option<Arc<Window>>,
    last_frame: Instant,
    window_error: Option<OsError>,
}

impl WinitRunner<'_> {
    fn translate_event(&self, event: WindowEvent) -> Option<PlatformEvent> {
        Some(match event {
            WindowEvent::Resized(size) => PlatformEvent::Resized(PhysicalSize {
                width: size.width,
                height: size.height,
            }),
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let size = self.window.as_ref()?.inner_size();
                PlatformEvent::ScaleFactorChanged {
                    scale_factor,
                    new_inner_size: PhysicalSize {
                        width: size.width,
                        height: size.height,
                    },
                }
            }
            WindowEvent::CloseRequested => PlatformEvent::CloseRequested,
            WindowEvent::Focused(focused) => PlatformEvent::Focused(focused),
            WindowEvent::KeyboardInput { event, .. } => PlatformEvent::Key {
                physical: convert::physical_key(event.physical_key),
                logical: convert::logical_key(&event.logical_key),
                state: convert::element_state(event.state),
                repeat: event.repeat,
                text: event.text.map(|s| s.to_string()),
            },
            WindowEvent::ModifiersChanged(modifiers) => {
                PlatformEvent::ModifiersChanged(convert::modifiers(modifiers.state()))
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = convert::safe_scale_factor(self.window.as_ref()?.scale_factor());
                PlatformEvent::PointerMoved {
                    x: (position.x / scale) as f32,
                    y: (position.y / scale) as f32,
                }
            }
            WindowEvent::MouseInput { button, state, .. } => PlatformEvent::PointerButton {
                button: convert::mouse_button(button)?,
                state: convert::element_state(state),
            },
            WindowEvent::CursorLeft { .. } => PlatformEvent::PointerLeft,
            WindowEvent::MouseWheel { delta, .. } => {
                let scale = self.window.as_ref()?.scale_factor();
                PlatformEvent::MouseWheel(convert::scroll_delta(delta, scale))
            }
            _ => return None,
        })
    }
}

impl ApplicationHandler for WinitRunner<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let cfg = &self.config;
        let mut attrs = Window::default_attributes()
            .with_title(cfg.title.clone())
            .with_inner_size(WinitLogicalSize::new(cfg.size.width, cfg.size.height))
            .with_resizable(cfg.resizable);

        if let Some(min_size) = cfg.min_size {
            attrs = attrs.with_min_inner_size(WinitLogicalSize::new(
                min_size.width,
                min_size.height,
            ));
        }

        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(err) => {
                self.window_error = Some(err);
                event_loop.exit();
                return;
            }
        };

        self.window = Some(Arc::clone(&window));
        self.last_frame = Instant::now();

        if self
            .handler
            .on_surface_created(SurfaceHandle::new(WinitSurface(window)))
            == ControlFlow::Exit
        {
            event_loop.exit();
        }
    }

    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.window = None;
        self.handler.on_surface_destroyed();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.window.as_ref().is_some_and(|w| w.id() != window_id) {
            return;
        }

        let flow = match event {
            WindowEvent::RedrawRequested => {
                let now = Instant::now();
                let dt = now.saturating_duration_since(self.last_frame);
                self.last_frame = now;
                self.handler.on_redraw(dt)
            }
            other => {
                let Some(platform_event) = self.translate_event(other) else {
                    return;
                };
                self.handler.on_event(platform_event)
            }
        };

        if flow == ControlFlow::Exit {
            event_loop.exit();
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}
