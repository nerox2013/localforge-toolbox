mod dashboard;
mod settings;
mod tools_1_5;
mod tools_6_10;

use crate::notify::send_notification;
use crate::theme::{self, Toast, ToastKind};
use chrono::Local;
use egui::{Align, Color32, Layout, RichText, Rounding, ScrollArea, Stroke, Vec2};
use localforge_core::{AppConfig, AppPaths, Database, ThemeMode};
use localforge_tools::trials;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Dashboard,
    Trials,
    Recipes,
    Bank,
    Vault,
    Prices,
    Planner,
    Maintenance,
    Jobs,
    Crm,
    TextUtils,
    Settings,
}

impl NavTab {
    pub fn label(&self) -> &'static str {
        match self {
            NavTab::Dashboard => "🏠 Tableau de bord",
            NavTab::Trials => "🛡 1. Trial Guard",
            NavTab::Recipes => "🍳 2. Recettes Zéro Blabla",
            NavTab::Bank => "💳 3. Relevés Bancaires",
            NavTab::Vault => "🤖 4. AI Chat Vault",
            NavTab::Prices => "📉 5. Price Watcher",
            NavTab::Planner => "⏱ 6. Planificateur Focus",
            NavTab::Maintenance => "🔧 7. Carnet d'Entretien",
            NavTab::Jobs => "📄 8. Tracker CV & Jobs",
            NavTab::Crm => "👥 9. Mini-CRM Perso",
            NavTab::TextUtils => "✂ 10. Boîte à Texte",
            NavTab::Settings => "⚙ Paramètres",
        }
    }
}

pub struct PriceCheckResult {
    pub item_id: i64,
    pub item_name: String,
    pub result: Result<f64, String>,
}

pub struct LocalForgeApp {
    pub paths: AppPaths,
    pub cfg: AppConfig,
    pub db: Database,
    pub active_tab: NavTab,
    pub toasts: Vec<Toast>,
    pub startup_notified: bool,

    // États des formulaires Outils 1-5
    pub trial_name: String,
    pub trial_price: String,
    pub trial_cycle: String,
    pub trial_date: String,
    pub trial_url: String,
    pub trial_notes: String,

    pub recipe_url: String,
    pub recipe_manual_input: String,
    pub recipe_show_manual: bool,
    pub recipe_filter: String,
    pub recipe_selected_id: Option<i64>,

    pub bank_rule_kw: String,
    pub bank_rule_cat: String,

    pub vault_search: String,
    pub vault_title: String,
    pub vault_model: String,
    pub vault_tags: String,
    pub vault_content: String,
    pub vault_selected_id: Option<i64>,

    pub price_name: String,
    pub price_url: String,
    pub price_selector: String,
    pub price_target: String,
    pub price_manual_html: String,
    pub price_manual_item_id: Option<i64>,
    pub price_selected_id: Option<i64>,
    pub price_rx: Option<Receiver<PriceCheckResult>>,
    pub price_checking: bool,

    // États des formulaires Outils 6-10
    pub task_title: String,
    pub task_minutes: i64,
    pub task_deadline: String,
    pub task_priority: i64,
    pub task_dep_id: Option<i64>,
    pub planner_start_hour: u32,
    pub focus_task_title: Option<String>,
    pub focus_remaining_secs: u64,
    pub focus_running: bool,
    pub focus_last_tick: Option<Instant>,

    pub maint_name: String,
    pub maint_category: String,
    pub maint_purchase: String,
    pub maint_warranty: String,
    pub maint_km: String,
    pub maint_notes: String,
    pub maint_selected_asset: Option<i64>,
    pub maint_log_date: String,
    pub maint_log_cost: String,
    pub maint_log_desc: String,
    pub maint_log_months: String,

    pub job_company: String,
    pub job_role: String,
    pub job_url: String,
    pub job_cv: String,
    pub job_status: String,
    pub job_notes: String,

    pub crm_name: String,
    pub crm_context: String,
    pub crm_last: String,
    pub crm_next: String,
    pub crm_notes: String,
    pub crm_selected_id: Option<i64>,
    pub crm_debt_dir: String,
    pub crm_debt_item: String,

