use std::error::Error;

use chippus::app::{App, AppConfig};
use chippus::platform::{CompositeFrontend, LogicalSize, WindowConfig};
use chippus_wgpu_egui::{WgpuEguiConfig, WgpuEguiFactory};
use chippus_winit::WinitWindowBackend;

fn main() -> Result<(), Box<dyn Error>> {
    let app = App::new(AppConfig::default());
    let window_config = WindowConfig {
        title: "Chippus".to_string(),
        size: LogicalSize {
            width: 1360.0,
            height: 760.0,
        },
        min_size: Some(LogicalSize {
            width: 900.0,
            height: 520.0,
        }),
        resizable: true,
    };

    let frontend = CompositeFrontend::new(
        WinitWindowBackend::new(),
        window_config,
        WgpuEguiFactory::new(WgpuEguiConfig::default()),
    );

    chippus::run(app, frontend)?;
    Ok(())
}
