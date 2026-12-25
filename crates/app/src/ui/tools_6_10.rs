use crate::theme::{self, ToastKind};
use crate::ui::LocalForgeApp;
use egui::{ComboBox, RichText, TextEdit, Ui};
use localforge_tools::{crm, jobs, maintenance, planner, text_utils};
use std::time::Instant;

// ============================================================================
// TOOL 6: ANTI-TIME-BLINDNESS PLANNER
// ============================================================================
pub fn show_planner(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("⏱ 6. Anti-Time-Blindness Planner (Focus)");
    ui.add_space(6.0);

    let tasks = planner::list_tasks(&app.db).unwrap_or_default();

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            let mins = app.focus_remaining_secs / 60;
            let secs = app.focus_remaining_secs % 60;
            let active_lbl = app
                .focus_task_title
                .as_deref()
                .unwrap_or("No active task");
            ui.label(
                RichText::new(format!("⏱ {:02}:{:02}", mins, secs))
                    .size(24.0)
                    .strong()
                    .color(theme::ACCENT),
            );
            ui.label(RichText::new(active_lbl).strong());
            if app.focus_running {
                if ui.button("⏸ Pause").clicked() {
                    app.focus_running = false;
                }
            } else if app.focus_remaining_secs > 0 && ui.button("▶ Resume").clicked() {
                app.focus_running = true;
                app.focus_last_tick = Some(Instant::now());
            }
            if app.focus_remaining_secs > 0 && ui.button("⏹ Stop").clicked() {
                app.focus_running = false;
                app.focus_remaining_secs = 0;
                app.focus_task_title = None;
            }
        });
    });

    ui.add_space(8.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("New task").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Title:");
            ui.add(TextEdit::singleline(&mut app.task_title).desired_width(220.0));
            ui.label("Duration (min):");
            ui.add(egui::DragValue::new(&mut app.task_minutes).range(5..=480));
            ui.label("Deadline:");
            ui.add(TextEdit::singleline(&mut app.task_deadline).desired_width(95.0));
            ui.label("Priority:");
            ComboBox::from_id_salt("task_prio_cb")
                .selected_text(format!("P{}", app.task_priority))
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.task_priority, 1, "P1 (High)");
                    ui.selectable_value(&mut app.task_priority, 2, "P2 (Normal)");
                    ui.selectable_value(&mut app.task_priority, 3, "P3 (Low)");
                });
            ui.label("After:");
            let dep_label = app
                .task_dep_id
                .and_then(|id| tasks.iter().find(|t| t.id == id).map(|t| t.title.clone()))
                .unwrap_or_else(|| "None".into());
            ComboBox::from_id_salt("task_dep_cb")
                .selected_text(dep_label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.task_dep_id, None, "None");
                    for t in &tasks {
                        if t.status != "done" {
                            ui.selectable_value(&mut app.task_dep_id, Some(t.id), &t.title);
                        }
                    }
                });
            if ui.button("➕ Add").clicked() && !app.task_title.trim().is_empty() {
                match planner::create_task(
                    &app.db,
                    &app.task_title,
                    app.task_minutes,
                    &app.task_deadline,
                    app.task_dep_id,
                    app.task_priority,
                ) {
                    Ok(_) => {
                        app.task_title.clear();
                        app.task_dep_id = None;
                        app.toast(ToastKind::Success, "Task added to planner.");
                    }
                    Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                }
            }
        });
    });

    ui.add_space(8.0);

    ui.columns(2, |cols| {
        theme::card_frame(app.cfg.theme).show(&mut cols[0], |ui| {
            ui.label(RichText::new("Tasks").strong());
            for t in &tasks {
                ui.horizontal_wrapped(|ui| {
                    let mut done = t.status == "done";
                    if ui.checkbox(&mut done, "").changed() {
                        let _ = planner::set_task_status(&app.db, t.id, if done { "done" } else { "todo" });
                    }
                    ui.label(format!("[P{}] {} ({} min)", t.priority, t.title, t.estimated_minutes));
                    if !done && ui.small_button("▶ Focus").clicked() {
                        app.focus_task_title = Some(t.title.clone());
                        app.focus_remaining_secs = (t.estimated_minutes.max(1) as u64) * 60;
                        app.focus_running = true;
                        app.focus_last_tick = Some(Instant::now());
                    }
                    if ui.small_button("🗑").clicked() {
                        let _ = planner::delete_task(&app.db, t.id);
                    }
                });
            }
        });

        theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Auto-generated Daily Schedule").strong());
                ui.label("Start hour:");
                ui.add(egui::DragValue::new(&mut app.planner_start_hour).range(5..=22));
            });
            ui.label(
                RichText::new(format!("Incompressible buffer margin: +{}%", app.cfg.planner_buffer_percent))
                    .small()
                    .color(theme::muted_color(app.cfg.theme)),
            );
            ui.separator();
            let blocks = planner::build_daily_schedule(&tasks, app.planner_start_hour, 0, app.cfg.planner_buffer_percent);
            if blocks.is_empty() {
                ui.label("Add an active task to generate your schedule.");
            } else {
                for b in blocks {
                    let col = if b.is_buffer {
                        theme::WARNING
                    } else {
                        ui.visuals().text_color()
                    };
                    ui.label(
                        RichText::new(format!("{}–{} ({} min) • {}", b.start_time, b.end_time, b.minutes, b.label))
                            .color(col),
                    );
                }
            }
        });
    });
}

