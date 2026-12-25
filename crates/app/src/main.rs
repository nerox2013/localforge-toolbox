#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod cli;
mod notify;
mod theme;
mod ui;

use anyhow::Result;
use clap::Parser;
use localforge_core::{AppConfig, AppPaths, Database};

#[cfg(windows)]
fn attach_parent_console_if_cli() {
    use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console_if_cli() {}

fn main() -> Result<()> {
    let has_cli_args = std::env::args_os().len() > 1;
    if has_cli_args {
        attach_parent_console_if_cli();
        let parsed = cli::Cli::parse();
        if let Some(cmd) = parsed.command {
            let paths = AppPaths::detect()?;
            let cfg = AppConfig::load_or_default(&paths.config_path, paths.exports_dir.clone())?;
            let mut db = Database::open(&paths.db_path)?;
            return cli::execute_cli(cmd, &paths, &cfg, &mut db);
        }
    }

    let paths = AppPaths::detect()?;
    let cfg = AppConfig::load_or_default(&paths.config_path, paths.exports_dir.clone())?;
    let db = Database::open(&paths.db_path)?;

    let icon_rgba = include_bytes!("../../../assets/icon_64.rgba").to_vec();
    let app_icon = egui::IconData {
        rgba: icon_rgba,
        width: 64,
        height: 64,
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LocalForge Toolbox")
            .with_inner_size([1240.0, 800.0])
            .with_min_inner_size([920.0, 620.0])
            .with_icon(std::sync::Arc::new(app_icon)),
        ..Default::default()
    };

    eframe::run_native(
        "LocalForge Toolbox",
        native_options,
        Box::new(move |cc| {
            theme::apply_theme(&cc.egui_ctx, cfg.theme);
            Ok(Box::new(ui::LocalForgeApp::new(paths, cfg, db)))
        }),
    )
    .map_err(|e| anyhow::anyhow!("eframe GUI runtime error: {e}"))?;

    Ok(())
}
