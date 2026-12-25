use crate::theme::{self, ToastKind};
use crate::ui::{LocalForgeApp, PriceCheckResult};
use chrono::Local;
use egui::{ComboBox, RichText, TextEdit, Ui};
use localforge_tools::{bank, prices, recipes, trials, vault};
use std::sync::mpsc;

// ============================================================================
// OUTIL 1 : TRIAL GUARD
// ============================================================================
pub fn show_trials(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("🛡 1. Trial Guard — Essais gratuits & Abonnements");
    ui.add_space(6.0);

    let items = trials::list_trials(&app.db).unwrap_or_default();
    let today = Local::now().date_naive();
    let sum = trials::compute_summary(&items, today);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("Actifs : {}", sum.active_count)).strong());
            ui.separator();
            ui.label(
                RichText::new(format!("Coût mensuel : {:.2} €", sum.monthly_total))
                    .strong()
                    .color(theme::ACCENT),
            );
            ui.separator();
            ui.label(
                RichText::new(format!("Coût annuel : {:.2} €", sum.yearly_total))
                    .strong()
                    .color(theme::WARNING),
            );
            ui.separator();
            let exp_col = if sum.expiring_soon_count > 0 { theme::DANGER } else { theme::SUCCESS };
            ui.label(
                RichText::new(format!("Échéances ≤ 7j : {}", sum.expiring_soon_count))
                    .strong()
                    .color(exp_col),
            );
        });
    });

    ui.add_space(8.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Ajouter un abonnement ou essai gratuit").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Nom :");
            ui.add(TextEdit::singleline(&mut app.trial_name).desired_width(170.0).hint_text("Ex: Netflix"));
            ui.label("Prix (€) :");
            ui.add(TextEdit::singleline(&mut app.trial_price).desired_width(65.0));
            ui.label("Cycle :");
            ComboBox::from_id_salt("trial_cycle_cb")
                .selected_text(&app.trial_cycle)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.trial_cycle, "monthly".into(), "monthly");
                    ui.selectable_value(&mut app.trial_cycle, "yearly".into(), "yearly");
                    ui.selectable_value(&mut app.trial_cycle, "trial".into(), "trial");
                });
            ui.label("Échéance (AAAA-MM-JJ) :");
            ui.add(TextEdit::singleline(&mut app.trial_date).desired_width(100.0));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Lien résiliation :");
            ui.add(TextEdit::singleline(&mut app.trial_url).desired_width(260.0).hint_text("https://..."));
            ui.label("Notes :");
            ui.add(TextEdit::singleline(&mut app.trial_notes).desired_width(180.0));
            if ui.button("➕ Ajouter").clicked() {
                if app.trial_name.trim().is_empty() {
                    app.toast(ToastKind::Error, "Le nom est obligatoire.");
                } else {
                    let price = app.trial_price.replace(',', ".").parse::<f64>().unwrap_or(0.0);
                    match trials::create_trial(
                        &app.db,
                        &trials::NewTrial {
                            name: app.trial_name.clone(),
                            price,
                            currency: "EUR".into(),
                            billing_cycle: app.trial_cycle.clone(),
                            renewal_date: app.trial_date.clone(),
                            cancel_url: app.trial_url.clone(),
                            status: "active".into(),
                            notes: app.trial_notes.clone(),
                        },
                    ) {
                        Ok(_) => {
                            app.trial_name.clear();
                            app.trial_url.clear();
                            app.trial_notes.clear();
                            app.toast(ToastKind::Success, "Abonnement enregistré.");
                        }
                        Err(e) => app.toast(ToastKind::Error, format!("Erreur: {e}")),
                    }
                }
            }
        });
    });

    ui.add_space(8.0);

    for item in items {
        let days = item.days_until_renewal(today);
        let is_urgent = item.status == "active" && days.map(|d| d <= 7).unwrap_or(false);
        theme::card_frame(app.cfg.theme).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let status_col = if item.status != "active" {
                    theme::muted_color(app.cfg.theme)
                } else if is_urgent {
                    theme::DANGER
                } else {
                    theme::SUCCESS
                };
                ui.label(RichText::new(&item.name).strong().size(15.0));
                ui.label(RichText::new(format!("[{}]", item.status)).color(status_col));
                ui.label(format!("{:.2} {} ({})", item.price, item.currency, item.billing_cycle));
                let day_txt = match days {
                    Some(d) if d < 0 => format!("Dépassé ({d}j)"),
                    Some(d) => format!("Dans {d}j ({})", item.renewal_date),
                    None => item.renewal_date.clone(),
                };
                ui.label(
                    RichText::new(day_txt).color(if is_urgent { theme::DANGER } else { theme::muted_color(app.cfg.theme) }),
                );
                if !item.cancel_url.is_empty() && ui.small_button("📋 Copier lien résiliation").clicked() {
                    app.copy_to_clipboard(&item.cancel_url, "Lien de résiliation");
                }
                let next_status = if item.status == "active" { "cancelled" } else { "active" };
                let toggle_lbl = if item.status == "active" { "Résilier" } else { "Réactiver" };
                if ui.small_button(toggle_lbl).clicked() {
                    let _ = trials::update_trial_status(&app.db, item.id, next_status);
                }
                if ui.small_button("🗑").clicked() {
                    let _ = trials::delete_trial(&app.db, item.id);
                }
            });
            if !item.notes.is_empty() {
                ui.label(RichText::new(&item.notes).small().color(theme::muted_color(app.cfg.theme)));
            }
        });
        ui.add_space(4.0);
    }
}

