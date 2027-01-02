mod gpu;
mod input;
mod ui;

use std::fmt;

use chippus::app::AppView;
use chippus::emulator::Screen;
use chippus::platform::{
    FrameContext, PhysicalSize, PlatformEvent, RenderBackend, RenderBackendFactory, RenderOutput,
    SurfaceHandle,
};

use crate::gpu::GpuContext;
use crate::input::EguiInputState;
use crate::ui::UiState;

/// Configuration options for the `wgpu` + `egui` rendering backend.
#[derive(Debug, Clone)]
pub struct WgpuEguiConfig {
    /// Background clear color as normalized RGBA `[r, g, b, a]`.
    pub clear_color: [f64; 4],
    /// Initial tint color applied to active CHIP-8 pixels as linear RGB `[r, g, b]`.
    pub default_tint: [f32; 3],
}

impl Default for WgpuEguiConfig {
    fn default() -> Self {
        Self {
            clear_color: [0.04, 0.04, 0.05, 1.0],
            default_tint: [0.0, 0.85, 0.25],
        }
    }
}

/// Errors returned while initializing the `wgpu` + `egui` backend.
#[derive(Debug)]
pub enum WgpuEguiError {
    CreateSurface(wgpu::CreateSurfaceError),
    NoAdapter(wgpu::RequestAdapterError),
    RequestDevice(wgpu::RequestDeviceError),
}

impl fmt::Display for WgpuEguiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreateSurface(err) => write!(f, "failed to create wgpu surface: {err}"),
            Self::NoAdapter(err) => write!(f, "failed to find compatible wgpu adapter: {err}"),
            Self::RequestDevice(err) => write!(f, "failed to request wgpu device: {err}"),
        }
    }
}

impl std::error::Error for WgpuEguiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::CreateSurface(err) => Some(err),
            Self::NoAdapter(err) => Some(err),
            Self::RequestDevice(err) => Some(err),
        }
    }
}

/// Factory that creates a [`WgpuEguiBackend`] bound to a platform [`SurfaceHandle`].
#[derive(Debug, Clone, Default)]
pub struct WgpuEguiFactory {
    config: WgpuEguiConfig,
}

impl WgpuEguiFactory {
    pub fn new(config: WgpuEguiConfig) -> Self {
        Self { config }
    }
}

impl RenderBackendFactory for WgpuEguiFactory {
    type Backend = WgpuEguiBackend;
    type Error = WgpuEguiError;

    fn create(&mut self, surface: SurfaceHandle) -> Result<Self::Backend, Self::Error> {
        let gpu = GpuContext::new(surface)?;
        let egui_ctx = egui::Context::default();
        let egui_renderer = egui_wgpu::Renderer::new(
            gpu.device(),
            gpu.surface_format(),
            egui_wgpu::RendererOptions::default(),
        );
        let ui_state = UiState::new(self.config.default_tint);

        Ok(WgpuEguiBackend {
            gpu,
            egui_ctx,
            egui_renderer,
            input_state: EguiInputState::default(),
            screen_texture: None,
            rgba_scratch: Vec::with_capacity(Screen::LEN * 4),
            ui_state,
            clear_color: self.config.clear_color,
        })
    }
}

/// `wgpu 30` + `egui 0.38` implementation of [`RenderBackend`].
pub struct WgpuEguiBackend {
    gpu: GpuContext,
    egui_ctx: egui::Context,
    egui_renderer: egui_wgpu::Renderer,
    input_state: EguiInputState,
    screen_texture: Option<egui::TextureHandle>,
    rgba_scratch: Vec<u8>,
    ui_state: UiState,
    clear_color: [f64; 4],
}

