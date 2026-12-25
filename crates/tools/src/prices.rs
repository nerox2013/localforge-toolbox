use anyhow::{anyhow, Context, Result};
use chrono::Local;
use localforge_core::Database;
use regex::Regex;
use rusqlite::params;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PriceItem {
    pub id: i64,
    pub name: String,
    pub url: String,
    pub css_selector: String,
    pub target_price: f64,
    pub currency: String,
    pub last_price: Option<f64>,
    pub previous_price: Option<f64>,
    pub last_checked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricePoint {
    pub id: i64,
    pub item_id: i64,
    pub price: f64,
    pub checked_at: String,
}

#[derive(Debug, Clone)]
pub struct PriceCheckOutcome {
    pub item_id: i64,
    pub item_name: String,
    pub new_price: f64,
    pub previous_price: Option<f64>,
    pub hit_target: bool,
}

pub fn list_price_items(db: &Database) -> Result<Vec<PriceItem>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, name, url, css_selector, target_price, currency, last_price, previous_price, last_checked_at
         FROM price_items ORDER BY id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(PriceItem {
            id: r.get(0)?,
            name: r.get(1)?,
            url: r.get(2)?,
            css_selector: r.get(3)?,
            target_price: r.get(4)?,
            currency: r.get(5)?,
            last_price: r.get(6)?,
            previous_price: r.get(7)?,
            last_checked_at: r.get(8)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn create_price_item(
    db: &Database,
    name: &str,
    url: &str,
    css_selector: &str,
    target_price: f64,
    currency: &str,
) -> Result<i64> {
    db.conn().execute(
        "INSERT INTO price_items (name, url, css_selector, target_price, currency)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            name.trim(),
            url.trim(),
            css_selector.trim(),
            target_price,
            if currency.trim().is_empty() { "EUR" } else { currency.trim() }
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn delete_price_item(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM price_items WHERE id = ?1", [id])?;
    Ok(())
}

pub fn price_history(db: &Database, item_id: i64) -> Result<Vec<PricePoint>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, item_id, price, checked_at FROM price_history WHERE item_id = ?1 ORDER BY id DESC LIMIT 30",
    )?;
    let rows = stmt.query_map([item_id], |r| {
        Ok(PricePoint {
            id: r.get(0)?,
            item_id: r.get(1)?,
            price: r.get(2)?,
            checked_at: r.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn recent_price_drops(db: &Database) -> Result<Vec<PriceItem>> {
    let items = list_price_items(db)?;
    Ok(items
        .into_iter()
        .filter(|i| match (i.last_price, i.previous_price) {
            (Some(cur), Some(prev)) => cur < prev,
            (Some(cur), None) => i.target_price > 0.0 && cur <= i.target_price,
            _ => false,
        })
        .collect())
}

pub fn fetch_price_from_url(url: &str, css_selector: &str) -> Result<f64> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()?;
    let resp = client
        .get(url.trim())
        .send()
        .with_context(|| format!("Erreur réseau sur {url}"))?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "HTTP {} sur {url} (utilisez l'option « Coller HTML / prix » si le site bloque).",
            resp.status()
        ));
    }
    let html = resp.text()?;
    extract_price_from_html(&html, css_selector)
}

pub fn extract_price_from_html(html: &str, css_selector: &str) -> Result<f64> {
    let doc = Html::parse_document(html);

    if !css_selector.trim().is_empty() {
        let sel = Selector::parse(css_selector.trim())
            .map_err(|_| anyhow!("Sélecteur CSS invalide: {css_selector}"))?;
        for el in doc.select(&sel) {
            let text = el.text().collect::<String>();
            if let Some(p) = parse_price_number(&text) {
                return Ok(p);
            }
            if let Some(content) = el.value().attr("content") {
                if let Some(p) = parse_price_number(content) {
                    return Ok(p);
                }
            }
        }
        return Err(anyhow!(
            "Aucun prix trouvé pour le sélecteur CSS « {css_selector} »"
        ));
    }

    // 1. Meta tags standards (OpenGraph / Schema.org)
    for meta_sel in [
        r#"meta[property="product:price:amount"]"#,
        r#"meta[itemprop="price"]"#,
        r#"[itemprop="price"]"#,
    ] {
        if let Ok(sel) = Selector::parse(meta_sel) {
            for el in doc.select(&sel) {
                if let Some(c) = el.value().attr("content") {
                    if let Some(p) = parse_price_number(c) {
                        return Ok(p);
                    }
                }
                let txt = el.text().collect::<String>();
                if let Some(p) = parse_price_number(&txt) {
                    return Ok(p);
                }
            }
        }
    }

    // 2. Regex monétaire € / EUR / $
    let re = Regex::new(r"(?:€|\$|EUR|USD)\s*([0-9]{1,6}(?:[.,][0-9]{1,2})?)|([0-9]{1,6}(?:[.,][0-9]{1,2})?)\s*(?:€|\$|EUR|USD)")?;
    if let Some(caps) = re.captures(html) {
        let m = caps.get(1).or_else(|| caps.get(2));
        if let Some(num) = m {
            if let Some(p) = parse_price_number(num.as_str()) {
                return Ok(p);
            }
        }
    }

    Err(anyhow!(
        "Impossible de détecter un prix automatiquement. Spécifiez un sélecteur CSS ou collez le prix."
    ))
}

pub fn parse_price_number(text: &str) -> Option<f64> {
    let re = Regex::new(r"([0-9]+(?:[ \u{00A0}][0-9]{3})*(?:[.,][0-9]{1,2})?)").ok()?;
    let cap = re.captures(text)?;
    let normalized = cap
        .get(1)?
        .as_str()
        .replace([' ', '\u{00A0}'], "")
        .replace(',', ".");
    normalized.parse::<f64>().ok().filter(|v| *v > 0.0)
}

pub fn record_price(db: &Database, item_id: i64, new_price: f64) -> Result<PriceCheckOutcome> {
    let (name, prev_price, target_price): (String, Option<f64>, f64) = db.conn().query_row(
        "SELECT name, last_price, target_price FROM price_items WHERE id = ?1",
        [item_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;

    let now = Local::now().format("%Y-%m-%d %H:%M").to_string();
    db.conn().execute(
        "UPDATE price_items SET previous_price = last_price, last_price = ?1, last_checked_at = ?2 WHERE id = ?3",
        params![new_price, now, item_id],
    )?;
    db.conn().execute(
        "INSERT INTO price_history (item_id, price, checked_at) VALUES (?1, ?2, ?3)",
        params![item_id, new_price, now],
    )?;

    Ok(PriceCheckOutcome {
        item_id,
        item_name: name,
        new_price,
        previous_price: prev_price,
        hit_target: target_price > 0.0 && new_price <= target_price,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_price_with_selector_and_regex_and_tracks_drops() {
        let html = r#"<html><body><div class="price-box">149,90 €</div></body></html>"#;
        assert!((extract_price_from_html(html, ".price-box").expect("css") - 149.90).abs() < 0.01);
        assert!((extract_price_from_html(html, "").expect("auto") - 149.90).abs() < 0.01);

        let db = Database::open_in_memory().expect("db");
        let id = create_price_item(&db, "Casque Audio", "https://shop.example/c", ".price-box", 130.0, "EUR")
            .expect("create");
        let o1 = record_price(&db, id, 149.90).expect("rec 1");
        assert!(!o1.hit_target);
        let o2 = record_price(&db, id, 124.50).expect("rec 2");
        assert!(o2.hit_target);
        assert_eq!(o2.previous_price, Some(149.90));
        assert_eq!(price_history(&db, id).expect("hist").len(), 2);
        assert_eq!(recent_price_drops(&db).expect("drops").len(), 1);
    }
}
