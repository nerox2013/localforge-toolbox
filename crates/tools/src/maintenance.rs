use anyhow::Result;
use chrono::{Local, Months, NaiveDate};
use localforge_core::Database;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceAsset {
    pub id: i64,
    pub name: String,
    pub category: String,
    pub purchase_date: String,
    pub warranty_end: String,
    pub current_km: Option<i64>,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaintenanceLog {
    pub id: i64,
    pub asset_id: i64,
    pub log_date: String,
    pub cost: f64,
    pub description: String,
    pub interval_months: Option<i64>,
    pub interval_km: Option<i64>,
    pub km_at_service: Option<i64>,
    pub next_due_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpcomingMaintenance {
    pub asset_name: String,
    pub description: String,
    pub next_due_date: String,
    pub days_remaining: i64,
}

pub fn list_assets(db: &Database) -> Result<Vec<MaintenanceAsset>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, name, category, purchase_date, warranty_end, current_km, notes
         FROM maintenance_assets ORDER BY name ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(MaintenanceAsset {
            id: r.get(0)?,
            name: r.get(1)?,
            category: r.get(2)?,
            purchase_date: r.get(3)?,
            warranty_end: r.get(4)?,
            current_km: r.get(5)?,
            notes: r.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn create_asset(
    db: &Database,
    name: &str,
    category: &str,
    purchase_date: &str,
    warranty_end: &str,
    current_km: Option<i64>,
    notes: &str,
) -> Result<i64> {
    db.conn().execute(
        "INSERT INTO maintenance_assets (name, category, purchase_date, warranty_end, current_km, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            name.trim(),
            if category.trim().is_empty() { "Maison" } else { category.trim() },
            purchase_date.trim(),
            warranty_end.trim(),
            current_km,
            notes.trim()
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn delete_asset(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM maintenance_assets WHERE id = ?1", [id])?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn add_log(
    db: &Database,
    asset_id: i64,
    log_date: &str,
    cost: f64,
    description: &str,
    interval_months: Option<i64>,
    interval_km: Option<i64>,
    km_at_service: Option<i64>,
) -> Result<i64> {
    let next_due = compute_next_due_date(log_date, interval_months);
    db.conn().execute(
        "INSERT INTO maintenance_logs (asset_id, log_date, cost, description, interval_months, interval_km, km_at_service, next_due_date)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            asset_id,
            log_date.trim(),
            cost,
            description.trim(),
            interval_months,
            interval_km,
            km_at_service,
            next_due
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn list_logs_for_asset(db: &Database, asset_id: i64) -> Result<Vec<MaintenanceLog>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, asset_id, log_date, cost, description, interval_months, interval_km, km_at_service, next_due_date
         FROM maintenance_logs WHERE asset_id = ?1 ORDER BY log_date DESC, id DESC",
    )?;
    let rows = stmt.query_map([asset_id], |r| {
        Ok(MaintenanceLog {
            id: r.get(0)?,
            asset_id: r.get(1)?,
            log_date: r.get(2)?,
            cost: r.get(3)?,
            description: r.get(4)?,
            interval_months: r.get(5)?,
            interval_km: r.get(6)?,
            km_at_service: r.get(7)?,
            next_due_date: r.get(8)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn total_cost_for_asset(db: &Database, asset_id: i64) -> Result<f64> {
    let sum: f64 = db.conn().query_row(
        "SELECT COALESCE(SUM(cost), 0.0) FROM maintenance_logs WHERE asset_id = ?1",
        [asset_id],
        |r| r.get(0),
    )?;
    Ok(sum)
}

pub fn upcoming_maintenances(db: &Database, within_days: i64) -> Result<Vec<UpcomingMaintenance>> {
    let today = Local::now().date_naive();
    let mut stmt = db.conn().prepare(
        "SELECT a.name, l.description, l.next_due_date
         FROM maintenance_logs l
         JOIN maintenance_assets a ON a.id = l.asset_id
         WHERE l.next_due_date != ''
         ORDER BY l.next_due_date ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (asset_name, description, next_due_date) = row?;
        if let Ok(d) = NaiveDate::parse_from_str(&next_due_date, "%Y-%m-%d") {
            let rem = (d - today).num_days();
            if rem <= within_days {
                out.push(UpcomingMaintenance {
                    asset_name,
                    description,
                    next_due_date,
                    days_remaining: rem,
                });
            }
        }
    }
    Ok(out)
}

pub fn compute_next_due_date(log_date: &str, interval_months: Option<i64>) -> String {
    let Some(months) = interval_months.filter(|m| *m > 0) else {
        return String::new();
    };
    let Ok(d) = NaiveDate::parse_from_str(log_date.trim(), "%Y-%m-%d") else {
        return String::new();
    };
    d.checked_add_months(Months::new(months as u32))
        .map(|nd| nd.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_next_due_date_and_total_cost() {
        let db = Database::open_in_memory().expect("db");
        let asset_id = create_asset(
            &db,
            "Peugeot 308",
            "Voiture",
            "2022-03-10",
            "2027-03-10",
            Some(54_000),
            "Diesel",
        )
        .expect("asset");

        add_log(&db, asset_id, "2026-01-15", 189.50, "Vidange + filtres", Some(12), Some(15_000), Some(50_000))
            .expect("log 1");
        add_log(&db, asset_id, "2026-04-01", 65.00, "Essuie-glaces", None, None, Some(53_000))
            .expect("log 2");

        let logs = list_logs_for_asset(&db, asset_id).expect("logs");
        assert_eq!(logs.len(), 2);
        let vidange = logs.iter().find(|l| l.description.contains("Vidange")).expect("vidange");
        assert_eq!(vidange.next_due_date, "2027-01-15");

        let total = total_cost_for_asset(&db, asset_id).expect("cost");
        assert!((total - 254.50).abs() < 0.01);
    }
}
