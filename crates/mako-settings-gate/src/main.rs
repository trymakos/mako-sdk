#![forbid(unsafe_code)]
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! Runnable Settings validator slice (`mako-settings-validator`).

use mako_platform::{RunConfig, run_app};
use mako_settings_gate::app::SettingsGateApp;

fn main() {
    if let Err(err) = run_app(SettingsGateApp::default(), RunConfig::for_system()) {
        eprintln!("mako-settings-validator error: {err}");
        std::process::exit(1);
    }
}
