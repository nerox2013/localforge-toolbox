use anyhow::{anyhow, Result};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use localforge_core::Database;
use rand::seq::SliceRandom;
use rand::Rng;
use regex::Regex;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TextSnippet {
    pub id: i64,
    pub label: String,
    pub content: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct TextStats {
    pub chars: usize,
    pub words: usize,
    pub lines: usize,
}

pub fn text_stats(input: &str) -> TextStats {
    TextStats {
        chars: input.chars().count(),
        words: input.split_whitespace().count(),
        lines: if input.is_empty() { 0 } else { input.lines().count() },
    }
}

/// Nettoie les sauts de ligne cassés issus d'un copier-coller PDF tout en préservant les paragraphes.
pub fn fix_pdf_line_breaks(input: &str) -> String {
    let normalized = input.replace("\r\n", "\n");
    let mut paragraphs = Vec::new();
    let mut current = String::new();

    for line in normalized.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if !current.is_empty() {
                paragraphs.push(current.trim().to_string());
                current.clear();
            }
        } else if current.ends_with('-') {
            current.pop();
            current.push_str(trimmed);
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(trimmed);
        }
    }
    if !current.is_empty() {
        paragraphs.push(current.trim().to_string());
    }
    paragraphs.join("\n\n")
}

/// Supprime les lignes en doublon en conservant l'ordre d'apparition.
pub fn deduplicate_lines(input: &str) -> String {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for line in input.lines() {
        if seen.insert(line.to_string()) {
            out.push(line);
        }
    }
    out.join("\n")
}

pub fn extract_emails(input: &str) -> Vec<String> {
    let Ok(re) = Regex::new(r"[a-zA-Z0-9._%+\-]+@[a-zA-Z0-9.\-]+\.[a-zA-Z]{2,}") else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for m in re.find_iter(input) {
        let s = m.as_str().to_string();
        if seen.insert(s.clone()) {
            out.push(s);
        }
    }
    out
}

pub fn extract_urls(input: &str) -> Vec<String> {
    let Ok(re) = Regex::new(r#"https?://[^\s<>"'\)\]]+"#) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for m in re.find_iter(input) {
        let s = m.as_str().trim_end_matches(['.', ',', ';']).to_string();
        if seen.insert(s.clone()) {
            out.push(s);
        }
    }
    out
}

pub fn encode_base64(input: &str) -> String {
    STANDARD.encode(input.as_bytes())
}

pub fn decode_base64(input: &str) -> Result<String> {
    let bytes = STANDARD
        .decode(input.trim())
        .map_err(|e| anyhow!("Base64 invalide: {e}"))?;
    String::from_utf8(bytes).map_err(|e| anyhow!("Données décodées non-UTF8: {e}"))
}

pub fn generate_password(length: usize, include_symbols: bool) -> String {
    const BASE: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789";
    const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+?";
    let mut pool = BASE.to_vec();
    if include_symbols {
        pool.extend_from_slice(SYMBOLS);
    }
    let mut rng = rand::thread_rng();
    let len = length.clamp(8, 128);
    (0..len)
        .map(|_| {
            let idx = rng.gen_range(0..pool.len());
            pool[idx] as char
        })
        .collect()
}

pub fn generate_passphrase(word_count: usize) -> String {
    const WORDS: &[&str] = &[
        "soleil", "riviere", "montagne", "foret", "etoile", "nuage", "pierre", "horloge",
        "lanterne", "boussole", "voyage", "horizon", "cascade", "jardin", "atelier", "carnet",
        "plume", "flamme", "cristal", "orage", "zephyr", "colline", "phare", "sentier",
        "velours", "marbre", "saphir", "ambre", "cobalt", "ivoire", "galet", "brise",
    ];
    let mut rng = rand::thread_rng();
    let count = word_count.clamp(3, 10);
    let mut chosen = Vec::with_capacity(count);
    for _ in 0..count {
        if let Some(w) = WORDS.choose(&mut rng) {
            chosen.push(*w);
        }
    }
    let num: u16 = rng.gen_range(10..999);
    format!("{}-{}", chosen.join("-"), num)
}

pub fn save_snippet(db: &Database, label: &str, content: &str) -> Result<i64> {
    db.conn().execute(
        "INSERT INTO text_snippets (label, content) VALUES (?1, ?2)",
        params![label.trim(), content],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn list_snippets(db: &Database) -> Result<Vec<TextSnippet>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, label, content, created_at FROM text_snippets ORDER BY id DESC LIMIT 30",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(TextSnippet {
            id: r.get(0)?,
            label: r.get(1)?,
            content: r.get(2)?,
            created_at: r.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn delete_snippet(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM text_snippets WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_utilities_and_snippet_persistence() {
        let broken = "Bonjour tout\nle monde !\n\nNouveau para-\ngraphe.";
        assert_eq!(fix_pdf_line_breaks(broken), "Bonjour tout le monde !\n\nNouveau paragraphe.");

        assert_eq!(deduplicate_lines("a\nb\na\nc"), "a\nb\nc");
        assert_eq!(
            extract_emails("Contact: alice@example.fr et bob@test.org"),
            vec!["alice@example.fr", "bob@test.org"]
        );
        assert_eq!(
            extract_urls("Voir https://rust-lang.org et http://example.com."),
            vec!["https://rust-lang.org", "http://example.com"]
        );

        let b64 = encode_base64("LocalForge");
        assert_eq!(decode_base64(&b64).expect("decode"), "LocalForge");
        assert_eq!(generate_password(20, true).len(), 20);
        assert!(generate_passphrase(4).contains('-'));

        let db = Database::open_in_memory().expect("db");
        save_snippet(&db, "Test", "Contenu").expect("save");
        assert_eq!(list_snippets(&db).expect("list").len(), 1);
    }
}
