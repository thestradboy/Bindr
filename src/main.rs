#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod hook;
mod languages;
mod layout;
mod models;
mod ui;

use crate::hook::{start_hook_engine, HookRuntimeState};
use crate::models::BindrConfig;
use crate::ui::BindrApp;
use eframe::egui;
use std::fs;
use std::sync::Arc;

fn load_system_script_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    let font_candidates = [
        ("win_segoe", r"C:\Windows\Fonts\segoeui.ttf"),
        ("win_vrinda", r"C:\Windows\Fonts\vrinda.ttf"),
        ("win_nirmala", r"C:\Windows\Fonts\Nirmala.ttc"),
        ("win_tahoma", r"C:\Windows\Fonts\tahoma.ttf"),
        ("win_symbol", r"C:\Windows\Fonts\seguisym.ttf"),
        ("win_malgun", r"C:\Windows\Fonts\malgun.ttf"),
    ];

    for (name, path) in font_candidates {
        if let Ok(bytes) = fs::read(path) {
            fonts
                .font_data
                .insert(name.to_string(), egui::FontData::from_owned(bytes));
            if let Some(prop) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                prop.push(name.to_string());
            }
            if let Some(mono) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                mono.push(name.to_string());
            }
        }
    }

    ctx.set_fonts(fonts);
}

fn main() -> eframe::Result<()> {
    let config = BindrConfig::load_or_default();
    let runtime = HookRuntimeState::new(config.clone());
    start_hook_engine(Arc::clone(&runtime));

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Bindr — Rust Keyboard Remapper & Language Swap")
        .with_inner_size([1120.0, 740.0])
        .with_min_inner_size([860.0, 620.0]);

    if let Ok(icon) =
        eframe::icon_data::from_png_bytes(include_bytes!("../assets/app_icon/bindr_icon_64x64.png"))
    {
        viewport = viewport.with_icon(Arc::new(icon));
    }

    let native_options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Bindr",
        native_options,
        Box::new(move |cc| {
            load_system_script_fonts(&cc.egui_ctx);
            Ok(Box::new(BindrApp::new(cc, config, runtime)))
        }),
    )
}