// ============================================================================
// TOOL 7: HOME / CAR / GEAR MAINTENANCE LOGBOOK
// ============================================================================
pub fn show_maintenance(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("🔧 7. Home / Car / Gear Maintenance Logbook");
    ui.add_space(6.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Add an asset").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Name:");
            ui.add(TextEdit::singleline(&mut app.maint_name).desired_width(180.0).hint_text("e.g. Furnace, Sedan"));
            ui.label("Category:");
            ComboBox::from_id_salt("maint_cat_cb")
                .selected_text(&app.maint_category)
                .show_ui(ui, |ui| {
                    for c in ["Home", "Car", "Computer", "Appliance", "Other"] {
                        ui.selectable_value(&mut app.maint_category, c.into(), c);
                    }
                });
            ui.label("Purchased:");
            ui.add(TextEdit::singleline(&mut app.maint_purchase).desired_width(90.0));
            ui.label("Warranty end:");
            ui.add(TextEdit::singleline(&mut app.maint_warranty).desired_width(90.0));
            ui.label("Mileage (opt.):");
            ui.add(TextEdit::singleline(&mut app.maint_km).desired_width(70.0));
            if ui.button("➕ Asset").clicked() && !app.maint_name.trim().is_empty() {
                let km = app.maint_km.trim().parse::<i64>().ok();
                match maintenance::create_asset(
                    &app.db,
                    &app.maint_name,
                    &app.maint_category,
                    &app.maint_purchase,
                    &app.maint_warranty,
                    km,
                    &app.maint_notes,
                ) {
                    Ok(id) => {
                        app.maint_selected_asset = Some(id);
                        app.maint_name.clear();
                        app.maint_notes.clear();
                        app.toast(ToastKind::Success, "Asset saved.");
                    }
                    Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                }
            }
        });
    });

    ui.add_space(8.0);
    let assets = maintenance::list_assets(&app.db).unwrap_or_default();

    ui.columns(2, |cols| {
        theme::card_frame(app.cfg.theme).show(&mut cols[0], |ui| {
            ui.label(RichText::new(format!("Assets ({})", assets.len())).strong());
            for a in &assets {
                let sel = app.maint_selected_asset == Some(a.id);
                let total = maintenance::total_cost_for_asset(&app.db, a.id).unwrap_or(0.0);
                ui.horizontal(|ui| {
                    if ui
                        .selectable_label(sel, format!("{} [{}] — {:.2}", a.name, a.category, total))
                        .clicked()
                    {
                        app.maint_selected_asset = Some(a.id);
                    }
                    if ui.small_button("🗑").clicked() {
                        let _ = maintenance::delete_asset(&app.db, a.id);
                    }
                });
            }
        });

        if let Some(asset) = assets
            .iter()
            .find(|a| Some(a.id) == app.maint_selected_asset)
            .or_else(|| assets.first())
        {
            theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
                let total = maintenance::total_cost_for_asset(&app.db, asset.id).unwrap_or(0.0);
                ui.heading(&asset.name);
                ui.label(
                    RichText::new(format!(
                        "Category: {} | Purchased: {} | Warranty: {} | Total cost: {:.2}",
                        asset.category, asset.purchase_date, asset.warranty_end, total
                    ))
                    .small()
                    .color(theme::muted_color(app.cfg.theme)),
                );
                ui.separator();

                ui.label(RichText::new("Log a service entry").strong());
                ui.horizontal_wrapped(|ui| {
                    ui.add(TextEdit::singleline(&mut app.maint_log_date).desired_width(90.0));
                    ui.add(TextEdit::singleline(&mut app.maint_log_desc).desired_width(180.0).hint_text("Oil change, filter..."));
                    ui.label("Cost:");
                    ui.add(TextEdit::singleline(&mut app.maint_log_cost).desired_width(55.0));
                    ui.label("Repeat (mo):");
                    ui.add(TextEdit::singleline(&mut app.maint_log_months).desired_width(40.0));
                    if ui.button("➕").clicked() && !app.maint_log_desc.trim().is_empty() {
                        let cost = app.maint_log_cost.replace(',', ".").parse::<f64>().unwrap_or(0.0);
                        let months = app.maint_log_months.trim().parse::<i64>().ok();
                        let _ = maintenance::add_log(&app.db, asset.id, &app.maint_log_date, cost, &app.maint_log_desc, months, None, None);
                        app.maint_log_desc.clear();
                        app.toast(ToastKind::Success, "Service entry saved.");
                    }
                });

                ui.add_space(6.0);
                let logs = maintenance::list_logs_for_asset(&app.db, asset.id).unwrap_or_default();
                for l in logs {
                    ui.label(format!(
                        "• {} — {} ({:.2}) {}",
                        l.log_date,
                        l.description,
                        l.cost,
                        if l.next_due_date.is_empty() {
                            String::new()
                        } else {
                            format!("→ Next due: {}", l.next_due_date)
                        }
                    ));
                }
            });
        }
    });
}

