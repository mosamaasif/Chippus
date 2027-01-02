use std::error::Error;
use std::time::Duration;

use crate::app::{AppCommand, AppView};

use super::surface::SurfaceHandle;
use super::types::{CursorIcon, PhysicalSize, PlatformEvent};

#[derive(Debug, Clone, Copy)]
pub struct FrameContext {
    pub dt: Duration,
    pub elapsed: Duration,
    pub physical_size: PhysicalSize,
    pub scale_factor: f64,
}

#[derive(Debug, Default)]
pub struct RenderOutput {
    pub commands: Vec<AppCommand>,
    pub cursor: Option<CursorIcon>,
    pub wants_keyboard: bool,
}

/// Pluggable rendering and UI backend.
pub trait RenderBackend {
    type Error: Error + Send + Sync + 'static;

    fn handle_event(&mut self, event: &PlatformEvent);
    fn resize(&mut self, size: PhysicalSize, scale_factor: f64);
    fn render(
        &mut self,
        ctx: &FrameContext,
        view: &AppView<'_>,
    ) -> Result<RenderOutput, Self::Error>;
}

/// Creates a [`RenderBackend`] once a window surface becomes available.
pub trait RenderBackendFactory {
    type Backend: RenderBackend;
    type Error: Error + Send + Sync + 'static;

    fn create(&mut self, surface: SurfaceHandle) -> Result<Self::Backend, Self::Error>;
}

impl<F, R, E> RenderBackendFactory for F
where
    F: FnMut(SurfaceHandle) -> Result<R, E>,
    R: RenderBackend,
    E: Error + Send + Sync + 'static,
{
    type Backend = R;
    type Error = E;

    fn create(&mut self, surface: SurfaceHandle) -> Result<Self::Backend, Self::Error> {
        self(surface)
    }
}
