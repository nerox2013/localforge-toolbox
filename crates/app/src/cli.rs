use anyhow::{Context, Result};
use chrono::Local;
use clap::{Parser, Subcommand};
use localforge_core::{AppConfig, AppPaths, Database};
use localforge_tools::{
    backup, bank, crm, jobs, maintenance, planner, prices, recipes, text_utils, trials, vault,
};
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(
    name = "localforge",
    version,
    about = "LocalForge Toolbox — 10 outils du quotidien 100 % locaux (GUI + CLI)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Affiche le mode actif (PORTABLE / INSTALLÉ) et les chemins locaux
    Info,
    /// Gère les données de démonstration
    Demo {
        /// Remplit la base avec des données d'exemple réalistes en français
        #[arg(long)]
        seed: bool,
        /// Vide toutes les tables de la base de données
        #[arg(long)]
        reset: bool,
    },
    /// Sauvegarde la base SQLite (.db) ou exporte en JSON (--json)
    Backup {
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Restaure une sauvegarde JSON complète
    Restore {
        #[arg(short, long)]
        input: PathBuf,
    },
    /// Outil 1 : Trial Guard (abonnements & essais gratuits)
    Trials {
        #[command(subcommand)]
        action: TrialsCmd,
    },
    /// Outil 2 : Extracteur de Recettes « Zéro Blabla »
    Recipe {
        #[command(subcommand)]
        action: RecipeCmd,
    },
    /// Outil 3 : Nettoyeur & Catégoriseur Bancaire (CSV)
    Bank {
        #[command(subcommand)]
        action: BankCmd,
    },
    /// Outil 4 : AI Chat Vault (archives IA & recherche FTS5)
    Vault {
        #[command(subcommand)]
        action: VaultCmd,
    },
    /// Outil 5 : Any-Site Price Watcher (suivi de prix)
    Prices {
        #[command(subcommand)]
        action: PricesCmd,
    },
    /// Outil 6 : Planificateur Anti-Cécité Temporelle
    Planner {
        #[command(subcommand)]
        action: PlannerCmd,
    },
    /// Outil 7 : Carnet d'Entretien Maison / Voiture / Matériel
    Maintenance {
        #[command(subcommand)]
        action: MaintenanceCmd,
    },
    /// Outil 8 : Tracker de Versions de CV & Candidatures
    Jobs {
        #[command(subcommand)]
        action: JobsCmd,
    },
    /// Outil 9 : Mini-CRM Perso & Mémoire Sociale
    Crm {
        #[command(subcommand)]
        action: CrmCmd,
    },
    /// Outil 10 : Nettoyeur de Texte & Utilitaires Rapides
    Text {
        #[command(subcommand)]
        action: TextCmd,
    },
}

#[derive(Subcommand, Debug)]
pub enum TrialsCmd {
    List,
    Expiring {
        #[arg(short, long, default_value_t = 7)]
        days: i64,
    },
    Add {
        name: String,
        price: f64,
        renewal_date: String,
        #[arg(long, default_value = "monthly")]
        cycle: String,
        #[arg(long, default_value = "")]
        cancel_url: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum RecipeCmd {
    List {
        #[arg(short, long, default_value = "")]
        ingredient: String,
    },
    Extract {
        url: String,
        #[arg(long)]
        save: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum BankCmd {
    Import { file: PathBuf },
    Summary,
    Export { output: PathBuf },
}

#[derive(Subcommand, Debug)]
pub enum VaultCmd {
    List {
        #[arg(short, long, default_value = "")]
        query: String,
    },
    Add {
        title: String,
        content: String,
        #[arg(long, default_value = "Claude")]
        model: String,
        #[arg(long, default_value = "")]
        tags: String,
    },
    ImportJson {
        file: PathBuf,
    },
}

#[derive(Subcommand, Debug)]
pub enum PricesCmd {
    List,
    Add {
        name: String,
        url: String,
        target_price: f64,
        #[arg(long, default_value = "")]
        selector: String,
    },
    Check,
}

#[derive(Subcommand, Debug)]
pub enum PlannerCmd {
    List,
    Add {
        title: String,
        minutes: i64,
        #[arg(long, default_value = "")]
        deadline: String,
        #[arg(long, default_value_t = 2)]
        priority: i64,
    },
    Schedule {
        #[arg(long, default_value_t = 9)]
        start_hour: u32,
        #[arg(long, default_value_t = 20)]
        buffer: u8,
    },
}

#[derive(Subcommand, Debug)]
pub enum MaintenanceCmd {
    List,
    Upcoming {
        #[arg(short, long, default_value_t = 30)]
        days: i64,
    },
    AddAsset {
        name: String,
        #[arg(long, default_value = "Maison")]
        category: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum JobsCmd {
    List,
    Stats,
    Add {
        company: String,
        role: String,
        cv_version: String,
        #[arg(long, default_value = "Envoyé")]
        status: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum CrmCmd {
    List,
    Debts,
    Add {
        name: String,
        #[arg(long, default_value = "")]
        context: String,
        #[arg(long, default_value = "")]
        followup: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum TextCmd {
    PdfFix { text: String },
    Dedup { text: String },
    Emails { text: String },
    Urls { text: String },
    B64Enc { text: String },
    B64Dec { text: String },
    Password {
        #[arg(short, long, default_value_t = 20)]
        length: usize,
        #[arg(long, default_value_t = true)]
        symbols: bool,
    },
    Passphrase {
        #[arg(short, long, default_value_t = 4)]
        words: usize,
    },
}

pub fn execute_cli(cmd: Commands, paths: &AppPaths, _cfg: &AppConfig, db: &mut Database) -> Result<()> {
    match cmd {
        Commands::Info => {
            println!("LocalForge Toolbox v{}", env!("CARGO_PKG_VERSION"));
            println!("Mode actif : {}", paths.mode.label_fr());
            println!("Base SQLite : {}", paths.db_path.display());
            println!("Configuration : {}", paths.config_path.display());
            println!("Exports : {}", paths.exports_dir.display());
            println!("Version du schéma : v{}", db.schema_version()?);
        }
        Commands::Demo { seed, reset } => {
            if reset {
                db.clear_all_data()?;
                println!("Base de données vidée avec succès.");
            }
            if seed {
                backup::seed_demo_data(db)?;
                println!("Données de démonstration générées pour les 10 outils.");
            }
            if !seed && !reset {
                println!("Utilisez --seed pour générer des données de démo ou --reset pour vider la base.");
            }
        }
        Commands::Backup { output, json } => {
            if json {
                backup::export_json_backup(db, &output)?;
                println!("Sauvegarde JSON créée : {}", output.display());
            } else {
                db.backup_to(&output)?;
                println!("Sauvegarde SQLite créée : {}", output.display());
            }
        }
        Commands::Restore { input } => {
            backup::import_json_backup(db, &input)?;
            println!("Sauvegarde JSON restaurée depuis : {}", input.display());
        }
        Commands::Trials { action } => match action {
            TrialsCmd::List => {
                let items = trials::list_trials(db)?;
                let sum = trials::compute_summary(&items, Local::now().date_naive());
                println!(
                    "Abonnements actifs: {} | Mensuel: {:.2} € | Annuel: {:.2} € | Échéances ≤ 7j: {}",
                    sum.active_count, sum.monthly_total, sum.yearly_total, sum.expiring_soon_count
                );
                for t in items {
                    println!(
                        "- [{}] {} : {:.2} {} ({}) — échéance {}",
                        t.status, t.name, t.price, t.currency, t.billing_cycle, t.renewal_date
                    );
                }
            }
            TrialsCmd::Expiring { days } => {
                let items = trials::expiring_within_days(db, days)?;
                if items.is_empty() {
                    println!("Aucun essai ou abonnement n'expire dans les {days} jours.");
                } else {
                    for (t, d) in items {
                        println!("- {} : J{:+} ({}) — {}", t.name, d, t.renewal_date, t.cancel_url);
                    }
                }
            }
            TrialsCmd::Add { name, price, renewal_date, cycle, cancel_url } => {
                let id = trials::create_trial(
                    db,
                    &trials::NewTrial {
                        name,
                        price,
                        currency: "EUR".into(),
                        billing_cycle: cycle,
                        renewal_date,
                        cancel_url,
                        status: "active".into(),
                        notes: String::new(),
                    },
                )?;
                println!("Abonnement/essai ajouté (id={id}).");
            }
        },
        Commands::Recipe { action } => match action {
            RecipeCmd::List { ingredient } => {
                let recs = recipes::list_recipes(db, &ingredient)?;
                for r in recs {
                    println!("- [#{}] {} ({} ingrédients, {} étapes)", r.id, r.title, r.ingredients.len(), r.steps.len());
                }
            }
            RecipeCmd::Extract { url, save } => {
                let r = recipes::fetch_and_parse_recipe(&url)?;
                println!("{}", r.to_markdown());
                if save {
                    let id = recipes::save_recipe(db, &r)?;
                    println!("Recette sauvegardée (id={id}).");
                }
            }
        },
        Commands::Bank { action } => match action {
            BankCmd::Import { file } => {
                let n = bank::import_csv_file(db, &file)?;
                println!("{n} transactions importées et catégorisées.");
            }
            BankCmd::Summary => {
                let txs = bank::list_transactions(db)?;
                for s in bank::category_summary(&txs) {
                    println!("- {:<22} : {:>9.2} € ({} ops, {:.1}%)", s.category, s.total, s.count, s.percentage);
                }
            }
            BankCmd::Export { output } => {
                let n = bank::export_cleaned_csv(db, &output)?;
                println!("{n} transactions exportées vers {}", output.display());
            }
        },
        Commands::Vault { action } => match action {
            VaultCmd::List { query } => {
                let chats = vault::list_or_search_chats(db, &query)?;
                for c in chats {
                    println!("- [#{}] {} [{}] ({}) — tags: {}", c.id, c.title, c.model, c.chat_date, c.tags);
                }
            }
            VaultCmd::Add { title, content, model, tags } => {
                let id = vault::create_chat(db, &title, &model, &tags, "", &content)?;
                println!("Conversation archivée (id={id}).");
            }
            VaultCmd::ImportJson { file } => {
                let raw = std::fs::read_to_string(&file)
                    .with_context(|| format!("Lecture impossible: {:?}", file))?;
                let n = vault::import_json_export(db, &raw)?;
                println!("{n} conversations importées dans AI Chat Vault.");
            }
        },
        Commands::Prices { action } => match action {
            PricesCmd::List => {
                for p in prices::list_price_items(db)? {
                    let lp = p.last_price.map(|v| format!("{v:.2}")).unwrap_or_else(|| "—".into());
                    println!("- [#{}] {} : {} {} (cible: {:.2} {})", p.id, p.name, lp, p.currency, p.target_price, p.currency);
                }
            }
            PricesCmd::Add { name, url, target_price, selector } => {
                let id = prices::create_price_item(db, &name, &url, &selector, target_price, "EUR")?;
                println!("Produit ajouté au suivi de prix (id={id}).");
            }
            PricesCmd::Check => {
                for p in prices::list_price_items(db)? {
                    match prices::fetch_price_from_url(&p.url, &p.css_selector) {
                        Ok(val) => {
                            let o = prices::record_price(db, p.id, val)?;
                            println!("✓ {} : {:.2} {}{}", o.item_name, o.new_price, p.currency, if o.hit_target { " [CIBLE ATTEINTE!]" } else { "" });
                        }
                        Err(e) => println!("✗ {} : {}", p.name, e),
                    }
                }
            }
        },
        Commands::Planner { action } => match action {
            PlannerCmd::List => {
                for t in planner::list_tasks(db)? {
                    println!("- [#{}] [{}] {} ({} min, P{})", t.id, t.status, t.title, t.estimated_minutes, t.priority);
                }
            }
            PlannerCmd::Add { title, minutes, deadline, priority } => {
                let id = planner::create_task(db, &title, minutes, &deadline, None, priority)?;
                println!("Tâche ajoutée (id={id}).");
            }
            PlannerCmd::Schedule { start_hour, buffer } => {
                let tasks = planner::list_tasks(db)?;
                for b in planner::build_daily_schedule(&tasks, start_hour, 0, buffer) {
                    println!("{}–{} | {:>3} min | {}", b.start_time, b.end_time, b.minutes, b.label);
                }
            }
        },
        Commands::Maintenance { action } => match action {
            MaintenanceCmd::List => {
                for a in maintenance::list_assets(db)? {
                    let total = maintenance::total_cost_for_asset(db, a.id)?;
                    println!("- [#{}] {} ({}) — coût total: {:.2} €", a.id, a.name, a.category, total);
                }
            }
            MaintenanceCmd::Upcoming { days } => {
                for u in maintenance::upcoming_maintenances(db, days)? {
                    println!("- {} : {} — échéance {} (J{:+})", u.asset_name, u.description, u.next_due_date, u.days_remaining);
                }
            }
            MaintenanceCmd::AddAsset { name, category } => {
                let id = maintenance::create_asset(db, &name, &category, "", "", None, "")?;
                println!("Équipement ajouté (id={id}).");
            }
        },
        Commands::Jobs { action } => match action {
            JobsCmd::List => {
                for j in jobs::list_applications(db)? {
                    println!("- [#{}] {} — {} [{}] (CV: {})", j.id, j.company, j.role, j.status, j.cv_version);
                }
            }
            JobsCmd::Stats => {
                let apps = jobs::list_applications(db)?;
                for s in jobs::cv_conversion_stats(&apps) {
                    println!("- {} : {}/{} entretiens ({:.1}%), {} offres", s.cv_version, s.interviews, s.total_sent, s.response_rate_pct, s.offers);
                }
            }
            JobsCmd::Add { company, role, cv_version, status } => {
                let id = jobs::create_application(db, &company, &role, "", &cv_version, "", &status, "")?;
                println!("Candidature enregistrée (id={id}).");
            }
        },
        Commands::Crm { action } => match action {
            CrmCmd::List => {
                for c in crm::list_contacts(db)? {
                    println!("- [#{}] {} ({}) — relance: {}", c.id, c.name, c.context, c.next_followup);
                }
            }
            CrmCmd::Debts => {
                for d in crm::list_debts(db)? {
                    let dir = if d.direction == "owed_to_me" { "Me doit" } else { "Je dois" };
                    println!("- [{}] {} ({}) : {}", if d.settled { "Réglé" } else { "En cours" }, d.contact_name, dir, d.item_or_amount);
                }
            }
            CrmCmd::Add { name, context, followup } => {
                let id = crm::create_contact(db, &name, &context, "", &followup, "")?;
                println!("Contact ajouté (id={id}).");
            }
        },
        Commands::Text { action } => match action {
            TextCmd::PdfFix { text } => println!("{}", text_utils::fix_pdf_line_breaks(&text)),
            TextCmd::Dedup { text } => println!("{}", text_utils::deduplicate_lines(&text)),
            TextCmd::Emails { text } => println!("{}", text_utils::extract_emails(&text).join("\n")),
            TextCmd::Urls { text } => println!("{}", text_utils::extract_urls(&text).join("\n")),
            TextCmd::B64Enc { text } => println!("{}", text_utils::encode_base64(&text)),
            TextCmd::B64Dec { text } => println!("{}", text_utils::decode_base64(&text)?),
            TextCmd::Password { length, symbols } => println!("{}", text_utils::generate_password(length, symbols)),
            TextCmd::Passphrase { words } => println!("{}", text_utils::generate_passphrase(words)),
        },
    }
    Ok(())
}