// ============================================================================
// TOOL 8: CV VERSION & JOB APPLICATION TRACKER
// ============================================================================
pub fn show_jobs(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("📄 8. CV Version & Job Application Tracker");
    ui.add_space(6.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Log a job application").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Company:");
            ui.add(TextEdit::singleline(&mut app.job_company).desired_width(150.0));
            ui.label("Role:");
            ui.add(TextEdit::singleline(&mut app.job_role).desired_width(160.0));
            ui.label("CV version:");
            ui.add(TextEdit::singleline(&mut app.job_cv).desired_width(140.0));
            ComboBox::from_id_salt("job_status_cb")
                .selected_text(&app.job_status)
                .show_ui(ui, |ui| {
                    for st in ["Applied", "Interview", "Rejected", "Offer"] {
                        ui.selectable_value(&mut app.job_status, st.into(), st);
                    }
                });
            if ui.button("➕ Save").clicked() && !app.job_company.trim().is_empty() {
                match jobs::create_application(&app.db, &app.job_company, &app.job_role, &app.job_url, &app.job_cv, "", &app.job_status, &app.job_notes) {
                    Ok(_) => {
                        app.job_company.clear();
                        app.job_role.clear();
                        app.job_url.clear();
                        app.toast(ToastKind::Success, "Application saved.");
                    }
                    Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                }
            }
        });
    });

    ui.add_space(8.0);
    let apps = jobs::list_applications(&app.db).unwrap_or_default();
    let stats = jobs::cv_conversion_stats(&apps);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Performance by CV Version").strong());
        if stats.is_empty() {
            ui.label("No statistics available yet.");
        } else {
            for s in stats {
                ui.label(format!(
                    "• {}: {} sent | {} interviews ({:.1}% conversion) | {} offers",
                    s.cv_version, s.total_sent, s.interviews, s.response_rate_pct, s.offers
                ));
            }
        }
    });

    ui.add_space(8.0);
    for a in apps {
        theme::card_frame(app.cfg.theme).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{} — {}", a.company, a.role)).strong());
                ui.label(RichText::new(format!("CV: {}", a.cv_version)).color(theme::ACCENT));
                ui.label(RichText::new(&a.applied_date).small());
                for st in ["Applied", "Interview", "Rejected", "Offer"] {
                    if ui.selectable_label(a.status == st, st).clicked() {
                        let _ = jobs::update_application_status(&app.db, a.id, st);
                    }
                }
                if ui.small_button("🗑").clicked() {
                    let _ = jobs::delete_application(&app.db, a.id);
                }
            });
        });
        ui.add_space(4.0);
    }
}

