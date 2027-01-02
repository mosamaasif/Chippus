use std::error::Error;
use std::time::Duration;

use super::surface::SurfaceHandle;
use super::types::{ControlFlow, PlatformEvent, WindowConfig};

/// Receives lifecycle, input, and redraw callbacks from a [`WindowBackend`].
pub trait WindowEventHandler {
    fn on_surface_created(&mut self, surface: SurfaceHandle) -> ControlFlow;
    fn on_surface_destroyed(&mut self);
    fn on_event(&mut self, event: PlatformEvent) -> ControlFlow;
    fn on_redraw(&mut self, dt: Duration) -> ControlFlow;
}

/// Pluggable windowing and event-loop backend.
pub trait WindowBackend {
    type Error: Error + Send + Sync + 'static;

    fn run(
        self,
        config: WindowConfig,
        handler: &mut dyn WindowEventHandler,
    ) -> Result<(), Self::Error>;
}