impl WgpuEguiBackend {
    fn update_screen_texture(
        &mut self,
        framebuffer: &[u8; Screen::LEN],
        dirty: bool,
    ) -> egui::TextureId {
        if dirty || self.screen_texture.is_none() {
            expand_framebuffer_rgba(framebuffer, &mut self.rgba_scratch);
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [Screen::WIDTH, Screen::HEIGHT],
                &self.rgba_scratch,
            );
            match &mut self.screen_texture {
                Some(handle) => handle.set(image, egui::TextureOptions::NEAREST),
                None => {
                    let handle = self.egui_ctx.load_texture(
                        "chippus-screen",
                        image,
                        egui::TextureOptions::NEAREST,
                    );
                    self.screen_texture = Some(handle);
                }
            }
        }

        self.screen_texture
            .as_ref()
            .expect("screen texture initialized")
            .id()
    }
}

impl RenderBackend for WgpuEguiBackend {
    type Error = WgpuEguiError;

    fn handle_event(&mut self, event: &PlatformEvent) {
        self.input_state.push_event(event);
    }

    fn resize(&mut self, size: PhysicalSize, _scale_factor: f64) {
        self.gpu.resize(size);
    }

    fn render(
        &mut self,
        ctx: &FrameContext,
        view: &AppView<'_>,
    ) -> Result<RenderOutput, Self::Error> {
        if ctx.physical_size.width == 0 || ctx.physical_size.height == 0 {
            return Ok(RenderOutput::default());
        }

        let texture_id = self.update_screen_texture(view.framebuffer, view.framebuffer_dirty);
        let raw_input = self
            .input_state
            .take_raw_input(ctx, self.gpu.max_texture_dimension_2d() as usize);

        let mut commands = Vec::new();
        let full_output = self.egui_ctx.run_ui(raw_input, |ui| {
            ui::draw(ui, view, &mut self.ui_state, texture_id, &mut commands);
        });

        for (id, image_delta) in &full_output.textures_delta.set {
            self.egui_renderer
                .update_texture(self.gpu.device(), self.gpu.queue(), *id, image_delta);
        }

        let paint_jobs = self
            .egui_ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [ctx.physical_size.width, ctx.physical_size.height],
            pixels_per_point: full_output.pixels_per_point,
        };

        self.gpu.render_egui(
            &mut self.egui_renderer,
            &paint_jobs,
            &screen_descriptor,
            self.clear_color,
        )?;

        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        Ok(RenderOutput {
            commands,
            cursor: Some(input::map_cursor(full_output.platform_output.cursor_icon)),
            wants_keyboard: self.egui_ctx.egui_wants_keyboard_input(),
        })
    }
}

/// Expands CHIP-8 monochrome framebuffer bytes into opaque black/white RGBA pixels
/// so `egui::Image::tint` colors active pixels cleanly while off pixels stay black.
fn expand_framebuffer_rgba(framebuffer: &[u8; Screen::LEN], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(Screen::LEN * 4);
    for &pixel in framebuffer {
        let value = if pixel != 0 { 255u8 } else { 0u8 };
        out.extend_from_slice(&[value, value, value, 255u8]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_values() {
        let cfg = WgpuEguiConfig::default();
        assert_eq!(cfg.clear_color, [0.04, 0.04, 0.05, 1.0]);
        assert_eq!(cfg.default_tint, [0.0, 0.85, 0.25]);
    }

    #[test]
    fn expand_framebuffer_maps_off_to_black_and_on_to_white() {
        let mut fb = [0u8; Screen::LEN];
        fb[0] = 1;
        fb[5] = 42;
        fb[Screen::LEN - 1] = 1;

        let mut rgba = Vec::new();
        expand_framebuffer_rgba(&fb, &mut rgba);

        assert_eq!(rgba.len(), Screen::LEN * 4);
        assert_eq!(&rgba[0..4], &[255, 255, 255, 255]);
        assert_eq!(&rgba[4..8], &[0, 0, 0, 255]);
        assert_eq!(&rgba[20..24], &[255, 255, 255, 255]);
        assert_eq!(&rgba[(Screen::LEN - 1) * 4..], &[255, 255, 255, 255]);
    }
}
