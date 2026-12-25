use crate::theme::{self, ToastKind};
use crate::ui::LocalForgeApp;
use egui::{Context, RichText, Ui};
use localforge_core::ThemeMode;
use localforge_tools::backup;

pub fn show(app: &mut LocalForgeApp, ui: &mut Ui, ctx: &Context) {
    ui.heading("⚙ Settings, Backup & Restore");
    ui.add_space(8.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Runtime Mode & Storage").strong().size(15.0));
        ui.add_space(4.0);
        ui.label(format!("Active mode: {}", app.paths.mode.label()));
        ui.label(format!("Data folder: {}", app.paths.data_dir.display()));
        ui.label(format!("SQLite database: {}", app.paths.db_path.display()));
        ui.add_space(6.0);
        if ui.button("📂 Open data folder").clicked() {
            if let Err(e) = open::that(&app.paths.data_dir) {
                app.toast(ToastKind::Error, format!("Failed to open folder: {e}"));
            }
        }
    });

    ui.add_space(10.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Preferences").strong().size(15.0));
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label("Theme:");
            if ui
                .selectable_label(app.cfg.theme == ThemeMode::Dark, "🌙 Dark")
                .clicked()
            {
                app.cfg.theme = ThemeMode::Dark;
                theme::apply_theme(ctx, ThemeMode::Dark);
                app.save_config();
            }
            if ui
                .selectable_label(app.cfg.theme == ThemeMode::Light, "☀ Light")
                .clicked()
            {
                app.cfg.theme = ThemeMode::Light;
                theme::apply_theme(ctx, ThemeMode::Light);
                app.save_config();
            }
        });

        if ui
            .checkbox(
                &mut app.cfg.notifications_enabled,
                "Enable system notifications (7-day trials, Focus timer, price drops)",
            )
            .changed()
        {
            app.save_config();
        }

        ui.horizontal(|ui| {
            ui.label("Default Planner buffer margin (%):");
            if ui
                .add(egui::Slider::new(&mut app.cfg.planner_buffer_percent, 5..=50))
                .changed()
            {
                app.save_config();
            }
        });
    });

    ui.add_space(10.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Backup & Restore").strong().size(15.0));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("💾 Export SQLite backup (.db)").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("localforge_backup.db")
                    .add_filter("SQLite DB", &["db"])
                    .save_file()
                {
                    match app.db.backup_to(&path) {
                        Ok(_) => app.toast(
                            ToastKind::Success,
                            format!("SQLite backup saved: {}", path.display()),
                        ),
                        Err(e) => app.toast(ToastKind::Error, format!("Backup error: {e}")),
                    }
                }
            }

            if ui.button("📦 Export JSON backup (.json)").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("localforge_backup.json")
                    .add_filter("JSON", &["json"])
                    .save_file()
                {
                    match backup::export_json_backup(&app.db, &path) {
                        Ok(_) => app.toast(
                            ToastKind::Success,
                            format!("JSON export saved: {}", path.display()),
                        ),
                        Err(e) => app.toast(ToastKind::Error, format!("JSON export error: {e}")),
                    }
                }
            }

            if ui.button("♻ Restore from JSON (.json)").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                {
                    match backup::import_json_backup(&mut app.db, &path) {
                        Ok(_) => app.toast(ToastKind::Success, "Data restored from JSON backup!"),
                        Err(e) => app.toast(ToastKind::Error, format!("Restore error: {e}")),
                    }
                }
            }
        });
    });

    ui.add_space(10.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Demo Data & Reset").strong().size(15.0));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("✨ Generate demo data").clicked() {
                match backup::seed_demo_data(&mut app.db) {
                    Ok(_) => app.toast(ToastKind::Success, "Demo data seeded for all 10 tools."),
                    Err(e) => app.toast(ToastKind::Error, format!("Demo error: {e}")),
                }
            }
            if ui
                .button(RichText::new("🗑 Clear entire database").color(theme::DANGER))
                .clicked()
            {
                match app.db.clear_all_data() {
                    Ok(_) => app.toast(ToastKind::Info, "All local data has been cleared."),
                    Err(e) => app.toast(ToastKind::Error, format!("Reset error: {e}")),
                }
            }
        });
    });
}