// ============================================================================
// OUTIL 2 : EXTRACTEUR DE RECETTES « ZÉRO BLABLA »
// ============================================================================
pub fn show_recipes(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("🍳 2. Extracteur de Recettes « Zéro Blabla »");
    ui.add_space(6.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("URL :");
            ui.add(
                TextEdit::singleline(&mut app.recipe_url)
                    .desired_width(420.0)
                    .hint_text("https://www.marmiton.org/..."),
            );
            if ui.button("⚡ Extraire & Sauvegarder").clicked() {
                match recipes::fetch_and_parse_recipe(&app.recipe_url) {
                    Ok(rec) => match recipes::save_recipe(&app.db, &rec) {
                        Ok(id) => {
                            app.recipe_selected_id = Some(id);
                            app.recipe_url.clear();
                            app.toast(ToastKind::Success, format!("Recette « {} » extraite !", rec.title));
                        }
                        Err(e) => app.toast(ToastKind::Error, format!("Erreur DB: {e}")),
                    },
                    Err(e) => {
                        app.recipe_show_manual = true;
                        app.toast(ToastKind::Error, format!("{e}"));
                    }
                }
            }
            ui.checkbox(&mut app.recipe_show_manual, "Secours : coller HTML / texte");
        });

        if app.recipe_show_manual {
            ui.add_space(4.0);
            ui.label(
                RichText::new("Si le site bloque ou utilise 100 % JavaScript, collez le code HTML ou le texte brut de la recette ci-dessous :")
                    .small()
                    .color(theme::muted_color(app.cfg.theme)),
            );
            ui.add(
                TextEdit::multiline(&mut app.recipe_manual_input)
                    .desired_rows(5)
                    .desired_width(f32::INFINITY),
            );
            if ui.button("📥 Parser et sauvegarder le contenu collé").clicked() {
                match recipes::parse_recipe_from_input(&app.recipe_manual_input, &app.recipe_url) {
                    Ok(rec) => match recipes::save_recipe(&app.db, &rec) {
                        Ok(id) => {
                            app.recipe_selected_id = Some(id);
                            app.recipe_manual_input.clear();
                            app.toast(ToastKind::Success, format!("Recette « {} » sauvegardée !", rec.title));
                        }
                        Err(e) => app.toast(ToastKind::Error, format!("Erreur DB: {e}")),
                    },
                    Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                }
            }
        }
    });

    ui.add_space(8.0);

    ui.horizontal(|ui| {
        ui.label("🔍 Filtrer par titre ou ingrédient :");
        ui.add(TextEdit::singleline(&mut app.recipe_filter).desired_width(260.0));
    });
    ui.add_space(6.0);

    let recs = recipes::list_recipes(&app.db, &app.recipe_filter).unwrap_or_default();
    ui.columns(2, |cols| {
        cols[0].label(RichText::new(format!("Recettes sauvegardées ({})", recs.len())).strong());
        for r in &recs {
            let selected = app.recipe_selected_id == Some(r.id);
            cols[0].horizontal(|ui| {
                if ui.selectable_label(selected, &r.title).clicked() {
                    app.recipe_selected_id = Some(r.id);
                }
                if ui.small_button("🗑").clicked() {
                    let _ = recipes::delete_recipe(&app.db, r.id);
                    if selected {
                        app.recipe_selected_id = None;
                    }
                }
            });
        }

        if let Some(sel) = recs.iter().find(|r| Some(r.id) == app.recipe_selected_id).or_else(|| recs.first()) {
            theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading(&sel.title);
                    if ui.button("📄 Exporter .md").clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name(format!("{}.md", sel.title.replace(' ', "_")))
                            .add_filter("Markdown", &["md"])
                            .save_file()
                        {
                            match std::fs::write(&path, sel.to_markdown()) {
                                Ok(_) => app.toast(ToastKind::Success, format!("Exporté vers {}", path.display())),
                                Err(e) => app.toast(ToastKind::Error, format!("Erreur export: {e}")),
                            }
                        }
                    }
                });
                if !sel.prep_time.is_empty() || !sel.cook_time.is_empty() || !sel.servings.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "Prép: {} | Cuisson: {} | Portions: {}",
                            sel.prep_time, sel.cook_time, sel.servings
                        ))
                        .small()
                        .color(theme::muted_color(app.cfg.theme)),
                    );
                }
                ui.separator();
                ui.label(RichText::new("Ingrédients").strong());
                for ing in &sel.ingredients {
                    ui.label(format!("• {ing}"));
                }
                ui.add_space(6.0);
                ui.label(RichText::new("Étapes").strong());
                for (i, step) in sel.steps.iter().enumerate() {
                    ui.label(format!("{}. {}", i + 1, step));
                }
            });
        }
    });
}

