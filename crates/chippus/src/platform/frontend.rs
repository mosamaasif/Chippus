use std::error::Error;
use std::fmt;
use std::time::Duration;

use crate::app::App;

use super::render::{FrameContext, RenderBackend, RenderBackendFactory};
use super::surface::SurfaceHandle;
use super::types::{ControlFlow, CursorIcon, ElementState, KeyCode, PlatformEvent, WindowConfig};
use super::window::{WindowBackend, WindowEventHandler};

/// Complete host frontend capable of driving an [`App`].
pub trait Frontend {
    type Error: Error + Send + Sync + 'static;

    fn run(self, app: App) -> Result<(), Self::Error>;
}

#[derive(Debug)]
pub enum CompositeError<WE, FE, RE> {
    Window(WE),
    RendererInit(FE),
    Render(RE),
}

impl<WE, FE, RE> fmt::Display for CompositeError<WE, FE, RE>
where
    WE: fmt::Display,
    FE: fmt::Display,
    RE: fmt::Display,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Window(err) => write!(f, "window backend error: {err}"),
            Self::RendererInit(err) => write!(f, "renderer initialization error: {err}"),
            Self::Render(err) => write!(f, "render error: {err}"),
        }
    }
}

impl<WE, FE, RE> Error for CompositeError<WE, FE, RE>
where
    WE: Error + 'static,
    FE: Error + 'static,
    RE: Error + 'static,
{
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Window(err) => Some(err),
            Self::RendererInit(err) => Some(err),
            Self::Render(err) => Some(err),
        }
    }
}

/// Composes any [`WindowBackend`] with any [`RenderBackendFactory`] into a [`Frontend`].
pub struct CompositeFrontend<W, F> {
    window: W,
    window_config: WindowConfig,
    renderer_factory: F,
}

impl<W, F> CompositeFrontend<W, F> {
    pub fn new(window: W, window_config: WindowConfig, renderer_factory: F) -> Self {
        Self {
            window,
            window_config,
            renderer_factory,
        }
    }
}

impl<W, F> Frontend for CompositeFrontend<W, F>
where
    W: WindowBackend,
    F: RenderBackendFactory,
{
    type Error = CompositeError<W::Error, F::Error, <F::Backend as RenderBackend>::Error>;

    fn run(self, app: App) -> Result<(), Self::Error> {
        let mut handler = CompositeHandler {
            renderer_factory: self.renderer_factory,
            surface: None,
            renderer: None,
            app,
            wants_keyboard: false,
            last_cursor: None,
            elapsed: Duration::ZERO,
            last_error: None,
        };

        let window_result = self.window.run(self.window_config, &mut handler);
        if let Err(err) = window_result {
            return Err(CompositeError::Window(err));
        }
        if let Some(err) = handler.last_error {
            return Err(err);
        }
        Ok(())
    }
}

struct CompositeHandler<F, WE>
where
    F: RenderBackendFactory,
{
    renderer_factory: F,
    surface: Option<SurfaceHandle>,
    renderer: Option<F::Backend>,
    app: App,
    wants_keyboard: bool,
    last_cursor: Option<CursorIcon>,
    elapsed: Duration,
    last_error: Option<CompositeError<WE, F::Error, <F::Backend as RenderBackend>::Error>>,
}

impl<F, WE> WindowEventHandler for CompositeHandler<F, WE>
where
    F: RenderBackendFactory,
{
    fn on_surface_created(&mut self, surface: SurfaceHandle) -> ControlFlow {
        match self.renderer_factory.create(surface.clone()) {
            Ok(renderer) => {
                self.surface = Some(surface);
                self.renderer = Some(renderer);
                self.last_cursor = None;
                ControlFlow::Continue
            }
            Err(err) => {
                self.last_error = Some(CompositeError::RendererInit(err));
                ControlFlow::Exit
            }
        }
    }

    fn on_surface_destroyed(&mut self) {
        self.renderer = None;
        self.surface = None;
        self.last_cursor = None;
    }

    fn on_event(&mut self, event: PlatformEvent) -> ControlFlow {
        match &event {
            PlatformEvent::Resized(size) => {
                if let (Some(surface), Some(renderer)) = (&self.surface, &mut self.renderer) {
                    renderer.resize(*size, surface.scale_factor());
                }
            }
            PlatformEvent::ScaleFactorChanged {
                scale_factor,
                new_inner_size,
            } => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(*new_inner_size, *scale_factor);
                }
            }
            PlatformEvent::Focused(false) => {
                self.app.release_all_keys();
            }
            _ => {}
        }

        if let Some(renderer) = &mut self.renderer {
            renderer.handle_event(&event);
        }

        match event {
            PlatformEvent::CloseRequested => ControlFlow::Exit,
            PlatformEvent::Key {
                physical,
                logical,
                state,
                ..
            } if !self.wants_keyboard => {
                if state == ElementState::Pressed
                    && (physical == Some(KeyCode::Escape) || logical == Some(KeyCode::Escape))
                {
                    return ControlFlow::Exit;
                }
                if let Some(code) = physical.or(logical) {
                    self.app.handle_key(code, state);
                }
                ControlFlow::Continue
            }
            _ => ControlFlow::Continue,
        }
    }

    fn on_redraw(&mut self, dt: Duration) -> ControlFlow {
        self.elapsed = self.elapsed.saturating_add(dt);
        self.app.tick(dt);

        let (Some(surface), Some(renderer)) = (&self.surface, &mut self.renderer) else {
            return ControlFlow::Continue;
        };

        let frame_ctx = FrameContext {
            dt,
            elapsed: self.elapsed,
            physical_size: surface.physical_size(),
            scale_factor: surface.scale_factor(),
        };

        let output = match renderer.render(&frame_ctx, &self.app.view()) {
            Ok(output) => output,
            Err(err) => {
                self.last_error = Some(CompositeError::Render(err));
                return ControlFlow::Exit;
            }
        };

        // Only acknowledge presentation for non-zero frames so minimized windows
        // do not drop a pending framebuffer upload before restoration.
        if frame_ctx.physical_size.width > 0 && frame_ctx.physical_size.height > 0 {
            self.app.frame_presented();
        }
        self.wants_keyboard = output.wants_keyboard;

        if let Some(cursor) = output.cursor
            && self.last_cursor != Some(cursor)
        {
            surface.set_cursor(cursor);
            self.last_cursor = Some(cursor);
        }

        self.app.apply(output.commands)
    }
}
