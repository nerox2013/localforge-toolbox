use crate::theme;
use crate::ui::{LocalForgeApp, NavTab};
use egui::{RichText, Ui};
use localforge_tools::{maintenance, planner, prices, trials};

pub fn show(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("🏠 Tableau de bord");
    ui.label(
        RichText::new("Vue synthétique temps réel de vos alertes locales (cliquez sur une carte pour ouvrir l'outil).")
            .color(theme::muted_color(app.cfg.theme)),
    );
    ui.add_space(12.0);

    let expiring = trials::expiring_within_days(&app.db, 7).unwrap_or_default();
    let upcoming_maint = maintenance::upcoming_maintenances(&app.db, 30).unwrap_or_default();
    let tasks = planner::list_tasks(&app.db).unwrap_or_default();
    let active_tasks: Vec<_> = tasks.into_iter().filter(|t| t.status != "done").collect();
    let drops = prices::recent_price_drops(&app.db).unwrap_or_default();

    ui.columns(2, |cols| {
        // Carte 1 : Essais gratuits / abonnements ≤ 7j
        theme::card_frame(app.cfg.theme).show(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("🛡 Essais & Abonnements (≤ 7 jours)").strong().size(15.0));
                if ui.small_button("Ouvrir →").clicked() {
                    app.active_tab = NavTab::Trials;
                }
            });
            ui.add_space(6.0);
            if expiring.is_empty() {
                ui.label(RichText::new("Aucune échéance critique dans les 7 prochains jours.").color(theme::SUCCESS));
            } else {
                for (t, days) in expiring.iter().take(5) {
                    let col = if *days <= 2 { theme::DANGER } else { theme::WARNING };
                    ui.label(
                        RichText::new(format!(
                            "• {} — {:.2} {} (J{:+} • {})",
                            t.name, t.price, t.currency, days, t.renewal_date
                        ))
                        .color(col),
                    );
                }
            }
        });

        cols[0].add_space(10.0);

        // Carte 3 : Tâches prioritaires du jour
        theme::card_frame(app.cfg.theme).show(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("⏱ Tâches prioritaires à faire").strong().size(15.0));
                if ui.small_button("Ouvrir →").clicked() {
                    app.active_tab = NavTab::Planner;
                }
            });
            ui.add_space(6.0);
            if active_tasks.is_empty() {
                ui.label(RichText::new("Toutes vos tâches sont terminées !").color(theme::SUCCESS));
            } else {
                for t in active_tasks.iter().take(5) {
                    ui.label(format!("• [P{}] {} ({} min)", t.priority, t.title, t.estimated_minutes));
                }
            }
        });

        // Carte 2 : Entretiens à venir
        theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("🔧 Entretiens à venir (≤ 30 jours)").strong().size(15.0));
                if ui.small_button("Ouvrir →").clicked() {
                    app.active_tab = NavTab::Maintenance;
                }
            });
            ui.add_space(6.0);
            if upcoming_maint.is_empty() {
                ui.label(RichText::new("Aucun entretien urgent prévu.").color(theme::SUCCESS));
            } else {
                for m in upcoming_maint.iter().take(5) {
                    let col = if m.days_remaining <= 7 { theme::DANGER } else { theme::WARNING };
                    ui.label(
                        RichText::new(format!(
                            "• {} : {} ({} • J{:+})",
                            m.asset_name, m.description, m.next_due_date, m.days_remaining
                        ))
                        .color(col),
                    );
                }
            }
        });

        cols[1].add_space(10.0);

        // Carte 4 : Dernières baisses de prix
        theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("📉 Baisses de prix détectées").strong().size(15.0));
                if ui.small_button("Ouvrir →").clicked() {
                    app.active_tab = NavTab::Prices;
                }
            });
            ui.add_space(6.0);
            if drops.is_empty() {
                ui.label(
                    RichText::new("Aucune baisse de prix récente.")
                        .color(theme::muted_color(app.cfg.theme)),
                );
            } else {
                for p in drops.iter().take(5) {
                    let cur = p.last_price.unwrap_or(0.0);
                    ui.label(
                        RichText::new(format!(
                            "• {} : {:.2} {} (cible {:.2} {})",
                            p.name, cur, p.currency, p.target_price, p.currency
                        ))
                        .color(theme::SUCCESS),
                    );
                }
            }
        });
    });

    ui.add_space(14.0);
    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new("Astuce démarrage rapide :").strong());
            ui.label("Testez instantanément les 10 outils avec des exemples réalistes en français.");
            if ui.button("✨ Générer des données de démo").clicked() {
                match localforge_tools::backup::seed_demo_data(&mut app.db) {
                    Ok(_) => app.toast(theme::ToastKind::Success, "Données de démonstration générées !"),
                    Err(e) => app.toast(theme::ToastKind::Error, format!("Erreur démo: {e}")),
                }
            }
        });
    });
}
