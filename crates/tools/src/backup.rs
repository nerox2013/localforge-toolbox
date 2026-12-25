use anyhow::{Context, Result};
use chrono::{Duration, Local};
use localforge_core::Database;
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::{bank, crm, jobs, maintenance, planner, prices, recipes, text_utils, trials, vault};

#[derive(Debug, Serialize, Deserialize)]
pub struct FullBackup {
    pub exported_at: String,
    pub version: String,
    pub trials: Vec<trials::Trial>,
    pub recipes: Vec<recipes::Recipe>,
    pub bank_rules: Vec<bank::BankRule>,
    pub bank_transactions: Vec<bank::BankTransaction>,
    pub ai_chats: Vec<vault::AiChat>,
    pub price_items: Vec<prices::PriceItem>,
    pub planner_tasks: Vec<planner::PlannerTask>,
    pub maintenance_assets: Vec<maintenance::MaintenanceAsset>,
    pub job_applications: Vec<jobs::JobApplication>,
    pub crm_contacts: Vec<crm::CrmContact>,
    pub text_snippets: Vec<text_utils::TextSnippet>,
}

pub fn export_json_backup(db: &Database, dest: &Path) -> Result<()> {
    let backup = FullBackup {
        exported_at: Local::now().to_rfc3339(),
        version: "1.0.0".to_string(),
        trials: trials::list_trials(db)?,
        recipes: recipes::list_recipes(db, "")?,
        bank_rules: bank::list_rules(db)?,
        bank_transactions: bank::list_transactions(db)?,
        ai_chats: vault::list_or_search_chats(db, "")?,
        price_items: prices::list_price_items(db)?,
        planner_tasks: planner::list_tasks(db)?,
        maintenance_assets: maintenance::list_assets(db)?,
        job_applications: jobs::list_applications(db)?,
        crm_contacts: crm::list_contacts(db)?,
        text_snippets: text_utils::list_snippets(db)?,
    };
    let json = serde_json::to_string_pretty(&backup)?;
    std::fs::write(dest, json)
        .with_context(|| format!("Écriture de la sauvegarde JSON impossible: {:?}", dest))?;
    Ok(())
}

pub fn import_json_backup(db: &mut Database, src: &Path) -> Result<()> {
    let text = std::fs::read_to_string(src)
        .with_context(|| format!("Lecture de la sauvegarde JSON impossible: {:?}", src))?;
    let data: FullBackup = serde_json::from_str(&text)
        .context("Format JSON de sauvegarde LocalForge invalide")?;

    db.clear_all_data()?;

    for t in data.trials {
        trials::create_trial(
            db,
            &trials::NewTrial {
                name: t.name,
                price: t.price,
                currency: t.currency,
                billing_cycle: t.billing_cycle,
                renewal_date: t.renewal_date,
                cancel_url: t.cancel_url,
                status: t.status,
                notes: t.notes,
            },
        )?;
    }
    for r in data.recipes {
        recipes::save_recipe(db, &r)?;
    }
    for rule in data.bank_rules {
        bank::add_rule(db, &rule.keyword, &rule.category, rule.priority)?;
    }
    for tx in data.bank_transactions {
        db.conn().execute(
            "INSERT INTO bank_transactions (tx_date, label, amount, category, source_file) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![tx.tx_date, tx.label, tx.amount, tx.category, tx.source_file],
        )?;
    }
    for c in data.ai_chats {
        vault::create_chat(db, &c.title, &c.model, &c.tags, &c.chat_date, &c.content)?;
    }
    for p in data.price_items {
        let id = prices::create_price_item(db, &p.name, &p.url, &p.css_selector, p.target_price, &p.currency)?;
        if let Some(lp) = p.last_price {
            prices::record_price(db, id, lp)?;
        }
    }
    for t in data.planner_tasks {
        let id = planner::create_task(db, &t.title, t.estimated_minutes, &t.deadline, None, t.priority)?;
        planner::set_task_status(db, id, &t.status)?;
    }
    for a in data.maintenance_assets {
        maintenance::create_asset(db, &a.name, &a.category, &a.purchase_date, &a.warranty_end, a.current_km, &a.notes)?;
    }
    for j in data.job_applications {
        jobs::create_application(db, &j.company, &j.role, &j.offer_url, &j.cv_version, &j.applied_date, &j.status, &j.notes)?;
    }
    for c in data.crm_contacts {
        crm::create_contact(db, &c.name, &c.context, &c.last_interaction, &c.next_followup, &c.already_told_notes)?;
    }
    for s in data.text_snippets {
        text_utils::save_snippet(db, &s.label, &s.content)?;
    }

    Ok(())
}