// ============================================================================
// TOOL 9: PERSONAL MINI-CRM & SOCIAL MEMORY
// ============================================================================
pub fn show_crm(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("👥 9. Personal Mini-CRM & Social Memory");
    ui.add_space(6.0);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("New contact").strong());
        ui.horizontal_wrapped(|ui| {
            ui.label("Name:");
            ui.add(TextEdit::singleline(&mut app.crm_name).desired_width(150.0));
            ui.label("Context:");
            ui.add(TextEdit::singleline(&mut app.crm_context).desired_width(180.0));
            ui.label("Next follow-up:");
            ui.add(TextEdit::singleline(&mut app.crm_next).desired_width(95.0).hint_text("YYYY-MM-DD"));
            if ui.button("➕ Contact").clicked() && !app.crm_name.trim().is_empty() {
                match crm::create_contact(&app.db, &app.crm_name, &app.crm_context, &app.crm_last, &app.crm_next, &app.crm_notes) {
                    Ok(id) => {
                        app.crm_selected_id = Some(id);
                        app.crm_name.clear();
                        app.crm_context.clear();
                        app.crm_notes.clear();
                        app.toast(ToastKind::Success, "Contact added.");
                    }
                    Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                }
            }
        });
    });

    ui.add_space(8.0);
    let contacts = crm::list_contacts(&app.db).unwrap_or_default();
    let debts = crm::list_debts(&app.db).unwrap_or_default();

    ui.columns(2, |cols| {
        theme::card_frame(app.cfg.theme).show(&mut cols[0], |ui| {
            ui.label(RichText::new(format!("Contacts ({})", contacts.len())).strong());
            for c in &contacts {
                let sel = app.crm_selected_id == Some(c.id);
                ui.horizontal(|ui| {
                    if ui.selectable_label(sel, format!("{} — {}", c.name, c.context)).clicked() {
                        app.crm_selected_id = Some(c.id);
                        app.crm_notes = c.already_told_notes.clone();
                        app.crm_last = c.last_interaction.clone();
                        app.crm_next = c.next_followup.clone();
                    }
                    if ui.small_button("🗑").clicked() {
                        let _ = crm::delete_contact(&app.db, c.id);
                    }
                });
            }
        });

        theme::card_frame(app.cfg.theme).show(&mut cols[1], |ui| {
            if let Some(c) = contacts.iter().find(|x| Some(x.id) == app.crm_selected_id) {
                ui.heading(&c.name);
                ui.label(RichText::new("Already told / Personal notes:").strong());
                ui.add(TextEdit::multiline(&mut app.crm_notes).desired_rows(4).desired_width(f32::INFINITY));
                if ui.button("💾 Save notes").clicked() {
                    let _ = crm::update_contact_notes(&app.db, c.id, &app.crm_last, &app.crm_next, &app.crm_notes);
                    app.toast(ToastKind::Success, "Notes updated.");
                }
                ui.separator();
                ui.label(RichText::new("Add a debt / loan:").strong());
                ui.horizontal_wrapped(|ui| {
                    ComboBox::from_id_salt("crm_debt_dir_cb")
                        .selected_text(if app.crm_debt_dir == "owed_to_me" { "Owes me" } else { "I owe" })
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut app.crm_debt_dir, "owed_to_me".into(), "Owes me");
                            ui.selectable_value(&mut app.crm_debt_dir, "i_owe".into(), "I owe");
                        });
                    ui.add(TextEdit::singleline(&mut app.crm_debt_item).desired_width(160.0).hint_text("Item or amount"));
                    if ui.button("➕").clicked() && !app.crm_debt_item.trim().is_empty() {
                        let _ = crm::add_debt(&app.db, c.id, &app.crm_debt_dir, &app.crm_debt_item);
                        app.crm_debt_item.clear();
                        app.toast(ToastKind::Success, "Debt/loan saved.");
                    }
                });
            } else {
                ui.label("Select a contact to edit \"Already told\" notes or loans.");
            }
        });
    });

    ui.add_space(8.0);
    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.label(RichText::new("Debts & Loans").strong());
        for d in debts {
            ui.horizontal(|ui| {
                let mut settled = d.settled;
                if ui.checkbox(&mut settled, "").changed() {
                    let _ = crm::toggle_debt_settled(&app.db, d.id, settled);
                }
                let dir = if d.direction == "owed_to_me" { "Owes me" } else { "I owe" };
                ui.label(format!("{} ({}): {}", d.contact_name, dir, d.item_or_amount));
                if ui.small_button("🗑").clicked() {
                    let _ = crm::delete_debt(&app.db, d.id);
                }
            });
        }
    });
}

