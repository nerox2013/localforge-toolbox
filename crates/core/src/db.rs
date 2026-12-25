use anyhow::{Context, Result};
use rusqlite::{Connection, OpenFlags};
use std::path::Path;

/// Gestionnaire de base de données SQLite embarquée (`rusqlite` bundled + WAL).
pub struct Database {
    conn: Connection,
}

struct Migration {
    version: i64,
    name: &'static str,
    sql: &'static str,
}

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "initial_schema_10_tools",
    sql: r#"
-- Outil 1 : Trial Guard (essais gratuits & abonnements)
CREATE TABLE IF NOT EXISTS trials (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    price REAL NOT NULL DEFAULT 0.0,
    currency TEXT NOT NULL DEFAULT 'EUR',
    billing_cycle TEXT NOT NULL DEFAULT 'monthly', -- 'monthly' | 'yearly' | 'trial'
    renewal_date TEXT NOT NULL,                    -- YYYY-MM-DD
    cancel_url TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active',         -- 'active' | 'cancelled'
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Outil 2 : Extracteur de Recettes « Zéro Blabla »
CREATE TABLE IF NOT EXISTS recipes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    source_url TEXT NOT NULL DEFAULT '',
    prep_time TEXT NOT NULL DEFAULT '',
    cook_time TEXT NOT NULL DEFAULT '',
    servings TEXT NOT NULL DEFAULT '',
    ingredients_json TEXT NOT NULL DEFAULT '[]',
    steps_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Outil 3 : Nettoyeur & Catégoriseur Bancaire (CSV)
CREATE TABLE IF NOT EXISTS bank_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    keyword TEXT NOT NULL,
    category TEXT NOT NULL,
    priority INTEGER NOT NULL DEFAULT 10
);

CREATE TABLE IF NOT EXISTS bank_transactions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    tx_date TEXT NOT NULL,
    label TEXT NOT NULL,
    amount REAL NOT NULL,
    category TEXT NOT NULL DEFAULT 'Autre',
    source_file TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Outil 4 : AI Chat Vault (Archiveur de conversations IA)
CREATE TABLE IF NOT EXISTS ai_chats (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    model TEXT NOT NULL DEFAULT 'Inconnu',
    tags TEXT NOT NULL DEFAULT '',
    chat_date TEXT NOT NULL,
    content TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE VIRTUAL TABLE IF NOT EXISTS ai_chats_fts USING fts5(
    title,
    model,
    tags,
    content,
    content='ai_chats',
    content_rowid='id'
);

CREATE TRIGGER IF NOT EXISTS ai_chats_ai AFTER INSERT ON ai_chats BEGIN
    INSERT INTO ai_chats_fts(rowid, title, model, tags, content)
    VALUES (new.id, new.title, new.model, new.tags, new.content);
END;

CREATE TRIGGER IF NOT EXISTS ai_chats_ad AFTER DELETE ON ai_chats BEGIN
    INSERT INTO ai_chats_fts(ai_chats_fts, rowid, title, model, tags, content)
    VALUES ('delete', old.id, old.title, old.model, old.tags, old.content);
END;

CREATE TRIGGER IF NOT EXISTS ai_chats_au AFTER UPDATE ON ai_chats BEGIN
    INSERT INTO ai_chats_fts(ai_chats_fts, rowid, title, model, tags, content)
    VALUES ('delete', old.id, old.title, old.model, old.tags, old.content);
    INSERT INTO ai_chats_fts(rowid, title, model, tags, content)
    VALUES (new.id, new.title, new.model, new.tags, new.content);
END;

-- Outil 5 : Any-Site Price Watcher
CREATE TABLE IF NOT EXISTS price_items (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    url TEXT NOT NULL,
    css_selector TEXT NOT NULL DEFAULT '',
    target_price REAL NOT NULL DEFAULT 0.0,
    currency TEXT NOT NULL DEFAULT 'EUR',
    last_price REAL,
    previous_price REAL,
    last_checked_at TEXT,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS price_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    item_id INTEGER NOT NULL,
    price REAL NOT NULL,
    checked_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY(item_id) REFERENCES price_items(id) ON DELETE CASCADE
);

-- Outil 6 : Planificateur « Anti-Cécité Temporelle »
CREATE TABLE IF NOT EXISTS planner_tasks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    estimated_minutes INTEGER NOT NULL DEFAULT 30,
    deadline TEXT NOT NULL DEFAULT '',
    depends_on_id INTEGER,
    status TEXT NOT NULL DEFAULT 'todo', -- 'todo' | 'in_progress' | 'done'
    priority INTEGER NOT NULL DEFAULT 2, -- 1=Haute, 2=Normale, 3=Basse
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY(depends_on_id) REFERENCES planner_tasks(id) ON DELETE SET NULL
);