    pub text_input: String,
    pub text_output: String,
    pub text_pwd_len: usize,
    pub text_pwd_symbols: bool,
    pub text_snippet_label: String,
}

impl LocalForgeApp {
    pub fn new(paths: AppPaths, cfg: AppConfig, db: Database) -> Self {
        let today = Local::now().format("%Y-%m-%d").to_string();
        Self {
            paths,
            cfg,
            db,
            active_tab: NavTab::Dashboard,
            toasts: Vec::new(),
            startup_notified: false,

            trial_name: String::new(),
            trial_price: "9.99".into(),
            trial_cycle: "monthly".into(),
            trial_date: today.clone(),
            trial_url: String::new(),
            trial_notes: String::new(),

            recipe_url: String::new(),
            recipe_manual_input: String::new(),
            recipe_show_manual: false,
            recipe_filter: String::new(),
            recipe_selected_id: None,

            bank_rule_kw: String::new(),
            bank_rule_cat: "Transport".into(),

            vault_search: String::new(),
            vault_title: String::new(),
            vault_model: "Claude".into(),
            vault_tags: String::new(),
            vault_content: String::new(),
            vault_selected_id: None,

            price_name: String::new(),
            price_url: String::new(),
            price_selector: String::new(),
            price_target: "50.0".into(),
            price_manual_html: String::new(),
            price_manual_item_id: None,
            price_selected_id: None,
            price_rx: None,
            price_checking: false,

            task_title: String::new(),
            task_minutes: 25,
            task_deadline: today.clone(),
            task_priority: 2,
            task_dep_id: None,
            planner_start_hour: 9,
            focus_task_title: None,
            focus_remaining_secs: 0,
            focus_running: false,
            focus_last_tick: None,

            maint_name: String::new(),
            maint_category: "Maison".into(),
            maint_purchase: today.clone(),
            maint_warranty: String::new(),
            maint_km: String::new(),
            maint_notes: String::new(),
            maint_selected_asset: None,
            maint_log_date: today.clone(),
            maint_log_cost: "0.0".into(),
            maint_log_desc: String::new(),
            maint_log_months: "12".into(),

            job_company: String::new(),
            job_role: String::new(),
            job_url: String::new(),
            job_cv: "CV_2026_v1.pdf".into(),
            job_status: "Envoyé".into(),
            job_notes: String::new(),

            crm_name: String::new(),
            crm_context: String::new(),
            crm_last: today.clone(),
            crm_next: String::new(),
            crm_notes: String::new(),
            crm_selected_id: None,
            crm_debt_dir: "owed_to_me".into(),
            crm_debt_item: String::new(),

            text_input: String::new(),
            text_output: String::new(),
            text_pwd_len: 20,
            text_pwd_symbols: true,
            text_snippet_label: String::new(),
        }
    }

    pub fn toast(&mut self, kind: ToastKind, msg: impl Into<String>) {
        self.toasts.push(Toast {
            message: msg.into(),
            kind,
            created_at: Instant::now(),
        });
    }

    pub fn copy_to_clipboard(&mut self, text: &str, label: &str) {
        match arboard::Clipboard::new().and_then(|mut cb| cb.set_text(text.to_string())) {
            Ok(_) => self.toast(ToastKind::Success, format!("{label} copié dans le presse-papiers.")),
            Err(e) => self.toast(ToastKind::Error, format!("Presse-papiers indisponible: {e}")),
        }
    }

    pub fn save_config(&mut self) {
        if let Err(e) = self.cfg.save(&self.paths.config_path) {
            self.toast(ToastKind::Error, format!("Erreur sauvegarde config: {e}"));
        }
    }

