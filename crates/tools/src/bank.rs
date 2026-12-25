use anyhow::{anyhow, Context, Result};
use localforge_core::Database;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankRule {
    pub id: i64,
    pub keyword: String,
    pub category: String,
    pub priority: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankTransaction {
    pub id: i64,
    pub tx_date: String,
    pub label: String,
    pub amount: f64,
    pub category: String,
    pub source_file: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryStat {
    pub category: String,
    pub total: f64,
    pub count: usize,
    pub percentage: f64,
}

pub fn default_fr_rules() -> Vec<(&'static str, &'static str, i64)> {
    vec![
        ("SNCF", "Transport", 10),
        ("RATP", "Transport", 10),
        ("UBER", "Transport", 10),
        ("AUTOROUTE", "Transport", 10),
        ("TOTALENERGIES", "Transport", 10),
        ("CARREFOUR", "Alimentation", 10),
        ("LECLERC", "Alimentation", 10),
        ("AUCHAN", "Alimentation", 10),
        ("LIDL", "Alimentation", 10),
        ("MONOPRIX", "Alimentation", 10),
        ("BOULANGERIE", "Alimentation", 10),
        ("EDF", "Logement & Énergie", 10),
        ("ENGIE", "Logement & Énergie", 10),
        ("LOYER", "Logement & Énergie", 10),
        ("ORANGE", "Télécom & Abonnements", 10),
        ("FREE", "Télécom & Abonnements", 10),
        ("BOUYGUES", "Télécom & Abonnements", 10),
        ("SPOTIFY", "Télécom & Abonnements", 10),
        ("NETFLIX", "Télécom & Abonnements", 10),
        ("PHARMACIE", "Santé", 10),
        ("DOCTOLIB", "Santé", 10),
        ("AMAZON", "Achats", 10),
        ("FNAC", "Achats", 10),
        ("IMPOTS", "Impôts & Taxes", 10),
        ("DGFIP", "Impôts & Taxes", 10),
        ("SALAIRE", "Revenus", 5),
        ("VIREMENT RECU", "Revenus", 5),
    ]
}

pub fn ensure_default_rules(db: &Database) -> Result<()> {
    let count: i64 = db
        .conn()
        .query_row("SELECT COUNT(*) FROM bank_rules", [], |r| r.get(0))?;
    if count == 0 {
        for (kw, cat, prio) in default_fr_rules() {
            add_rule(db, kw, cat, prio)?;
        }
    }
    Ok(())
}

pub fn list_rules(db: &Database) -> Result<Vec<BankRule>> {
    let mut stmt = db
        .conn()
        .prepare("SELECT id, keyword, category, priority FROM bank_rules ORDER BY priority ASC, keyword ASC")?;
    let rows = stmt.query_map([], |r| {
        Ok(BankRule {
            id: r.get(0)?,
            keyword: r.get(1)?,
            category: r.get(2)?,
            priority: r.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn add_rule(db: &Database, keyword: &str, category: &str, priority: i64) -> Result<i64> {
    db.conn().execute(
        "INSERT INTO bank_rules (keyword, category, priority) VALUES (?1, ?2, ?3)",
        params![keyword.trim(), category.trim(), priority],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn delete_rule(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM bank_rules WHERE id = ?1", [id])?;
    Ok(())
}

pub fn categorize_label(label: &str, rules: &[BankRule]) -> String {
    let upper = label.to_uppercase();
    for rule in rules {
        if !rule.keyword.is_empty() && upper.contains(&rule.keyword.to_uppercase()) {
            return rule.category.clone();
        }
    }
    "Autre".to_string()
}

pub fn import_csv_file(db: &Database, path: &Path) -> Result<usize> {
    let bytes = std::fs::read(path)
        .with_context(|| format!("Lecture du fichier CSV impossible: {:?}", path))?;
    let source_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("import.csv");
    import_csv_bytes(db, &bytes, source_name)
}

/// Importe un relevé CSV bancaire FR/EU (UTF-8 ou Windows-1252, délimiteur auto `;`/`,`/`\t`, Montant unique ou Débit/Crédit).
pub fn import_csv_bytes(db: &Database, bytes: &[u8], source_name: &str) -> Result<usize> {
    ensure_default_rules(db)?;
    let rules = list_rules(db)?;

    let text = decode_text_auto(bytes);
    let delimiter = detect_delimiter(&text);

    let mut rdr = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .flexible(true)
        .from_reader(text.as_bytes());

    let headers: Vec<String> = rdr
        .headers()
        .context("Impossible de lire l'en-tête CSV")?
        .iter()
        .map(|h| h.trim().to_lowercase())
        .collect();

    let date_idx = find_col(&headers, &["date", "date op", "date valeur"]).unwrap_or(0);
    let label_idx = find_col(
        &headers,
        &["libell", "label", "description", "opération", "operation", "tiers", "motif"],
    )
    .unwrap_or(1.min(headers.len().saturating_sub(1)));
    let amount_idx = find_col(&headers, &["montant", "amount", "somme", "valeur"]);
    let debit_idx = find_col(&headers, &["débit", "debit"]);
    let credit_idx = find_col(&headers, &["crédit", "credit"]);

    let mut inserted = 0usize;
    for rec_res in rdr.records() {
        let Ok(rec) = rec_res else { continue };
        let tx_date = rec.get(date_idx).unwrap_or("").trim().to_string();
        let label = rec.get(label_idx).unwrap_or("").trim().to_string();
        if tx_date.is_empty() && label.is_empty() {
            continue;
        }

        let amount = if let Some(idx) = amount_idx {
            parse_eu_amount(rec.get(idx).unwrap_or(""))
        } else if debit_idx.is_some() || credit_idx.is_some() {
            let d = debit_idx
                .and_then(|i| rec.get(i))
                .and_then(parse_eu_amount)
                .unwrap_or(0.0);
            let c = credit_idx
                .and_then(|i| rec.get(i))
                .and_then(parse_eu_amount)
                .unwrap_or(0.0);
            let val = if d > 0.0 { -d } else { d } + c.abs();
            Some(val)
        } else {
            rec.get(2).and_then(parse_eu_amount)
        };

        let Some(amount) = amount else { continue };
        let category = categorize_label(&label, &rules);

        db.conn().execute(
            "INSERT INTO bank_transactions (tx_date, label, amount, category, source_file)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![tx_date, label, amount, category, source_name],
        )?;
        inserted += 1;
    }

    if inserted == 0 {
        return Err(anyhow!(
            "Aucune transaction valide détectée dans le CSV (vérifiez les colonnes Date/Libellé/Montant)."
        ));
    }

    Ok(inserted)
}

pub fn recategorize_all(db: &Database) -> Result<usize> {
    let rules = list_rules(db)?;
    let txs = list_transactions(db)?;
    let mut updated = 0;
    for tx in txs {
        let new_cat = categorize_label(&tx.label, &rules);
        if new_cat != tx.category {
            db.conn().execute(
                "UPDATE bank_transactions SET category = ?1 WHERE id = ?2",
                params![new_cat, tx.id],
            )?;
            updated += 1;
        }
    }
    Ok(updated)
}

pub fn list_transactions(db: &Database) -> Result<Vec<BankTransaction>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, tx_date, label, amount, category, source_file
         FROM bank_transactions ORDER BY tx_date DESC, id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(BankTransaction {
            id: r.get(0)?,
            tx_date: r.get(1)?,
            label: r.get(2)?,
            amount: r.get(3)?,
            category: r.get(4)?,
            source_file: r.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn clear_transactions(db: &Database) -> Result<()> {
    db.conn().execute("DELETE FROM bank_transactions", [])?;
    Ok(())
}

pub fn category_summary(txs: &[BankTransaction]) -> Vec<CategoryStat> {
    let mut map: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    let mut abs_total = 0.0;
    for tx in txs {
        let entry = map.entry(tx.category.clone()).or_insert((0.0, 0));
        entry.0 += tx.amount;
        entry.1 += 1;
        abs_total += tx.amount.abs();
    }
    let mut stats: Vec<CategoryStat> = map
        .into_iter()
        .map(|(category, (total, count))| CategoryStat {
            category,
            total,
            count,
            percentage: if abs_total > 0.0 {
                (total.abs() / abs_total) * 100.0
            } else {
                0.0
            },
        })
        .collect();
    stats.sort_by(|a, b| b.total.abs().partial_cmp(&a.total.abs()).unwrap_or(std::cmp::Ordering::Equal));
    stats
}

pub fn export_cleaned_csv(db: &Database, dest: &Path) -> Result<usize> {
    let txs = list_transactions(db)?;
    let mut wtr = csv::WriterBuilder::new().delimiter(b';').from_path(dest)?;
    wtr.write_record(["Date", "Libellé", "Montant", "Catégorie", "Source"])?;
    for tx in &txs {
        wtr.write_record([
            tx.tx_date.as_str(),
            tx.label.as_str(),
            &format!("{:.2}", tx.amount).replace('.', ","),
            tx.category.as_str(),
            tx.source_file.as_str(),
        ])?;
    }
    wtr.flush()?;
    Ok(txs.len())
}

fn decode_text_auto(bytes: &[u8]) -> String {
    let stripped = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    if let Ok(s) = std::str::from_utf8(stripped) {
        return s.to_string();
    }
    let (cow, _, _) = encoding_rs::WINDOWS_1252.decode(stripped);
    cow.into_owned()
}

fn detect_delimiter(text: &str) -> u8 {
    let first_line = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let semi = first_line.matches(';').count();
    let comma = first_line.matches(',').count();
    let tab = first_line.matches('\t').count();
    if semi >= comma && semi >= tab && semi > 0 {
        b';'
    } else if tab > comma {
        b'\t'
    } else {
        b','
    }
}

fn find_col(headers: &[String], patterns: &[&str]) -> Option<usize> {
    headers
        .iter()
        .position(|h| patterns.iter().any(|p| h.contains(p)))
}

fn parse_eu_amount(raw: &str) -> Option<f64> {
    let cleaned = raw
        .trim()
        .replace(['€', '$', '£', ' ', '\u{00A0}', '\u{202F}'], "")
        .replace(',', ".");
    if cleaned.is_empty() {
        return None;
    }
    if cleaned.starts_with('(') && cleaned.ends_with(')') {
        let inner = &cleaned[1..cleaned.len() - 1];
        return inner.parse::<f64>().ok().map(|v| -v.abs());
    }
    cleaned.parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_french_semicolon_csv_and_categorizes() {
        let db = Database::open_in_memory().expect("db");
        let csv_data = "Date;Libellé;Débit;Crédit\n2026-04-01;CB SNCF VOYAGEURS;45,90;\n2026-04-02;CARREFOUR MARKET;62,30;\n2026-04-05;VIREMENT SALAIRE ACME;;2800,00\n";

        let count = import_csv_bytes(&db, csv_data.as_bytes(), "releve_avril.csv").expect("import");
        assert_eq!(count, 3);

        let txs = list_transactions(&db).expect("list");
        assert_eq!(txs.len(), 3);
        let sncf = txs.iter().find(|t| t.label.contains("SNCF")).expect("sncf");
        assert_eq!(sncf.category, "Transport");
        assert!((sncf.amount + 45.90).abs() < 0.01);

        let stats = category_summary(&txs);
        assert!(stats.iter().any(|s| s.category == "Transport"));
        assert!(stats.iter().any(|s| s.category == "Revenus"));
    }
}
