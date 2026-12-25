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
    about = "LocalForge Toolbox — 100% local everyday tools (GUI + CLI)"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Displays active mode (PORTABLE / INSTALLED) and local paths
    Info,
    /// Manage demo data
    Demo {
        /// Seed database with realistic sample data
        #[arg(long)]
        seed: bool,
        /// Clear all tables from the database
        #[arg(long)]
        reset: bool,
    },
    /// Back up the SQLite database (.db) or export as JSON (--json)
    Backup {
        #[arg(short, long)]
        output: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Restore a full JSON backup
    Restore {
        #[arg(short, long)]
        input: PathBuf,
    },
    /// Tool 1: Trial Guard (subscriptions & free trials)
    Trials {
        #[command(subcommand)]
        action: TrialsCmd,
    },
    /// Tool 2: Zero-Fluff Recipe Extractor
    Recipe {
        #[command(subcommand)]
        action: RecipeCmd,
    },
    /// Tool 3: Bank Statement CSV Cleaner & Categorizer
    Bank {
        #[command(subcommand)]
        action: BankCmd,
    },
    /// Tool 4: AI Chat Vault (archives & FTS5 search)
    Vault {
        #[command(subcommand)]
        action: VaultCmd,
    },
    /// Tool 5: Any-Site Price Watcher
    Prices {
        #[command(subcommand)]
        action: PricesCmd,
    },
    /// Tool 6: Anti-Time-Blindness Planner
    Planner {
        #[command(subcommand)]
        action: PlannerCmd,
    },
    /// Tool 7: Home / Car / Gear Maintenance Logbook
    Maintenance {
        #[command(subcommand)]
        action: MaintenanceCmd,
    },
    /// Tool 8: CV Version & Job Application Tracker
    Jobs {
        #[command(subcommand)]
        action: JobsCmd,
    },
    /// Tool 9: Personal Mini-CRM & Social Memory
    Crm {
        #[command(subcommand)]
        action: CrmCmd,
    },
    /// Tool 10: Text Cleaner & Quick Utilities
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
        #[arg(long, default_value = "Home")]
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
        #[arg(long, default_value = "Applied")]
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
            println!("Active mode : {}", paths.mode.label());
            println!("SQLite DB   : {}", paths.db_path.display());
            println!("Config      : {}", paths.config_path.display());
            println!("Exports     : {}", paths.exports_dir.display());
            println!("Schema ver. : v{}", db.schema_version()?);
        }
        Commands::Demo { seed, reset } => {
            if reset {
                db.clear_all_data()?;
                println!("Database cleared successfully.");
            }
            if seed {
                backup::seed_demo_data(db)?;
                println!("Demo data seeded for all 10 tools.");
            }
            if !seed && !reset {
                println!("Use --seed to populate demo data or --reset to clear the database.");
            }
        }
        Commands::Backup { output, json } => {
            if json {
                backup::export_json_backup(db, &output)?;
                println!("JSON backup created: {}", output.display());
            } else {
                db.backup_to(&output)?;
                println!("SQLite backup created: {}", output.display());
            }
        }
        Commands::Restore { input } => {
            backup::import_json_backup(db, &input)?;
            println!("JSON backup restored from: {}", input.display());
        }
        Commands::Trials { action } => match action {
            TrialsCmd::List => {
                let items = trials::list_trials(db)?;
                let sum = trials::compute_summary(&items, Local::now().date_naive());
                println!(
                    "Active subscriptions: {} | Monthly: {:.2} | Yearly: {:.2} | Due <= 7d: {}",
                    sum.active_count, sum.monthly_total, sum.yearly_total, sum.expiring_soon_count
                );
                for t in items {
                    println!(
                        "- [{}] {} : {:.2} {} ({}) — due {}",
                        t.status, t.name, t.price, t.currency, t.billing_cycle, t.renewal_date
                    );
                }
            }
            TrialsCmd::Expiring { days } => {
                let items = trials::expiring_within_days(db, days)?;
                if items.is_empty() {
                    println!("No trials or subscriptions expiring within {days} days.");
                } else {
                    for (t, d) in items {
                        println!("- {} : D{:+} ({}) — {}", t.name, d, t.renewal_date, t.cancel_url);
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
                println!("Subscription/trial added (id={id}).");
            }
        },
        Commands::Recipe { action } => match action {
            RecipeCmd::List { ingredient } => {
                let recs = recipes::list_recipes(db, &ingredient)?;
                for r in recs {
                    println!("- [#{}] {} ({} ingredients, {} steps)", r.id, r.title, r.ingredients.len(), r.steps.len());
                }
            }
            RecipeCmd::Extract { url, save } => {
                let r = recipes::fetch_and_parse_recipe(&url)?;
                println!("{}", r.to_markdown());
                if save {
                    let id = recipes::save_recipe(db, &r)?;
                    println!("Recipe saved (id={id}).");
                }
            }
        },
        Commands::Bank { action } => match action {
            BankCmd::Import { file } => {
                let n = bank::import_csv_file(db, &file)?;
                println!("{n} transactions imported and categorized.");
            }
            BankCmd::Summary => {
                let txs = bank::list_transactions(db)?;
                for s in bank::category_summary(&txs) {
                    println!("- {:<22} : {:>9.2} € ({} ops, {:.1}%)", s.category, s.total, s.count, s.percentage);
                }
            }
            BankCmd::Export { output } => {
                let n = bank::export_cleaned_csv(db, &output)?;
                println!("{n} transactions exported to {}", output.display());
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
                println!("Conversation archived (id={id}).");
            }
            VaultCmd::ImportJson { file } => {
                let raw = std::fs::read_to_string(&file)
                    .with_context(|| format!("Failed to read file: {:?}", file))?;
                let n = vault::import_json_export(db, &raw)?;
                println!("{n} conversations imported into AI Chat Vault.");
            }
        },
        Commands::Prices { action } => match action {
            PricesCmd::List => {
                for p in prices::list_price_items(db)? {
                    let lp = p.last_price.map(|v| format!("{v:.2}")).unwrap_or_else(|| "—".into());
                    println!("- [#{}] {} : {} {} (target: {:.2} {})", p.id, p.name, lp, p.currency, p.target_price, p.currency);
                }
            }
            PricesCmd::Add { name, url, target_price, selector } => {
                let id = prices::create_price_item(db, &name, &url, &selector, target_price, "EUR")?;
                println!("Product added to price watcher (id={id}).");
            }
            PricesCmd::Check => {
                for p in prices::list_price_items(db)? {
                    match prices::fetch_price_from_url(&p.url, &p.css_selector) {
                        Ok(val) => {
                            let o = prices::record_price(db, p.id, val)?;
                            println!("✓ {} : {:.2} {}{}", o.item_name, o.new_price, p.currency, if o.hit_target { " [TARGET REACHED!]" } else { "" });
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
                println!("Task added (id={id}).");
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
                    println!("- [#{}] {} ({}) — total cost: {:.2} €", a.id, a.name, a.category, total);
                }
            }
            MaintenanceCmd::Upcoming { days } => {
                for u in maintenance::upcoming_maintenances(db, days)? {
                    println!("- {} : {} — due {} (D{:+})", u.asset_name, u.description, u.next_due_date, u.days_remaining);
                }
            }
            MaintenanceCmd::AddAsset { name, category } => {
                let id = maintenance::create_asset(db, &name, &category, "", "", None, "")?;
                println!("Asset added (id={id}).");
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
                    println!("- {} : {}/{} interviews ({:.1}%), {} offers", s.cv_version, s.interviews, s.total_sent, s.response_rate_pct, s.offers);
                }
            }
            JobsCmd::Add { company, role, cv_version, status } => {
                let id = jobs::create_application(db, &company, &role, "", &cv_version, "", &status, "")?;
                println!("Application saved (id={id}).");
            }
        },
        Commands::Crm { action } => match action {
            CrmCmd::List => {
                for c in crm::list_contacts(db)? {
                    println!("- [#{}] {} ({}) — follow-up: {}", c.id, c.name, c.context, c.next_followup);
                }
            }
            CrmCmd::Debts => {
                for d in crm::list_debts(db)? {
                    let dir = if d.direction == "owed_to_me" { "Owes me" } else { "I owe" };
                    println!("- [{}] {} ({}) : {}", if d.settled { "Settled" } else { "Open" }, d.contact_name, dir, d.item_or_amount);
                }
            }
            CrmCmd::Add { name, context, followup } => {
                let id = crm::create_contact(db, &name, &context, "", &followup, "")?;
                println!("Contact added (id={id}).");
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
