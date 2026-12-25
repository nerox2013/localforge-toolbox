use anyhow::{anyhow, Result};
use chrono::Local;
use localforge_core::Database;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiChat {
    pub id: i64,
    pub title: String,
    pub model: String,
    pub tags: String,
    pub chat_date: String,
    pub content: String,
}

pub fn create_chat(
    db: &Database,
    title: &str,
    model: &str,
    tags: &str,
    chat_date: &str,
    content: &str,
) -> Result<i64> {
    let date = if chat_date.trim().is_empty() {
        Local::now().format("%Y-%m-%d").to_string()
    } else {
        chat_date.trim().to_string()
    };
    db.conn().execute(
        "INSERT INTO ai_chats (title, model, tags, chat_date, content)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            title.trim(),
            if model.trim().is_empty() { "Inconnu" } else { model.trim() },
            tags.trim(),
            date,
            content
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn list_or_search_chats(db: &Database, query: &str) -> Result<Vec<AiChat>> {
    let q = query.trim();
    if q.is_empty() {
        let mut stmt = db.conn().prepare(
            "SELECT id, title, model, tags, chat_date, content FROM ai_chats ORDER BY chat_date DESC, id DESC",
        )?;
        return Ok(collect_chats(&mut stmt, [])?);
    }

    // Recherche plein texte FTS5 (avec échappement des guillemets) et repli LIKE si la syntaxe FTS échoue
    let fts_query = q
        .split_whitespace()
        .map(|tok| format!("\"{}\"*", tok.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" ");

    let fts_res = db
        .conn()
        .prepare(
            "SELECT c.id, c.title, c.model, c.tags, c.chat_date, c.content
             FROM ai_chats c
             JOIN ai_chats_fts f ON c.id = f.rowid
             WHERE ai_chats_fts MATCH ?1
             ORDER BY rank",
        )
        .and_then(|mut stmt| collect_chats(&mut stmt, [fts_query.as_str()]));

    if let Ok(items) = fts_res {
        return Ok(items);
    }

    let like = format!("%{q}%");
    let mut stmt = db.conn().prepare(
        "SELECT id, title, model, tags, chat_date, content
         FROM ai_chats
         WHERE title LIKE ?1 OR model LIKE ?1 OR tags LIKE ?1 OR content LIKE ?1
         ORDER BY chat_date DESC, id DESC",
    )?;
    Ok(collect_chats(&mut stmt, [like.as_str()])?)
}

fn collect_chats<P: rusqlite::Params>(
    stmt: &mut rusqlite::Statement<'_>,
    params: P,
) -> Result<Vec<AiChat>, rusqlite::Error> {
    let rows = stmt.query_map(params, |r| {
        Ok(AiChat {
            id: r.get(0)?,
            title: r.get(1)?,
            model: r.get(2)?,
            tags: r.get(3)?,
            chat_date: r.get(4)?,
            content: r.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn delete_chat(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM ai_chats WHERE id = ?1", [id])?;
    Ok(())
}

/// Importe un export JSON ChatGPT (`conversations.json`), Claude (`chat_messages`), ou un tableau simple.
pub fn import_json_export(db: &Database, json_str: &str) -> Result<usize> {
    let val: Value = serde_json::from_str(json_str)
        .map_err(|e| anyhow!("JSON invalide pour l'import AI Chat Vault: {e}"))?;
    let arr = match val {
        Value::Array(a) => a,
        Value::Object(_) => vec![val],
        _ => return Err(anyhow!("Format JSON non reconnu")),
    };

    let today = Local::now().format("%Y-%m-%d").to_string();
    let mut imported = 0usize;

    for conv in arr {
        let title = conv
            .get("title")
            .or_else(|| conv.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("Conversation importée")
            .to_string();

        // Format ChatGPT (objet `mapping`)
        if let Some(mapping) = conv.get("mapping").and_then(|v| v.as_object()) {
            let mut parts = Vec::new();
            let mut model = "ChatGPT".to_string();
            for node in mapping.values() {
                if let Some(msg) = node.get("message") {
                    if let Some(m) = msg
                        .get("metadata")
                        .and_then(|md| md.get("model_slug"))
                        .and_then(|s| s.as_str())
                    {
                        model = m.to_string();
                    }
                    let role = msg
                        .get("author")
                        .and_then(|a| a.get("role"))
                        .and_then(|r| r.as_str())
                        .unwrap_or("unknown");
                    if let Some(cparts) = msg
                        .get("content")
                        .and_then(|c| c.get("parts"))
                        .and_then(|p| p.as_array())
                    {
                        let text: String = cparts
                            .iter()
                            .filter_map(|p| p.as_str())
                            .collect::<Vec<_>>()
                            .join("\n");
                        if !text.trim().is_empty() {
                            parts.push(format!("### {role}\n{text}"));
                        }
                    }
                }
            }
            if !parts.is_empty() {
                create_chat(db, &title, &model, "chatgpt,import", &today, &parts.join("\n\n"))?;
                imported += 1;
            }
            continue;
        }

        // Format Claude (`chat_messages`)
        if let Some(msgs) = conv.get("chat_messages").and_then(|v| v.as_array()) {
            let mut parts = Vec::new();
            for m in msgs {
                let sender = m.get("sender").and_then(|s| s.as_str()).unwrap_or("user");
                let text = m.get("text").and_then(|t| t.as_str()).unwrap_or("");
                if !text.trim().is_empty() {
                    parts.push(format!("### {sender}\n{text}"));
                }
            }
            if !parts.is_empty() {
                create_chat(db, &title, "Claude", "claude,import", &today, &parts.join("\n\n"))?;
                imported += 1;
            }
            continue;
        }

        // Format générique `{title, content, model?, tags?}`
        if let Some(content) = conv.get("content").and_then(|c| c.as_str()) {
            let model = conv.get("model").and_then(|m| m.as_str()).unwrap_or("IA");
            let tags = conv.get("tags").and_then(|t| t.as_str()).unwrap_or("import");
            create_chat(db, &title, model, tags, &today, content)?;
            imported += 1;
        }
    }

    if imported == 0 {
        return Err(anyhow!("Aucune conversation exploitable trouvée dans le JSON."));
    }
    Ok(imported)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts5_search_and_claude_json_import() {
        let db = Database::open_in_memory().expect("db");
        let claude_json = r#"[
          {
            "name": "Architecture Rust SQLite",
            "chat_messages": [
              {"sender": "human", "text": "Comment activer WAL dans rusqlite ?"},
              {"sender": "assistant", "text": "Utilise PRAGMA journal_mode = WAL."}
            ]
          }
        ]"#;

        let n = import_json_export(&db, claude_json).expect("import");
        assert_eq!(n, 1);

        let hits = list_or_search_chats(&db, "rusqlite").expect("fts search");
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].title, "Architecture Rust SQLite");

        let none = list_or_search_chats(&db, "inexistantxyz").expect("empty search");
        assert!(none.is_empty());
    }
}