// ============================================================================
// OUTIL 3 : NETTOYEUR & CATÉGORISEUR DE RELEVÉS BANCAIRES (CSV)
// ============================================================================
pub fn show_bank(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("💳 3. Nettoyeur & Catégoriseur de Relevés Bancaires (CSV)");
    let _ = bank::ensure_default_rules(&app.db);
    ui.add_space(6.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("📂 Importer un relevé CSV").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("CSV Bancaire", &["csv", "txt"])
                    .pick_file()
                {
                    match bank::import_csv_file(&app.db, &path) {
                        Ok(n) => app.toast(ToastKind::Success, format!("{n} transactions importées et catégorisées !")),
                        Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                    }
                }
            }
            if ui.button("🔄 Recatégoriser tout").clicked() {
                match bank::recategorize_all(&app.db) {
                    Ok(n) => app.toast(ToastKind::Info, format!("{n} transactions mises à jour.")),
                    Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                }
            }
            if ui.button("💾 Exporter CSV nettoyé").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("releve_nettoye.csv")
                    .add_filter("CSV", &["csv"])
                    .save_file()
                {
                    match bank::export_cleaned_csv(&app.db, &path) {
                        Ok(n) => app.toast(ToastKind::Success, format!("{n} lignes exportées vers {}", path.display())),
                        Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                    }
                }
            }
            if ui.button("🗑 Vider les transactions").clicked() {
                let _ = bank::clear_transactions(&app.db);
                app.toast(ToastKind::Info, "Transactions effacées.");
            }
        });
    });

    ui.add_space(8.0);
    let txs = bank::list_transactions(&app.db).unwrap_or_default();
    let stats = bank::category_summary(&txs);
    let rules = bank::list_rules(&app.db).unwrap_or_default();

    ui.columns(2, |cols| {
        theme::card_frame(app.cfg.theme).show(&mut cols[0], |ui| {
            ui.label(RichText::new("Récapitulatif par catégorie").strong());
            ui.add_space(4.0);
            if stats.is_empty() {
                ui.label(RichText::new("Importez un fichier CSV pour voir la répartition.").color(theme::muted_color(app.cfg.theme)));
            } else {
                for s in &stats {
                    let col = if s.total >= 0.0 { theme::SUCCESS } else { theme::WARNING };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(&s.category).strong());
                        ui.label(RichText::new(format!("{:.2} €", s.total)).color(col));
                        ui.label(RichText::new(format!("({} ops • {:.1}%)", s.count, s.percentage)).small());
                    });
                }
            }
        });

        theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
            ui.label(RichText::new("Règles de catégorisation").strong());
            ui.horizontal_wrapped(|ui| {
                ui.add(TextEdit::singleline(&mut app.bank_rule_kw).desired_width(120.0).hint_text("Mot-clé (ex: SNCF)"));
                ui.add(TextEdit::singleline(&mut app.bank_rule_cat).desired_width(120.0).hint_text("Catégorie"));
                if ui.button("➕ Règle").clicked() && !app.bank_rule_kw.trim().is_empty() {
                    let _ = bank::add_rule(&app.db, &app.bank_rule_kw, &app.bank_rule_cat, 5);
                    app.bank_rule_kw.clear();
                    let _ = bank::recategorize_all(&app.db);
                    app.toast(ToastKind::Success, "Règle ajoutée et appliquée.");
                }
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical().max_height(150.0).show(ui, |ui| {
                for r in rules.iter().take(30) {
                    ui.horizontal(|ui| {
                        ui.label(format!("« {} » → {}", r.keyword, r.category));
                        if ui.small_button("×").clicked() {
                            let _ = bank::delete_rule(&app.db, r.id);
                        }
                    });
                }
            });
        });
    });

    ui.add_space(8.0);
    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new(format!("Transactions ({})", txs.len())).strong());
        egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
            for tx in txs.iter().take(100) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&tx.tx_date).monospace());
                    ui.label(&tx.label);
                    ui.label(RichText::new(format!("[{}]", tx.category)).color(theme::ACCENT));
                    let col = if tx.amount >= 0.0 { theme::SUCCESS } else { theme::DANGER };
                    ui.label(RichText::new(format!("{:+.2} €", tx.amount)).color(col).strong());
                });
            }
        });
    });
}