/// Seeds realistic sample data in English across all 10 tools.
pub fn seed_demo_data(db: &mut Database) -> Result<()> {
    let today = Local::now().date_naive();
    let in_3_days = (today + Duration::days(3)).format("%Y-%m-%d").to_string();
    let in_18_days = (today + Duration::days(18)).format("%Y-%m-%d").to_string();
    let today_str = today.format("%Y-%m-%d").to_string();

    // 1. Trial Guard
    trials::create_trial(
        db,
        &trials::NewTrial {
            name: "Adobe Creative Cloud Trial".into(),
            price: 59.99,
            currency: "EUR".into(),
            billing_cycle: "trial".into(),
            renewal_date: in_3_days.clone(),
            cancel_url: "https://account.adobe.com/plans".into(),
            status: "active".into(),
            notes: "Cancel before auto-renewal".into(),
        },
    )?;
    trials::create_trial(
        db,
        &trials::NewTrial {
            name: "Proton Mail Plus".into(),
            price: 47.88,
            currency: "EUR".into(),
            billing_cycle: "yearly".into(),
            renewal_date: in_18_days.clone(),
            cancel_url: "https://account.proton.me".into(),
            status: "active".into(),
            notes: "Primary yearly email subscription".into(),
        },
    )?;

    // 2. Recipes
    recipes::save_recipe(
        db,
        &recipes::Recipe {
            id: 0,
            title: "Classic Spaghetti Carbonara".into(),
            source_url: "https://example.com/carbonara".into(),
            prep_time: "10 min".into(),
            cook_time: "12 min".into(),
            servings: "2 servings".into(),
            ingredients: vec![
                "200g spaghetti".into(),
                "100g guanciale".into(),
                "2 egg yolks + 1 whole egg".into(),
                "50g grated pecorino romano".into(),
                "Freshly cracked black pepper".into(),
            ],
            steps: vec![
                "Boil pasta al dente in salted water.".into(),
                "Crisp guanciale over medium heat without extra oil.".into(),
                "Whisk eggs, pecorino, and pepper off the heat.".into(),
                "Toss pasta with a splash of pasta water and the egg mixture off the heat.".into(),
            ],
        },
    )?;

    // 3. Bank Statements
    let sample_csv = "Date;Label;Debit;Credit\n2026-12-01;UBER TRIP DOWNTOWN;24,50;\n2026-12-03;CARREFOUR MARKET;38,45;\n2026-12-05;ELECTRIC UTILITY BILL;89,20;\n2026-12-10;PAYROLL DEPOSIT ACME;;2950,00\n";
    let _ = bank::import_csv_bytes(db, sample_csv.as_bytes(), "demo_bank.csv");

    // 4. AI Chat Vault
    vault::create_chat(
        db,
        "Rust Release Binary Size Optimization",
        "Claude 3.7",
        "rust,cargo,performance",
        &today_str,
        "### Question\nHow can I shrink a Rust release binary?\n\n### Answer\nEnable `lto = true`, `codegen-units = 1`, `strip = true`, and `opt-level = \"s\"` in `[profile.release]`.",
    )?;

    // 5. Price Watcher
    let pid = prices::create_price_item(
        db,
        "Keychron K2 Mechanical Keyboard",
        "https://example.com/keychron-k2",
        ".price",
        95.0,
        "EUR",
    )?;
    prices::record_price(db, pid, 109.90)?;
    prices::record_price(db, pid, 89.90)?;

    // 6. Planner
    let t1 = planner::create_task(db, "Sort invoices & bank statements", 25, &today_str, None, 1)?;
    planner::create_task(db, "Prepare tax filing folder", 40, &today_str, Some(t1), 1)?;
    planner::create_task(db, "Call mechanic for annual service", 15, &today_str, None, 2)?;

    // 7. Maintenance
    let aid = maintenance::create_asset(
        db,
        "Car — Daily Commuter Sedan",
        "Car",
        "2023-05-15",
        "2028-05-15",
        Some(32_400),
        "All-season tires installed in Oct.",
    )?;
    let last_year = (today - Duration::days(355)).format("%Y-%m-%d").to_string();
    maintenance::add_log(db, aid, &last_year, 210.0, "Annual inspection & oil change", Some(12), Some(15_000), Some(18_000))?;

    // 8. Job Applications
    jobs::create_application(db, "Mistral Tech", "Rust Engineer", "https://example.com/job1", "CV_Rust_2026_v3.pdf", &today_str, "Interview", "Technical screen scheduled")?;
    jobs::create_application(db, "DataForge", "Backend Developer", "https://example.com/job2", "CV_Rust_2026_v3.pdf", &today_str, "Applied", "")?;
    jobs::create_application(db, "WebCorp", "Fullstack Developer", "", "CV_General_v1.pdf", &today_str, "Rejected", "")?;

    // 9. Personal Mini-CRM
    let cid = crm::create_contact(
        db,
        "Lucas Martin",
        "Former colleague — cycling enthusiast",
        &today_str,
        &in_18_days,
        "Already talked about LocalForge and the mountain hike.",
    )?;
    crm::add_debt(db, cid, "owed_to_me", "Book: The Rust Programming Language")?;

    // 10. Snippets
    text_utils::save_snippet(db, "Quick backup command", "localforge backup --output backup.db")?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn seed_demo_and_json_backup_roundtrip() {
        let mut db = Database::open_in_memory().expect("db");
        seed_demo_data(&mut db).expect("seed");
        assert!(!trials::list_trials(&db).expect("trials").is_empty());
        assert!(!recipes::list_recipes(&db, "").expect("recipes").is_empty());

        let dir = tempdir().expect("dir");
        let backup_file = dir.path().join("backup.json");
        export_json_backup(&db, &backup_file).expect("export");

        let mut db2 = Database::open_in_memory().expect("db2");
        import_json_backup(&mut db2, &backup_file).expect("import");
        assert_eq!(trials::list_trials(&db2).expect("trials2").len(), 2);
        assert_eq!(jobs::list_applications(&db2).expect("jobs2").len(), 3);
    }
}
