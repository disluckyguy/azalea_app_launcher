use std::sync::OnceLock;

use iced_layershell::settings::{LayerShellSettings, StartMode};
use libazalea::reexports::iced_layershell::settings::Settings;
use libazalea::reexports::iced_layershell::{self, MultiApplication};
use tokio::runtime::Runtime;

use crate::application::AppLauncher;

mod app_data;
mod application;
mod config;
mod error;
mod utils;
mod window;

pub fn main() -> Result<(), iced_layershell::Error> {
    AppLauncher::run(Settings {
        id: Some("azalea_app_launcher".into()),
        layer_settings: LayerShellSettings {
            start_mode: StartMode::Background,
            ..Default::default()
        },
        ..Default::default()
    })
}

fn runtime() -> &'static Runtime {
    static RUNTIME: OnceLock<Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| Runtime::new().expect("Setting up tokio runtime needs to succeed."))
}
