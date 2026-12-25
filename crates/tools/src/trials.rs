use anyhow::Result;
use chrono::{Local, NaiveDate};
use localforge_core::Database;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Trial {
    pub id: i64,
    pub name: String,
    pub price: f64,
    pub currency: String,
    pub billing_cycle: String, // "monthly" | "yearly" | "trial"
    pub renewal_date: String,  // YYYY-MM-DD
    pub cancel_url: String,
    pub status: String,        // "active" | "cancelled"
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewTrial {
    pub name: String,
    pub price: f64,
    pub currency: String,
    pub billing_cycle: String,
    pub renewal_date: String,
    pub cancel_url: String,
    pub status: String,
    pub notes: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrialSummary {
    pub active_count: usize,
    pub monthly_total: f64,
    pub yearly_total: f64,
    pub expiring_soon_count: usize,
}

impl Trial {
    pub fn days_until_renewal(&self, today: NaiveDate) -> Option<i64> {
        NaiveDate::parse_from_str(&self.renewal_date, "%Y-%m-%d")
            .ok()
            .map(|d| (d - today).num_days())
    }

    pub fn monthly_equivalent(&self) -> f64 {
        if self.status != "active" {
            return 0.0;
        }
        match self.billing_cycle.as_str() {
            "yearly" => self.price / 12.0,
            "monthly" => self.price,
            _ => self.price,
        }
    }

    pub fn yearly_equivalent(&self) -> f64 {
        if self.status != "active" {
            return 0.0;
        }
        match self.billing_cycle.as_str() {
            "yearly" => self.price,
            "monthly" => self.price * 12.0,
            _ => self.price,
        }
    }
}

pub fn list_trials(db: &Database) -> Result<Vec<Trial>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, name, price, currency, billing_cycle, renewal_date, cancel_url, status, notes
         FROM trials
         ORDER BY CASE WHEN status = 'active' THEN 0 ELSE 1 END, renewal_date ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Trial {
            id: row.get(0)?,
            name: row.get(1)?,
            price: row.get(2)?,
            currency: row.get(3)?,
            billing_cycle: row.get(4)?,
            renewal_date: row.get(5)?,
            cancel_url: row.get(6)?,
            status: row.get(7)?,
            notes: row.get(8)?,
        })
    })?;
    let mut items = Vec::new();
    for r in rows {
        items.push(r?);
    }
    Ok(items)
}

pub fn create_trial(db: &Database, item: &NewTrial) -> Result<i64> {
    db.conn().execute(
        "INSERT INTO trials (name, price, currency, billing_cycle, renewal_date, cancel_url, status, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            item.name.trim(),
            item.price,
            if item.currency.trim().is_empty() { "EUR" } else { item.currency.trim() },
            item.billing_cycle,
            item.renewal_date.trim(),
            item.cancel_url.trim(),
            item.status,
            item.notes.trim(),
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn update_trial_status(db: &Database, id: i64, status: &str) -> Result<()> {
    db.conn()
        .execute("UPDATE trials SET status = ?1 WHERE id = ?2", params![status, id])?;
    Ok(())
}

pub fn delete_trial(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM trials WHERE id = ?1", [id])?;
    Ok(())
}

pub fn compute_summary(trials: &[Trial], today: NaiveDate) -> TrialSummary {
    let mut s = TrialSummary::default();
    for t in trials {
        if t.status == "active" {
            s.active_count += 1;
            s.monthly_total += t.monthly_equivalent();
            s.yearly_total += t.yearly_equivalent();
            if let Some(days) = t.days_until_renewal(today) {
                if (0..=7).contains(&days) {
                    s.expiring_soon_count += 1;
                }
            }
        }
    }
    s
}

pub fn expiring_within_days(db: &Database, days: i64) -> Result<Vec<(Trial, i64)>> {
    let today = Local::now().date_naive();
    let trials = list_trials(db)?;
    let mut urgent = Vec::new();
    for t in trials {
        if t.status == "active" {
            if let Some(d) = t.days_until_renewal(today) {
                if d <= days {
                    urgent.push((t, d));
                }
            }
        }
    }
    Ok(urgent)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trial_crud_and_cost_summary() {
        let db = Database::open_in_memory().expect("db");
        let today = NaiveDate::from_ymd_opt(2026, 5, 1).expect("date");

        let id1 = create_trial(
            &db,
            &NewTrial {
                name: "Cloud Pro".into(),
                price: 10.0,
                currency: "EUR".into(),
                billing_cycle: "monthly".into(),
                renewal_date: "2026-05-05".into(),
                cancel_url: "https://example.com/cancel".into(),
                status: "active".into(),
                notes: "".into(),
            },
        )
        .expect("create 1");

        let id2 = create_trial(
            &db,
            &NewTrial {
                name: "Suite Annuelle".into(),
                price: 120.0,
                currency: "EUR".into(),
                billing_cycle: "yearly".into(),
                renewal_date: "2026-12-01".into(),
                cancel_url: "".into(),
                status: "active".into(),
                notes: "".into(),
            },
        )
        .expect("create 2");

        let items = list_trials(&db).expect("list");
        assert_eq!(items.len(), 2);

        let sum = compute_summary(&items, today);
        assert_eq!(sum.active_count, 2);
        assert_eq!(sum.expiring_soon_count, 1);
        assert!((sum.monthly_total - 20.0).abs() < 0.01);
        assert!((sum.yearly_total - 240.0).abs() < 0.01);

        update_trial_status(&db, id1, "cancelled").expect("cancel");
        delete_trial(&db, id2).expect("delete");
        let after = list_trials(&db).expect("list after");
        assert_eq!(after.len(), 1);
        assert_eq!(after[0].status, "cancelled");
    }
}