// ============================================================================
// OUTIL 4 : AI CHAT VAULT
// ============================================================================
pub fn show_vault(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("🤖 4. AI Chat Vault — Archiveur de conversations IA");
    ui.add_space(6.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("🔍 Recherche plein texte (FTS5) :");
            ui.add(TextEdit::singleline(&mut app.vault_search).desired_width(280.0).hint_text("Mot-clé, code, modèle..."));
            if ui.button("📂 Importer export JSON (ChatGPT / Claude)").clicked() {
                if let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() {
                    match std::fs::read_to_string(&path).and_then(|s| {
                        vault::import_json_export(&app.db, &s)
                            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
                    }) {
                        Ok(n) => app.toast(ToastKind::Success, format!("{n} conversations importées !")),
                        Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                    }
                }
            }
        });
    });

    ui.add_space(8.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Archiver une nouvelle conversation (Markdown / texte)").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Titre :");
            ui.add(TextEdit::singleline(&mut app.vault_title).desired_width(200.0));
            ui.label("Modèle :");
            ui.add(TextEdit::singleline(&mut app.vault_model).desired_width(110.0));
            ui.label("Tags :");
            ui.add(TextEdit::singleline(&mut app.vault_tags).desired_width(150.0).hint_text("rust,sql"));
        });
        ui.add(
            TextEdit::multiline(&mut app.vault_content)
                .desired_rows(4)
                .desired_width(f32::INFINITY)
                .hint_text("Collez ici votre conversation ou snippet IA..."),
        );
        if ui.button("💾 Archiver dans le coffre").clicked() {
            if app.vault_title.trim().is_empty() || app.vault_content.trim().is_empty() {
                app.toast(ToastKind::Error, "Titre et contenu obligatoires.");
            } else {
                match vault::create_chat(&app.db, &app.vault_title, &app.vault_model, &app.vault_tags, "", &app.vault_content) {
                    Ok(id) => {
                        app.vault_selected_id = Some(id);
                        app.vault_title.clear();
                        app.vault_content.clear();
                        app.toast(ToastKind::Success, "Conversation archivée et indexée (FTS5).");
                    }
                    Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                }
            }
        }
    });

    ui.add_space(8.0);
    let chats = vault::list_or_search_chats(&app.db, &app.vault_search).unwrap_or_default();
    ui.columns(2, |cols| {
        cols[0].label(RichText::new(format!("Résultats ({})", chats.len())).strong());
        for c in &chats {
            let sel = app.vault_selected_id == Some(c.id);
            cols[0].horizontal(|ui| {
                if ui.selectable_label(sel, format!("{} [{}]", c.title, c.model)).clicked() {
                    app.vault_selected_id = Some(c.id);
                }
                if ui.small_button("🗑").clicked() {
                    let _ = vault::delete_chat(&app.db, c.id);
                }
            });
        }

        if let Some(c) = chats.iter().find(|x| Some(x.id) == app.vault_selected_id).or_else(|| chats.first()) {
            theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading(&c.title);
                    if ui.small_button("📋 Copier contenu").clicked() {
                        app.copy_to_clipboard(&c.content, "Conversation");
                    }
                });
                ui.label(
                    RichText::new(format!("Modèle: {} | Date: {} | Tags: {}", c.model, c.chat_date, c.tags))
                        .small()
                        .color(theme::muted_color(app.cfg.theme)),
                );
                ui.separator();
                let mut ro = c.content.clone();
                ui.add(TextEdit::multiline(&mut ro).desired_rows(12).desired_width(f32::INFINITY));
            });
        }
    });
}