    pub fn poll_background_tasks(&mut self, ctx: &egui::Context) {
        // Notification de démarrage unique pour essais expirant sous 7 jours
        if !self.startup_notified {
            self.startup_notified = true;
            if let Ok(urgent) = trials::expiring_within_days(&self.db, 7) {
                if !urgent.is_empty() {
                    let msg = format!(
                        "{} essai(s) ou abonnement(s) arrivent à échéance sous 7 jours.",
                        urgent.len()
                    );
                    send_notification(self.cfg.notifications_enabled, "LocalForge — Trial Guard", &msg);
                }
            }
        }

        // Minuteur Focus
        if self.focus_running {
            let now = Instant::now();
            if let Some(last) = self.focus_last_tick {
                let elapsed = now.duration_since(last).as_secs();
                if elapsed >= 1 {
                    self.focus_last_tick = Some(now);
                    if self.focus_remaining_secs <= elapsed {
                        self.focus_remaining_secs = 0;
                        self.focus_running = false;
                        let title = self
                            .focus_task_title
                            .clone()
                            .unwrap_or_else(|| "Bloc Focus".into());
                        self.toast(ToastKind::Success, format!("Minuteur terminé : {title} !"));
                        send_notification(
                            self.cfg.notifications_enabled,
                            "LocalForge — Minuteur Focus",
                            &format!("Session terminée pour « {title} » !"),
                        );
                    } else {
                        self.focus_remaining_secs -= elapsed;
                    }
                }
            } else {
                self.focus_last_tick = Some(now);
            }
            ctx.request_repaint_after(Duration::from_millis(500));
        }

        // Réception des résultats de vérification de prix (thread dédié)
        let mut finished = false;
        let mut outcomes = Vec::new();
        if let Some(rx) = &self.price_rx {
            loop {
                match rx.try_recv() {
                    Ok(res) => outcomes.push(res),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        for res in outcomes {
            match res.result {
                Ok(new_price) => match localforge_tools::prices::record_price(&self.db, res.item_id, new_price) {
                    Ok(o) => {
                        if o.hit_target {
                            let msg = format!(
                                "Cible atteinte pour {} : {:.2} € !",
                                o.item_name, o.new_price
                            );
                            self.toast(ToastKind::Success, msg.clone());
                            send_notification(
                                self.cfg.notifications_enabled,
                                "LocalForge — Baisse de prix",
                                &msg,
                            );
                        } else {
                            self.toast(
                                ToastKind::Info,
                                format!("{} mis à jour : {:.2} €", o.item_name, o.new_price),
                            );
                        }
                    }
                    Err(e) => self.toast(ToastKind::Error, format!("Erreur DB prix: {e}")),
                },
                Err(e) => self.toast(ToastKind::Error, format!("{} : {e}", res.item_name)),
            }
        }
        if finished {
            self.price_rx = None;
            self.price_checking = false;
        }

        // Purge des toasts > 5s
        self.toasts.retain(|t| t.created_at.elapsed() < Duration::from_secs(5));
        if !self.toasts.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(400));
        }
    }
}

impl eframe::App for LocalForgeApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_background_tasks(ctx);

