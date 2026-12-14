#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hook;
mod keyboard_canvas;
mod languages;
mod layout;
mod models;
mod tray;
mod ui;

use crate::hook::{start_hook_engine, HookRuntimeState};
use crate::models::BindrConfig;
use crate::ui::BindrApp;
use std::sync::Arc;

fn main() -> iced::Result {
    let config = BindrConfig::load_or_default();
    let runtime = HookRuntimeState::new(config.clone());
    start_hook_engine(Arc::clone(&runtime));
    tray::start_system_tray(Arc::clone(&runtime));

    let icon = iced::window::icon::from_file_data(
        include_bytes!("../assets/app_icon/bindr_icon_64x64.png"),
        None,
    )
    .ok();

    let app_runtime = Arc::clone(&runtime);
    let result = iced::application(
        "Bindr — Rust Keyboard Remapper & Language Swap",
        BindrApp::update,
        BindrApp::view,
    )
    .subscription(BindrApp::subscription)
    .theme(BindrApp::theme)
    .window(iced::window::Settings {
        size: iced::Size::new(1240.0, 800.0),
        min_size: Some(iced::Size::new(960.0, 660.0)),
        icon,
        ..Default::default()
    })
    .run_with(move || (BindrApp::new(config, app_runtime), iced::Task::none()));

    // The window is gone: release anything the hook still holds down and clear the tray icon.
    runtime.release_active_remaps();
    tray::remove_system_tray_icon();
    result
}
