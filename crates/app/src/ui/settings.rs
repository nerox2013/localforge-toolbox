use crate::theme::{self, ToastKind};
use crate::ui::LocalForgeApp;
use egui::{Context, RichText, Ui};
use localforge_core::ThemeMode;
use localforge_tools::backup;

pub fn show(app: &mut LocalForgeApp, ui: &mut Ui, ctx: &Context) {
    ui.heading("⚙ Paramètres, Sauvegarde & Restauration");
    ui.add_space(8.0);

    // 1. Environnement & Mode actif
    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Mode de fonctionnement & Stockage").strong().size(15.0));
        ui.add_space(4.0);
        ui.label(format!("Mode actif : {}", app.paths.mode.label_fr()));
        ui.label(format!("Dossier de données : {}", app.paths.data_dir.display()));
        ui.label(format!("Base SQLite : {}", app.paths.db_path.display()));
        ui.add_space(6.0);
        if ui.button("📂 Ouvrir le dossier de données").clicked() {
            if let Err(e) = open::that(&app.paths.data_dir) {
                app.toast(ToastKind::Error, format!("Ouverture impossible: {e}"));
            }
        }
    });

    ui.add_space(10.0);

    // 2. Préférences UI & Notifications
    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Préférences").strong().size(15.0));
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label("Thème :");
            if ui
                .selectable_label(app.cfg.theme == ThemeMode::Dark, "🌙 Sombre")
                .clicked()
            {
                app.cfg.theme = ThemeMode::Dark;
                theme::apply_theme(ctx, ThemeMode::Dark);
                app.save_config();
            }
            if ui
                .selectable_label(app.cfg.theme == ThemeMode::Light, "☀ Clair")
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
                "Activer les notifications système (essais J-7, minuteur Focus, baisse de prix)",
            )
            .changed()
        {
            app.save_config();
        }

        ui.horizontal(|ui| {
            ui.label("Marge tampon par défaut du Planificateur (%) :");
            if ui
                .add(egui::Slider::new(&mut app.cfg.planner_buffer_percent, 5..=50))
                .changed()
            {
                app.save_config();
            }
        });
    });

    ui.add_space(10.0);

    // 3. Sauvegarde & Restauration
    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Sauvegarde & Restauration").strong().size(15.0));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("💾 Exporter sauvegarde SQLite (.db)").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("localforge_backup.db")
                    .add_filter("SQLite DB", &["db"])
                    .save_file()
                {
                    match app.db.backup_to(&path) {
                        Ok(_) => app.toast(
                            ToastKind::Success,
                            format!("Sauvegarde SQLite créée : {}", path.display()),
                        ),
                        Err(e) => app.toast(ToastKind::Error, format!("Erreur sauvegarde: {e}")),
                    }
                }
            }

            if ui.button("📦 Exporter sauvegarde JSON (.json)").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("localforge_backup.json")
                    .add_filter("JSON", &["json"])
                    .save_file()
                {
                    match backup::export_json_backup(&app.db, &path) {
                        Ok(_) => app.toast(
                            ToastKind::Success,
                            format!("Export JSON créé : {}", path.display()),
                        ),
                        Err(e) => app.toast(ToastKind::Error, format!("Erreur export JSON: {e}")),
                    }
                }
            }

            if ui.button("♻ Restaurer depuis JSON (.json)").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                {
                    match backup::import_json_backup(&mut app.db, &path) {
                        Ok(_) => app.toast(ToastKind::Success, "Données restaurées depuis le JSON !"),
                        Err(e) => app.toast(ToastKind::Error, format!("Erreur restauration: {e}")),
                    }
                }
            }
        });
    });

    ui.add_space(10.0);

    // 4. Données de démo & Réinitialisation
    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Données de démonstration & Réinitialisation").strong().size(15.0));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button("✨ Générer des données de démo").clicked() {
                match backup::seed_demo_data(&mut app.db) {
                    Ok(_) => app.toast(ToastKind::Success, "Données de démo ajoutées pour les 10 outils."),
                    Err(e) => app.toast(ToastKind::Error, format!("Erreur démo: {e}")),
                }
            }
            if ui
                .button(RichText::new("🗑 Vider toute la base de données").color(theme::DANGER))
                .clicked()
            {
                match app.db.clear_all_data() {
                    Ok(_) => app.toast(ToastKind::Info, "Toutes les données locales ont été effacées."),
                    Err(e) => app.toast(ToastKind::Error, format!("Erreur réinitialisation: {e}")),
                }
            }
        });
    });
}