        // Barre de statut en bas
        egui::TopBottomPanel::bottom("status_bar")
            .exact_height(28.0)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let badge_color = match self.paths.mode {
                        localforge_core::AppMode::Portable => theme::WARNING,
                        localforge_core::AppMode::Installed => theme::SUCCESS,
                    };
                    ui.label(
                        RichText::new(format!(" ● {} ", self.paths.mode.label_fr()))
                            .strong()
                            .color(badge_color),
                    );
                    ui.separator();
                    ui.label(
                        RichText::new(format!("DB : {}", self.paths.db_path.display()))
                            .small()
                            .color(theme::muted_color(self.cfg.theme)),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let theme_lbl = match self.cfg.theme {
                            ThemeMode::Dark => "☀ Clair",
                            ThemeMode::Light => "🌙 Sombre",
                        };
                        if ui.small_button(theme_lbl).clicked() {
                            self.cfg.theme = match self.cfg.theme {
                                ThemeMode::Dark => ThemeMode::Light,
                                ThemeMode::Light => ThemeMode::Dark,
                            };
                            theme::apply_theme(ctx, self.cfg.theme);
                            self.save_config();
                        }
                        if self.focus_running {
                            let m = self.focus_remaining_secs / 60;
                            let s = self.focus_remaining_secs % 60;
                            ui.label(
                                RichText::new(format!("⏱ Focus {:02}:{:02}", m, s))
                                    .strong()
                                    .color(theme::ACCENT),
                            );
                        }
                    });
                });
            });

        // Sidebar de navigation à gauche
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(220.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.heading(RichText::new("⚒ LocalForge").strong().color(theme::ACCENT));
                ui.label(
                    RichText::new("Toolbox 100 % locale • v1.0.0")
                        .small()
                        .color(theme::muted_color(self.cfg.theme)),
                );
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                ScrollArea::vertical().show(ui, |ui| {
                    let nav_items = [
                        NavTab::Dashboard,
                        NavTab::Trials,
                        NavTab::Recipes,
                        NavTab::Bank,
                        NavTab::Vault,
                        NavTab::Prices,
                        NavTab::Planner,
                        NavTab::Maintenance,
                        NavTab::Jobs,
                        NavTab::Crm,
                        NavTab::TextUtils,
                    ];

                    for tab in nav_items {
                        let selected = self.active_tab == tab;
                        let btn = egui::Button::new(
                            RichText::new(tab.label()).color(if selected {
                                Color32::WHITE
                            } else {
                                ui.visuals().text_color()
                            }),
                        )
                        .fill(if selected { theme::ACCENT } else { Color32::TRANSPARENT })
                        .min_size(Vec2::new(196.0, 30.0));

                        if ui.add(btn).clicked() {
                            self.active_tab = tab;
                        }
                        if tab == NavTab::Dashboard {
                            ui.add_space(4.0);
                            ui.separator();
                            ui.add_space(4.0);
                        }
                    }

                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    let selected = self.active_tab == NavTab::Settings;
                    let btn = egui::Button::new(
                        RichText::new(NavTab::Settings.label()).color(if selected {
                            Color32::WHITE
                        } else {
                            ui.visuals().text_color()
                        }),
                    )
                    .fill(if selected { theme::ACCENT } else { Color32::TRANSPARENT })
                    .min_size(Vec2::new(196.0, 30.0));
                    if ui.add(btn).clicked() {
                        self.active_tab = NavTab::Settings;
                    }
                });
            });

        // Zone centrale
        egui::CentralPanel::default().show(ctx, |ui| {
            // Bandeau de Toasts en haut
            if !self.toasts.is_empty() {
                for toast in &self.toasts {
                    let (bg, fg) = match toast.kind {
                        ToastKind::Success => (Color32::from_rgb(6, 78, 59), Color32::from_rgb(167, 243, 208)),
                        ToastKind::Error => (Color32::from_rgb(127, 29, 29), Color32::from_rgb(254, 202, 202)),
                        ToastKind::Info => (Color32::from_rgb(30, 58, 138), Color32::from_rgb(191, 219, 254)),
                    };
                    egui::Frame::none()
                        .fill(bg)
                        .rounding(Rounding::same(6.0))
                        .stroke(Stroke::new(1.0_f32, fg))
                        .inner_margin(egui::Margin::symmetric(12.0, 6.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(&toast.message).color(fg).strong());
                        });
                    ui.add_space(4.0);
                }
            }

            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                match self.active_tab {
                    NavTab::Dashboard => dashboard::show(self, ui),
                    NavTab::Trials => tools_1_5::show_trials(self, ui),
                    NavTab::Recipes => tools_1_5::show_recipes(self, ui),
                    NavTab::Bank => tools_1_5::show_bank(self, ui),
                    NavTab::Vault => tools_1_5::show_vault(self, ui),
                    NavTab::Prices => tools_1_5::show_prices(self, ui),
                    NavTab::Planner => tools_6_10::show_planner(self, ui),
                    NavTab::Maintenance => tools_6_10::show_maintenance(self, ui),
                    NavTab::Jobs => tools_6_10::show_jobs(self, ui),
                    NavTab::Crm => tools_6_10::show_crm(self, ui),
                    NavTab::TextUtils => tools_6_10::show_text_utils(self, ui),
                    NavTab::Settings => settings::show(self, ui, ctx),
                }
            });
        });
    }
}