// ============================================================================
// TOOL 10: TEXT CLEANER, CLIPBOARD & QUICK UTILITIES
// ============================================================================
pub fn show_text_utils(app: &mut LocalForgeApp, ui: &mut Ui) {
    ui.heading("✂ 10. Text Cleaner, Clipboard & Quick Utilities");
    ui.add_space(6.0);

    let stats = text_utils::text_stats(&app.text_input);

    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            if ui.button("🧹 Fix PDF line breaks").clicked() {
                app.text_output = text_utils::fix_pdf_line_breaks(&app.text_input);
            }
            if ui.button("♻ Deduplicate lines").clicked() {
                app.text_output = text_utils::deduplicate_lines(&app.text_input);
            }
            if ui.button("📧 Extract Emails").clicked() {
                app.text_output = text_utils::extract_emails(&app.text_input).join("\n");
            }
            if ui.button("🔗 Extract URLs").clicked() {
                app.text_output = text_utils::extract_urls(&app.text_input).join("\n");
            }
            if ui.button("🔐 Base64 Enc").clicked() {
                app.text_output = text_utils::encode_base64(&app.text_input);
            }
            if ui.button("🔓 Base64 Dec").clicked() {
                match text_utils::decode_base64(&app.text_input) {
                    Ok(res) => app.text_output = res,
                    Err(e) => app.toast(ToastKind::Error, format!("{e}")),
                }
            }
        });

        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label("Length:");
            ui.add(egui::DragValue::new(&mut app.text_pwd_len).range(8..=64));
            ui.checkbox(&mut app.text_pwd_symbols, "Symbols");
            if ui.button("🔑 Generate password").clicked() {
                app.text_output = text_utils::generate_password(app.text_pwd_len, app.text_pwd_symbols);
            }
            if ui.button("🎲 Generate passphrase").clicked() {
                app.text_output = text_utils::generate_passphrase(4);
            }
            if ui.button("📋 Copy result").clicked() {
                let out = app.text_output.clone();
                app.copy_to_clipboard(&out, "Result");
            }
        });
    });

    ui.add_space(8.0);
    ui.columns(2, |cols| {
        cols[0].label(
            RichText::new(format!(
                "Input ({} words • {} chars • {} lines)",
                stats.words, stats.chars, stats.lines
            ))
            .strong(),
        );
        cols[0].add(TextEdit::multiline(&mut app.text_input).desired_rows(12).desired_width(f32::INFINITY));

        cols[1].label(RichText::new("Output").strong());
        cols[1].add(TextEdit::multiline(&mut app.text_output).desired_rows(12).desired_width(f32::INFINITY));
    });

    ui.add_space(8.0);
    theme::card_frame(app.cfg.theme).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label("Save output as snippet:");
            ui.add(TextEdit::singleline(&mut app.text_snippet_label).desired_width(180.0).hint_text("Snippet name"));
            if ui.button("💾 Save").clicked() && !app.text_output.trim().is_empty() {
                let lbl = if app.text_snippet_label.trim().is_empty() {
                    "Quick snippet".to_string()
                } else {
                    app.text_snippet_label.clone()
                };
                let _ = text_utils::save_snippet(&app.db, &lbl, &app.text_output);
                app.text_snippet_label.clear();
                app.toast(ToastKind::Success, "Snippet saved.");
            }
        });
        let snippets = text_utils::list_snippets(&app.db).unwrap_or_default();
        for s in snippets.iter().take(6) {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&s.label).strong());
                if ui.small_button("📋 Copy").clicked() {
                    app.copy_to_clipboard(&s.content, &s.label);
                }
                if ui.small_button("🗑").clicked() {
                    let _ = text_utils::delete_snippet(&app.db, s.id);
                }
            });
        }
    });
}