// ============================================================================
// OUTIL 5 : ANY-SITE PRICE WATCHER
// ============================================================================
pub fn show_prices(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("📉 5. Any-Site Price Watcher — Suivi de prix universel");
    ui.add_space(6.0);

    let items = prices::list_price_items(&app.db).unwrap_or_default();

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Ajouter un produit à surveiller").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Nom :");
            ui.add(TextEdit::singleline(&mut app.price_name).desired_width(170.0));
            ui.label("URL :");
            ui.add(TextEdit::singleline(&mut app.price_url).desired_width(240.0));
            ui.label("Sélecteur CSS (opt.) :");
            ui.add(TextEdit::singleline(&mut app.price_selector).desired_width(120.0).hint_text(".price"));
            ui.label("Prix cible (€) :");
            ui.add(TextEdit::singleline(&mut app.price_target).desired_width(65.0));
            if ui.button("➕ Suivre").clicked() {
                if app.price_name.trim().is_empty() || app.price_url.trim().is_empty() {
                    app.toast(ToastKind::Error, "Nom et URL requis.");
                } else {
                    let target = app.price_target.replace(',', ".").parse::<f64>().unwrap_or(0.0);
                    match prices::create_price_item(&app.db, &app.price_name, &app.price_url, &app.price_selector, target, "EUR") {
                        Ok(_) => {
                            app.price_name.clear();
                            app.price_url.clear();
                            app.price_selector.clear();
                            app.toast(ToastKind::Success, "Produit ajouté au suivi de prix.");
                        }
                        Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                    }
                }
            }
        });

        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let btn = ui.add_enabled(!app.price_checking, egui::Button::new("🔄 Vérifier les prix maintenant"));
            if btn.clicked() {
                let to_check: Vec<(i64, String, String, String)> = items
                    .iter()
                    .map(|p| (p.id, p.name.clone(), p.url.clone(), p.css_selector.clone()))
                    .collect();
                if to_check.is_empty() {
                    app.toast(ToastKind::Info, "Aucun produit à vérifier.");
                } else {
                    let (tx, rx) = mpsc::channel();
                    app.price_rx = Some(rx);
                    app.price_checking = true;
                    std::thread::spawn(move || {
                        for (id, name, url, sel) in to_check {
                            let res = prices::fetch_price_from_url(&url, &sel).map_err(|e| e.to_string());
                            let _ = tx.send(PriceCheckResult {
                                item_id: id,
                                item_name: name,
                                result: res,
                            });
                        }
                    });
                    app.toast(ToastKind::Info, "Vérification des prix lancée en arrière-plan...");
                }
            }
            if app.price_checking {
                ui.spinner();
                ui.label("Vérification en cours...");
            }
        });
    });

    ui.add_space(8.0);

    for item in &items {
        theme::card_frame(app.cfg.theme).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(&item.name).strong().size(15.0));
                let cur_str = item.last_price.map(|p| format!("{p:.2} {}", item.currency)).unwrap_or_else(|| "Non vérifié".into());
                let trend_col = match (item.last_price, item.previous_price) {
                    (Some(c), Some(p)) if c < p => theme::SUCCESS,
                    (Some(c), Some(p)) if c > p => theme::DANGER,
                    _ => theme::ACCENT,
                };
                ui.label(RichText::new(cur_str).strong().color(trend_col));
                if let (Some(c), Some(p)) = (item.last_price, item.previous_price) {
                    let diff = c - p;
                    if diff.abs() > 0.009 {
                        ui.label(RichText::new(format!("({:+.2} {})", diff, item.currency)).color(trend_col));
                    }
                }
                ui.label(RichText::new(format!("Cible : {:.2} {}", item.target_price, item.currency)).small());
                if ui.small_button("📊 Historique").clicked() {
                    app.price_selected_id = Some(item.id);
                }
                if ui.small_button("📋 Coller HTML/prix").clicked() {
                    app.price_manual_item_id = Some(item.id);
                }
                if ui.small_button("🗑").clicked() {
                    let _ = prices::delete_price_item(&app.db, item.id);
                }
            });

            if app.price_manual_item_id == Some(item.id) {
                ui.horizontal(|ui| {
                    ui.add(
                        TextEdit::singleline(&mut app.price_manual_html)
                            .desired_width(300.0)
                            .hint_text("Collez le prix (ex: 89,90 €) ou un extrait HTML"),
                    );
                    if ui.small_button("Enregistrer relevé").clicked() {
                        let parsed = prices::extract_price_from_html(&app.price_manual_html, &item.css_selector)
                            .or_else(|_| {
                                prices::parse_price_number(&app.price_manual_html)
                                    .ok_or_else(|| anyhow::anyhow!("Prix non reconnu"))
                            });
                        match parsed {
                            Ok(val) => {
                                let _ = prices::record_price(&app.db, item.id, val);
                                app.price_manual_html.clear();
                                app.price_manual_item_id = None;
                                app.toast(ToastKind::Success, format!("Relevé manuel enregistré : {val:.2} €"));
                            }
                            Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                        }
                    }
                });
            }

            if app.price_selected_id == Some(item.id) {
                let hist = prices::price_history(&app.db, item.id).unwrap_or_default();
                if !hist.is_empty() {
                    ui.separator();
                    ui.label(RichText::new("Historique des relevés :").small().strong());
                    for h in hist.iter().take(8) {
                        ui.label(RichText::new(format!("• {} → {:.2} {}", h.checked_at, h.price, item.currency)).small());
                    }
                }
            }
        });
        ui.add_space(4.0);
    }
}