-- Outil 7 : Carnet d'Entretien Maison / Voiture / Matériel
CREATE TABLE IF NOT EXISTS maintenance_assets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Maison',
    purchase_date TEXT NOT NULL DEFAULT '',
    warranty_end TEXT NOT NULL DEFAULT '',
    current_km INTEGER,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS maintenance_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    asset_id INTEGER NOT NULL,
    log_date TEXT NOT NULL,
    cost REAL NOT NULL DEFAULT 0.0,
    description TEXT NOT NULL,
    interval_months INTEGER,
    interval_km INTEGER,
    km_at_service INTEGER,
    next_due_date TEXT NOT NULL DEFAULT '',
    FOREIGN KEY(asset_id) REFERENCES maintenance_assets(id) ON DELETE CASCADE
);

-- Outil 8 : Tracker de Versions de CV & Candidatures
CREATE TABLE IF NOT EXISTS job_applications (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    company TEXT NOT NULL,
    role TEXT NOT NULL,
    offer_url TEXT NOT NULL DEFAULT '',
    cv_version TEXT NOT NULL,
    applied_date TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'Envoyé', -- 'Envoyé' | 'Entretien' | 'Refus' | 'Offre'
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- Outil 9 : Mini-CRM Perso & Mémoire Sociale
CREATE TABLE IF NOT EXISTS crm_contacts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    context TEXT NOT NULL DEFAULT '',
    last_interaction TEXT NOT NULL DEFAULT '',
    next_followup TEXT NOT NULL DEFAULT '',
    already_told_notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS crm_debts (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    contact_id INTEGER NOT NULL,
    direction TEXT NOT NULL DEFAULT 'owed_to_me', -- 'owed_to_me' | 'i_owe'
    item_or_amount TEXT NOT NULL,
    settled INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    FOREIGN KEY(contact_id) REFERENCES crm_contacts(id) ON DELETE CASCADE
);

-- Outil 10 : Historique rapide du Nettoyeur de Texte
CREATE TABLE IF NOT EXISTS text_snippets (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    label TEXT NOT NULL,
    content TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
"#,
}];

