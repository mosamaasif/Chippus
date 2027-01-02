use std::fmt;
use std::sync::Arc;

use raw_window_handle::{DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle};

use super::types::{CursorIcon, PhysicalSize};

/// A window surface capable of providing native handles and basic window operations
/// to a [`RenderBackend`](super::RenderBackend).
pub trait WindowSurface: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static {
    fn physical_size(&self) -> PhysicalSize;
    fn scale_factor(&self) -> f64;
    fn set_cursor(&self, cursor: CursorIcon);
    fn request_redraw(&self);
    fn pre_present_notify(&self) {}
}

/// Reference-counted, type-erased handle to a [`WindowSurface`].
#[derive(Clone)]
pub struct SurfaceHandle(Arc<dyn WindowSurface>);

impl fmt::Debug for SurfaceHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SurfaceHandle").finish_non_exhaustive()
    }
}

impl SurfaceHandle {
    pub fn new<S: WindowSurface>(surface: S) -> Self {
        Self(Arc::new(surface))
    }

    pub fn physical_size(&self) -> PhysicalSize {
        self.0.physical_size()
    }

    pub fn scale_factor(&self) -> f64 {
        self.0.scale_factor()
    }

    pub fn set_cursor(&self, cursor: CursorIcon) {
        self.0.set_cursor(cursor);
    }

    pub fn request_redraw(&self) {
        self.0.request_redraw();
    }

    pub fn pre_present_notify(&self) {
        self.0.pre_present_notify();
    }
}

impl HasWindowHandle for SurfaceHandle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        self.0.window_handle()
    }
}

impl HasDisplayHandle for SurfaceHandle {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.0.display_handle()
    }
}
