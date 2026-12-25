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

/// Génère un jeu réaliste de données de démonstration en français pour les 10 outils.
pub fn seed_demo_data(db: &mut Database) -> Result<()> {
    let today = Local::now().date_naive();
    let in_3_days = (today + Duration::days(3)).format("%Y-%m-%d").to_string();
    let in_18_days = (today + Duration::days(18)).format("%Y-%m-%d").to_string();
    let today_str = today.format("%Y-%m-%d").to_string();

    // 1. Trial Guard
    trials::create_trial(
        db,
        &trials::NewTrial {
            name: "Essai Adobe Creative Cloud".into(),
            price: 67.19,
            currency: "EUR".into(),
            billing_cycle: "trial".into(),
            renewal_date: in_3_days.clone(),
            cancel_url: "https://account.adobe.com/plans".into(),
            status: "active".into(),
            notes: "Résilier avant facturation automatique".into(),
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
            notes: "Abonnement annuel principal".into(),
        },
    )?;

    // 2. Recettes
    recipes::save_recipe(
        db,
        &recipes::Recipe {
            id: 0,
            title: "Pâtes Carbonara Traditionnelles".into(),
            source_url: "https://exemple.fr/carbonara".into(),
            prep_time: "10 min".into(),
            cook_time: "12 min".into(),
            servings: "2 personnes".into(),
            ingredients: vec![
                "200g spaghetti".into(),
                "100g guanciale".into(),
                "2 jaunes d'oeufs + 1 oeuf entier".into(),
                "50g pecorino romano râpé".into(),
                "Poivre noir fraîchement moulu".into(),
            ],
            steps: vec![
                "Cuire les pâtes al dente dans une eau salée.".into(),
                "Faire dorer le guanciale à feu moyen sans matière grasse.".into(),
                "Mélanger oeufs, pecorino et poivre hors du feu.".into(),
                "Émulsionner les pâtes avec un peu d'eau de cuisson et la sauce hors du feu.".into(),
            ],
        },
    )?;

    // 3. Relevés bancaires
    let sample_csv = "Date;Libellé;Débit;Crédit\n2026-12-01;CB SNCF VOYAGEURS PARIS;54,00;\n2026-12-03;CARREFOUR CITY;38,45;\n2026-12-05;EDF PRELEVEMENT;89,20;\n2026-12-10;VIREMENT SALAIRE ENTREPRISE;;2950,00\n";
    let _ = bank::import_csv_bytes(db, sample_csv.as_bytes(), "demo_banque.csv");

    // 4. AI Chat Vault
    vault::create_chat(
        db,
        "Optimisation binaire Rust Release",
        "Claude 3.7",
        "rust,cargo,performance",
        &today_str,
        "### Question\nComment réduire la taille d'un binaire Rust ?\n\n### Réponse\nActiver `lto = true`, `codegen-units = 1`, `strip = true` et `opt-level = \"s\"` dans `[profile.release]`.",
    )?;

    // 5. Price Watcher
    let pid = prices::create_price_item(
        db,
        "Clavier Mécanique Keychron K2",
        "https://exemple.fr/keychron-k2",
        ".price",
        95.0,
        "EUR",
    )?;
    prices::record_price(db, pid, 109.90)?;
    prices::record_price(db, pid, 89.90)?;

    // 6. Planificateur
    let t1 = planner::create_task(db, "Trier factures & relevés bancaires", 25, &today_str, None, 1)?;
    planner::create_task(db, "Préparer dossier impôts", 40, &today_str, Some(t1), 1)?;
    planner::create_task(db, "Appel garage révision annuelle", 15, &today_str, None, 2)?;

    // 7. Entretien
    let aid = maintenance::create_asset(
        db,
        "Voiture — Renault Clio V",
        "Voiture",
        "2023-05-15",
        "2028-05-15",
        Some(32_400),
        "Pneus 4 saisons montés en oct.",
    )?;
    let last_year = (today - Duration::days(355)).format("%Y-%m-%d").to_string();
    maintenance::add_log(db, aid, &last_year, 210.0, "Révision annuelle & vidange", Some(12), Some(15_000), Some(18_000))?;

    // 8. Candidatures
    jobs::create_application(db, "Mistral Tech", "Ingénieur Rust", "https://exemple.fr/job1", "CV_Rust_2026_v3.pdf", &today_str, "Entretien", "Échange technique prévu")?;
    jobs::create_application(db, "DataForge", "Backend Developer", "https://exemple.fr/job2", "CV_Rust_2026_v3.pdf", &today_str, "Envoyé", "")?;
    jobs::create_application(db, "WebCorp", "Dev Fullstack", "", "CV_Generaliste_v1.pdf", &today_str, "Refus", "")?;

    // 9. Mini-CRM
    let cid = crm::create_contact(
        db,
        "Lucas Martin",
        "Ancien collègue — passionné vélo",
        &today_str,
        &in_18_days,
        "Déjà parlé du projet LocalForge et de la rando dans les Vosges.",
    )?;
    crm::add_debt(db, cid, "owed_to_me", "Livre « The Rust Programming Language »")?;

    // 10. Snippets
    text_utils::save_snippet(db, "Commande backup rapide", "localforge backup --output sauvegarde.db")?;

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
