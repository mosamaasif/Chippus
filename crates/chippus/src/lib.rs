pub mod app;
pub mod emulator;
pub mod platform;

pub fn run<F: platform::Frontend>(app: app::App, frontend: F) -> Result<(), F::Error> {
    frontend.run(app)
}
