use anyhow::Result;
use localforge_core::Database;
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrmContact {
    pub id: i64,
    pub name: String,
    pub context: String,
    pub last_interaction: String,
    pub next_followup: String,
    pub already_told_notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrmDebt {
    pub id: i64,
    pub contact_id: i64,
    pub contact_name: String,
    pub direction: String, // "owed_to_me" | "i_owe"
    pub item_or_amount: String,
    pub settled: bool,
}

pub fn list_contacts(db: &Database) -> Result<Vec<CrmContact>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, name, context, last_interaction, next_followup, already_told_notes
         FROM crm_contacts ORDER BY CASE WHEN next_followup = '' THEN 1 ELSE 0 END, next_followup ASC, name ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CrmContact {
            id: r.get(0)?,
            name: r.get(1)?,
            context: r.get(2)?,
            last_interaction: r.get(3)?,
            next_followup: r.get(4)?,
            already_told_notes: r.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn create_contact(
    db: &Database,
    name: &str,
    context: &str,
    last_interaction: &str,
    next_followup: &str,
    already_told_notes: &str,
) -> Result<i64> {
    db.conn().execute(
        "INSERT INTO crm_contacts (name, context, last_interaction, next_followup, already_told_notes)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            name.trim(),
            context.trim(),
            last_interaction.trim(),
            next_followup.trim(),
            already_told_notes.trim()
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn update_contact_notes(
    db: &Database,
    id: i64,
    last_interaction: &str,
    next_followup: &str,
    already_told_notes: &str,
) -> Result<()> {
    db.conn().execute(
        "UPDATE crm_contacts SET last_interaction = ?1, next_followup = ?2, already_told_notes = ?3 WHERE id = ?4",
        params![last_interaction.trim(), next_followup.trim(), already_told_notes.trim(), id],
    )?;
    Ok(())
}

pub fn delete_contact(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM crm_contacts WHERE id = ?1", [id])?;
    Ok(())
}

pub fn list_debts(db: &Database) -> Result<Vec<CrmDebt>> {
    let mut stmt = db.conn().prepare(
        "SELECT d.id, d.contact_id, c.name, d.direction, d.item_or_amount, d.settled
         FROM crm_debts d
         JOIN crm_contacts c ON c.id = d.contact_id
         ORDER BY d.settled ASC, d.id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(CrmDebt {
            id: r.get(0)?,
            contact_id: r.get(1)?,
            contact_name: r.get(2)?,
            direction: r.get(3)?,
            item_or_amount: r.get(4)?,
            settled: r.get::<_, i64>(5)? != 0,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn add_debt(db: &Database, contact_id: i64, direction: &str, item_or_amount: &str) -> Result<i64> {
    db.conn().execute(
        "INSERT INTO crm_debts (contact_id, direction, item_or_amount, settled) VALUES (?1, ?2, ?3, 0)",
        params![contact_id, direction, item_or_amount.trim()],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn toggle_debt_settled(db: &Database, id: i64, settled: bool) -> Result<()> {
    db.conn().execute(
        "UPDATE crm_debts SET settled = ?1 WHERE id = ?2",
        params![if settled { 1 } else { 0 }, id],
    )?;
    Ok(())
}

pub fn delete_debt(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM crm_debts WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crm_contacts_and_debts_lifecycle() {
        let db = Database::open_in_memory().expect("db");
        let cid = create_contact(
            &db,
            "Camille",
            "Amie escalade",
            "2026-04-10",
            "2026-05-10",
            "Déjà parlé du voyage au Japon",
        )
        .expect("contact");

        let did = add_debt(&db, cid, "owed_to_me", "Perceuse Bosch").expect("debt");
        let debts = list_debts(&db).expect("list debts");
        assert_eq!(debts.len(), 1);
        assert!(!debts[0].settled);

        toggle_debt_settled(&db, did, true).expect("settle");
        let debts_after = list_debts(&db).expect("list after");
        assert!(debts_after[0].settled);
    }
}