impl Database {
    /// Ouvre (ou crée) la base SQLite sur disque avec WAL et applique les migrations.
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE,
        )
        .with_context(|| format!("Ouverture de la base SQLite impossible: {:?}", path))?;

        let mut db = Self { conn };
        db.configure_pragmas(true)?;
        db.run_migrations()?;
        Ok(db)
    }

    /// Ouvre une base SQLite en mémoire (`:memory:`), utile pour les tests unitaires.
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()
            .context("Impossible d'ouvrir la base SQLite en mémoire")?;
        let mut db = Self { conn };
        db.configure_pragmas(false)?;
        db.run_migrations()?;
        Ok(db)
    }

    fn configure_pragmas(&self, enable_wal: bool) -> Result<()> {
        if enable_wal {
            self.conn.pragma_update(None, "journal_mode", "WAL")?;
        }
        self.conn.pragma_update(None, "foreign_keys", "ON")?;
        self.conn.pragma_update(None, "synchronous", "NORMAL")?;
        Ok(())
    }

    fn run_migrations(&mut self) -> Result<()> {
        self.conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                version INTEGER PRIMARY KEY,
                name TEXT NOT NULL,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            );",
        )?;

        for migration in MIGRATIONS {
            let applied: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM schema_migrations WHERE version = ?1",
                [migration.version],
                |row| row.get(0),
            )?;
            if applied == 0 {
                let tx = self.conn.transaction()?;
                tx.execute_batch(migration.sql).with_context(|| {
                    format!(
                        "Échec de la migration v{} ({})",
                        migration.version, migration.name
                    )
                })?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
                    (migration.version, migration.name),
                )?;
                tx.commit()?;
            }
        }
        Ok(())
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// Sauvegarde cohérente à chaud de la base SQLite vers un fichier cible via `VACUUM INTO`.
    pub fn backup_to(&self, dest: &Path) -> Result<()> {
        if dest.exists() {
            std::fs::remove_file(dest)
                .with_context(|| format!("Impossible de remplacer {:?}", dest))?;
        }
        let dest_str = dest
            .to_str()
            .context("Chemin de sauvegarde non-UTF8")?
            .replace('\'', "''");
        self.conn
            .execute_batch(&format!("VACUUM INTO '{}';", dest_str))
            .with_context(|| format!("Échec VACUUM INTO vers {:?}", dest))?;
        Ok(())
    }

    /// Vide toutes les tables applicatives (utile avant restauration JSON ou réinitialisation démo).
    pub fn clear_all_data(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute_batch(
            "DELETE FROM trials;
             DELETE FROM recipes;
             DELETE FROM bank_transactions;
             DELETE FROM bank_rules;
             DELETE FROM ai_chats;
             DELETE FROM price_history;
             DELETE FROM price_items;
             DELETE FROM planner_tasks;
             DELETE FROM maintenance_logs;
             DELETE FROM maintenance_assets;
             DELETE FROM job_applications;
             DELETE FROM crm_debts;
             DELETE FROM crm_contacts;
             DELETE FROM text_snippets;",
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Retourne la version actuelle du schéma appliqué.
    pub fn schema_version(&self) -> Result<i64> {
        let v: i64 = self.conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )?;
        Ok(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn migrations_create_all_tables_in_memory() {
        let db = Database::open_in_memory().expect("open in memory");
        assert_eq!(db.schema_version().expect("version"), 1);

        let expected_tables = [
            "trials",
            "recipes",
            "bank_rules",
            "bank_transactions",
            "ai_chats",
            "ai_chats_fts",
            "price_items",
            "price_history",
            "planner_tasks",
            "maintenance_assets",
            "maintenance_logs",
            "job_applications",
            "crm_contacts",
            "crm_debts",
            "text_snippets",
        ];

        for table in expected_tables {
            let count: i64 = db
                .conn()
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1",
                    [table],
                    |r| r.get(0),
                )
                .expect("query sqlite_master");
            assert_eq!(count, 1, "Table manquante: {table}");
        }
    }

    #[test]
    fn wal_and_backup_work_on_disk() {
        let dir = tempdir().expect("temp dir");
        let db_path = dir.path().join("test.db");
        let backup_path = dir.path().join("backup.db");

        let db = Database::open(&db_path).expect("open disk db");
        let mode: String = db
            .conn()
            .query_row("PRAGMA journal_mode;", [], |r| r.get(0))
            .expect("pragma");
        assert_eq!(mode.to_lowercase(), "wal");

        db.conn()
            .execute(
                "INSERT INTO trials (name, price, billing_cycle, renewal_date) VALUES ('Test', 9.99, 'monthly', '2027-01-01')",
                [],
            )
            .expect("insert");

        db.backup_to(&backup_path).expect("backup");
        let restored = Database::open(&backup_path).expect("open backup");
        let n: i64 = restored
            .conn()
            .query_row("SELECT COUNT(*) FROM trials", [], |r| r.get(0))
            .expect("count");
        assert_eq!(n, 1);
    }
}
