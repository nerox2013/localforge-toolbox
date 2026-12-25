use crate::theme;
use crate::ui::{LocalForgeApp, NavTab};
use egui::{RichText, Ui};
use localforge_tools::{maintenance, planner, prices, trials};

pub fn show(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("🏠 Dashboard");
    ui.label(
        RichText::new("Real-time summary of your local alerts (click any card to jump directly into the tool).")
            .color(theme::muted_color(app.cfg.theme)),
    );
    ui.add_space(12.0);

    let expiring = trials::expiring_within_days(&app.db, 7).unwrap_or_default();
    let upcoming_maint = maintenance::upcoming_maintenances(&app.db, 30).unwrap_or_default();
    let tasks = planner::list_tasks(&app.db).unwrap_or_default();
    let active_tasks: Vec<_> = tasks.into_iter().filter(|t| t.status != "done").collect();
    let drops = prices::recent_price_drops(&app.db).unwrap_or_default();

    ui.columns(2, |cols| {
        theme::card_frame(app.cfg.theme).show(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("🛡 Trials & Subscriptions (≤ 7 days)").strong().size(15.0));
                if ui.small_button("Open →").clicked() {
                    app.active_tab = NavTab::Trials;
                }
            });
            ui.add_space(6.0);
            if expiring.is_empty() {
                ui.label(RichText::new("No upcoming renewals within the next 7 days.").color(theme::SUCCESS));
            } else {
                for (t, days) in expiring.iter().take(5) {
                    let col = if *days <= 2 { theme::DANGER } else { theme::WARNING };
                    ui.label(
                        RichText::new(format!(
                            "• {} — {:.2} {} (D{:+} • {})",
                            t.name, t.price, t.currency, days, t.renewal_date
                        ))
                        .color(col),
                    );
                }
            }
        });

        cols[0].add_space(10.0);

        theme::card_frame(app.cfg.theme).show(&mut cols[0], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("⏱ Priority Tasks").strong().size(15.0));
                if ui.small_button("Open →").clicked() {
                    app.active_tab = NavTab::Planner;
                }
            });
            ui.add_space(6.0);
            if active_tasks.is_empty() {
                ui.label(RichText::new("All tasks completed!").color(theme::SUCCESS));
            } else {
                for t in active_tasks.iter().take(5) {
                    ui.label(format!("• [P{}] {} ({} min)", t.priority, t.title, t.estimated_minutes));
                }
            }
        });

        theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("🔧 Upcoming Maintenance (≤ 30 days)").strong().size(15.0));
                if ui.small_button("Open →").clicked() {
                    app.active_tab = NavTab::Maintenance;
                }
            });
            ui.add_space(6.0);
            if upcoming_maint.is_empty() {
                ui.label(RichText::new("No urgent maintenance due.").color(theme::SUCCESS));
            } else {
                for m in upcoming_maint.iter().take(5) {
                    let col = if m.days_remaining <= 7 { theme::DANGER } else { theme::WARNING };
                    ui.label(
                        RichText::new(format!(
                            "• {}: {} ({} • D{:+})",
                            m.asset_name, m.description, m.next_due_date, m.days_remaining
                        ))
                        .color(col),
                    );
                }
            }
        });

        cols[1].add_space(10.0);

        theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("📉 Recent Price Drops").strong().size(15.0));
                if ui.small_button("Open →").clicked() {
                    app.active_tab = NavTab::Prices;
                }
            });
            ui.add_space(6.0);
            if drops.is_empty() {
                ui.label(
                    RichText::new("No recent price drops.")
                        .color(theme::muted_color(app.cfg.theme)),
                );
            } else {
                for p in drops.iter().take(5) {
                    let cur = p.last_price.unwrap_or(0.0);
                    ui.label(
                        RichText::new(format!(
                            "• {}: {:.2} {} (target {:.2} {})",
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
            ui.label(RichText::new("Quick start:").strong());
            ui.label("Try all 10 tools instantly with realistic sample data.");
            if ui.button("✨ Generate demo data").clicked() {
                match localforge_tools::backup::seed_demo_data(&mut app.db) {
                    Ok(_) => app.toast(theme::ToastKind::Success, "Demo data generated!"),
                    Err(e) => app.toast(theme::ToastKind::Error, format!("Demo error: {e}")),
                }
            }
        });
    });
}
