use anyhow::Result;
use chrono::Local;
use localforge_core::Database;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JobApplication {
    pub id: i64,
    pub company: String,
    pub role: String,
    pub offer_url: String,
    pub cv_version: String,
    pub applied_date: String,
    pub status: String, // "Envoyé" | "Entretien" | "Refus" | "Offre"
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CvPerformance {
    pub cv_version: String,
    pub total_sent: usize,
    pub interviews: usize,
    pub offers: usize,
    pub response_rate_pct: f64,
}

pub fn list_applications(db: &Database) -> Result<Vec<JobApplication>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, company, role, offer_url, cv_version, applied_date, status, notes
         FROM job_applications ORDER BY applied_date DESC, id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(JobApplication {
            id: r.get(0)?,
            company: r.get(1)?,
            role: r.get(2)?,
            offer_url: r.get(3)?,
            cv_version: r.get(4)?,
            applied_date: r.get(5)?,
            status: r.get(6)?,
            notes: r.get(7)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

#[allow(clippy::too_many_arguments)]
pub fn create_application(
    db: &Database,
    company: &str,
    role: &str,
    offer_url: &str,
    cv_version: &str,
    applied_date: &str,
    status: &str,
    notes: &str,
) -> Result<i64> {
    let date = if applied_date.trim().is_empty() {
        Local::now().format("%Y-%m-%d").to_string()
    } else {
        applied_date.trim().to_string()
    };
    db.conn().execute(
        "INSERT INTO job_applications (company, role, offer_url, cv_version, applied_date, status, notes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            company.trim(),
            role.trim(),
            offer_url.trim(),
            cv_version.trim(),
            date,
            if status.trim().is_empty() { "Applied" } else { status.trim() },
            notes.trim()
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn update_application_status(db: &Database, id: i64, status: &str) -> Result<()> {
    db.conn().execute(
        "UPDATE job_applications SET status = ?1 WHERE id = ?2",
        params![status, id],
    )?;
    Ok(())
}

pub fn delete_application(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM job_applications WHERE id = ?1", [id])?;
    Ok(())
}

pub fn cv_conversion_stats(apps: &[JobApplication]) -> Vec<CvPerformance> {
    let mut map: BTreeMap<String, (usize, usize, usize)> = BTreeMap::new();
    for a in apps {
        let entry = map.entry(a.cv_version.clone()).or_insert((0, 0, 0));
        entry.0 += 1;
        if a.status == "Interview" || a.status == "Entretien" {
            entry.1 += 1;
        } else if a.status == "Offer" || a.status == "Offre" {
            entry.1 += 1;
            entry.2 += 1;
        }
    }
    let mut stats: Vec<CvPerformance> = map
        .into_iter()
        .map(|(cv_version, (total, interviews, offers))| CvPerformance {
            cv_version,
            total_sent: total,
            interviews,
            offers,
            response_rate_pct: if total > 0 {
                (interviews as f64 / total as f64) * 100.0
            } else {
                0.0
            },
        })
        .collect();
    stats.sort_by(|a, b| {
        b.response_rate_pct
            .partial_cmp(&a.response_rate_pct)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tracks_cv_conversion_rates() {
        let db = Database::open_in_memory().expect("db");
        create_application(&db, "Alpha", "Rust Dev", "", "CV_Rust_v2.pdf", "2026-04-01", "Interview", "").expect("1");
        create_application(&db, "Beta", "Backend", "", "CV_Rust_v2.pdf", "2026-04-02", "Applied", "").expect("2");
        create_application(&db, "Gamma", "Fullstack", "", "CV_Gen_v1.pdf", "2026-04-03", "Rejected", "").expect("3");

        let apps = list_applications(&db).expect("list");
        let stats = cv_conversion_stats(&apps);
        assert_eq!(stats.len(), 2);
        assert_eq!(stats[0].cv_version, "CV_Rust_v2.pdf");
        assert!((stats[0].response_rate_pct - 50.0).abs() < 0.01);
    }
}
