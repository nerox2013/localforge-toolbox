use anyhow::{anyhow, Context, Result};
use localforge_core::Database;
use regex::Regex;
use rusqlite::params;
use scraper::{Html, Selector};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    pub id: i64,
    pub title: String,
    pub source_url: String,
    pub prep_time: String,
    pub cook_time: String,
    pub servings: String,
    pub ingredients: Vec<String>,
    pub steps: Vec<String>,
}

impl Recipe {
    pub fn to_markdown(&self) -> String {
        let mut md = String::new();
        md.push_str(&format!("# {}\n\n", self.title));
        if !self.source_url.is_empty() {
            md.push_str(&format!("**Source :** {}\n", self.source_url));
        }
        if !self.prep_time.is_empty() {
            md.push_str(&format!("**Préparation :** {}\n", self.prep_time));
        }
        if !self.cook_time.is_empty() {
            md.push_str(&format!("**Cuisson :** {}\n", self.cook_time));
        }
        if !self.servings.is_empty() {
            md.push_str(&format!("**Portions :** {}\n", self.servings));
        }
        md.push_str("\n## Ingrédients\n\n");
        for ing in &self.ingredients {
            md.push_str(&format!("- {}\n", ing));
        }
        md.push_str("\n## Étapes\n\n");
        for (i, step) in self.steps.iter().enumerate() {
            md.push_str(&format!("{}. {}\n", i + 1, step));
        }
        md
    }
}

pub fn fetch_and_parse_recipe(url: &str) -> Result<Recipe> {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(15))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36")
        .build()?;

    let resp = client
        .get(url.trim())
        .send()
        .with_context(|| format!("Impossible de contacter l'URL: {url}"))?;
    if !resp.status().is_success() {
        return Err(anyhow!(
            "Le site a répondu HTTP {} (utilisez l'option « Coller le HTML / texte » si le site bloque les requêtes directes).",
            resp.status()
        ));
    }
    let html = resp.text().context("Lecture du corps HTML impossible")?;
    parse_recipe_from_input(&html, url.trim())
}

/// Parse soit du HTML (priorité JSON-LD `@type: Recipe`, puis sélecteurs HTML), soit du texte brut collé.
pub fn parse_recipe_from_input(input: &str, source_url: &str) -> Result<Recipe> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(anyhow!("Contenu vide : saisissez une URL ou collez le HTML/texte."));
    }

    if trimmed.contains('<') && trimmed.contains('>') {
        if let Some(r) = try_parse_json_ld(trimmed, source_url) {
            return Ok(r);
        }
        if let Some(r) = try_parse_html_fallback(trimmed, source_url) {
            return Ok(r);
        }
    }

    Ok(parse_plain_text_recipe(trimmed, source_url))
}

fn try_parse_json_ld(html: &str, source_url: &str) -> Option<Recipe> {
    let doc = Html::parse_document(html);
    let sel = Selector::parse(r#"script[type="application/ld+json"]"#).ok()?;

    for el in doc.select(&sel) {
        let raw = el.text().collect::<String>();
        let Ok(val) = serde_json::from_str::<Value>(raw.trim()) else {
            continue;
        };
        if let Some(recipe_obj) = find_recipe_node(&val) {
            let title = recipe_obj
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("Recette sans titre")
                .trim()
                .to_string();
            let prep_time = recipe_obj
                .get("prepTime")
                .and_then(|v| v.as_str())
                .map(format_iso_duration)
                .unwrap_or_default();
            let cook_time = recipe_obj
                .get("cookTime")
                .and_then(|v| v.as_str())
                .map(format_iso_duration)
                .unwrap_or_default();
            let servings = extract_string_or_first(recipe_obj.get("recipeYield"));
            let ingredients = extract_string_list(recipe_obj.get("recipeIngredient"));
            let steps = extract_instructions(recipe_obj.get("recipeInstructions"));

            if !ingredients.is_empty() || !steps.is_empty() {
                return Some(Recipe {
                    id: 0,
                    title,
                    source_url: source_url.to_string(),
                    prep_time,
                    cook_time,
                    servings,
                    ingredients,
                    steps,
                });
            }
        }
    }
    None
}

fn find_recipe_node(val: &Value) -> Option<&Value> {
    match val {
        Value::Object(map) => {
            if let Some(t) = map.get("@type") {
                let is_recipe = match t {
                    Value::String(s) => s.eq_ignore_ascii_case("Recipe"),
                    Value::Array(arr) => arr
                        .iter()
                        .any(|x| x.as_str().map(|s| s.eq_ignore_ascii_case("Recipe")).unwrap_or(false)),
                    _ => false,
                };
                if is_recipe {
                    return Some(val);
                }
            }
            if let Some(graph) = map.get("@graph") {
                if let Some(found) = find_recipe_node(graph) {
                    return Some(found);
                }
            }
            None
        }
        Value::Array(arr) => arr.iter().find_map(find_recipe_node),
        _ => None,
    }
}

fn extract_string_or_first(val: Option<&Value>) -> String {
    match val {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Array(arr)) => arr
            .first()
            .and_then(|v| v.as_str().map(|s| s.trim().to_string()))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

fn extract_string_list(val: Option<&Value>) -> Vec<String> {
    match val {
        Some(Value::Array(arr)) => arr
            .iter()
            .filter_map(|v| v.as_str())
            .map(clean_whitespace)
            .filter(|s| !s.is_empty())
            .collect(),
        Some(Value::String(s)) => s
            .lines()
            .map(clean_whitespace)
            .filter(|l| !l.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

fn extract_instructions(val: Option<&Value>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(v) = val else { return out };
    match v {
        Value::String(s) => {
            for line in s.lines() {
                let c = clean_whitespace(line);
                if !c.is_empty() {
                    out.push(c);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                match item {
                    Value::String(s) => {
                        let c = clean_whitespace(s);
                        if !c.is_empty() {
                            out.push(c);
                        }
                    }
                    Value::Object(obj) => {
                        if let Some(text) = obj.get("text").and_then(|t| t.as_str()) {
                            let c = clean_whitespace(text);
                            if !c.is_empty() {
                                out.push(c);
                            }
                        } else if let Some(sub) = obj.get("itemListElement") {
                            out.extend(extract_instructions(Some(sub)));
                        }
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    out
}

fn try_parse_html_fallback(html: &str, source_url: &str) -> Option<Recipe> {
    let doc = Html::parse_document(html);
    let title = select_first_text(&doc, "h1")
        .or_else(|| select_first_text(&doc, "title"))
        .unwrap_or_else(|| "Recette extraite".to_string());

    let ing_selectors = [
        "[itemprop='recipeIngredient']",
        ".ingredients li",
        ".recipe-ingredients li",
        "ul li",
    ];
    let mut ingredients = Vec::new();
    for s in ing_selectors {
        ingredients = select_all_text(&doc, s);
        if !ingredients.is_empty() {
            break;
        }
    }

    let step_selectors = [
        "[itemprop='recipeInstructions'] li",
        "[itemprop='recipeInstructions'] p",
        ".instructions li",
        ".recipe-steps li",
        "ol li",
    ];
    let mut steps = Vec::new();
    for s in step_selectors {
        steps = select_all_text(&doc, s);
        if !steps.is_empty() {
            break;
        }
    }

    if ingredients.is_empty() && steps.is_empty() {
        return None;
    }

    Some(Recipe {
        id: 0,
        title,
        source_url: source_url.to_string(),
        prep_time: String::new(),
        cook_time: String::new(),
        servings: String::new(),
        ingredients,
        steps,
    })
}

fn parse_plain_text_recipe(text: &str, source_url: &str) -> Recipe {
    let lines: Vec<String> = text
        .lines()
        .map(clean_whitespace)
        .filter(|l| !l.is_empty())
        .collect();
    let title = lines
        .first()
        .cloned()
        .unwrap_or_else(|| "Recette manuelle".to_string());

    let mut ingredients = Vec::new();
    let mut steps = Vec::new();
    let mut in_steps = false;

    for line in lines.iter().skip(1) {
        let lower = line.to_lowercase();
        if lower.contains("étape") || lower.contains("préparation") || lower.contains("instructions") {
            in_steps = true;
            continue;
        }
        if lower.contains("ingrédient") {
            in_steps = false;
            continue;
        }
        let cleaned = line
            .trim_start_matches(|c: char| c == '-' || c == '*' || c == '•' || c.is_ascii_digit() || c == '.')
            .trim()
            .to_string();
        if cleaned.is_empty() {
            continue;
        }
        if in_steps {
            steps.push(cleaned);
        } else {
            ingredients.push(cleaned);
        }
    }

    Recipe {
        id: 0,
        title,
        source_url: source_url.to_string(),
        prep_time: String::new(),
        cook_time: String::new(),
        servings: String::new(),
        ingredients,
        steps,
    }
}

fn select_first_text(doc: &Html, selector: &str) -> Option<String> {
    let sel = Selector::parse(selector).ok()?;
    let el = doc.select(&sel).next()?;
    let txt = clean_whitespace(&el.text().collect::<String>());
    if txt.is_empty() { None } else { Some(txt) }
}

fn select_all_text(doc: &Html, selector: &str) -> Vec<String> {
    let Ok(sel) = Selector::parse(selector) else {
        return Vec::new();
    };
    doc.select(&sel)
        .map(|el| clean_whitespace(&el.text().collect::<String>()))
        .filter(|s| !s.is_empty())
        .collect()
}

fn clean_whitespace(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn format_iso_duration(raw: &str) -> String {
    let Ok(re) = Regex::new(r"(?i)PT(?:(\d+)H)?(?:(\d+)M)?") else {
        return raw.to_string();
    };
    if let Some(caps) = re.captures(raw) {
        let h = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let m = caps.get(2).map(|m| m.as_str()).unwrap_or("");
        match (h.is_empty(), m.is_empty()) {
            (false, false) => format!("{h}h {m} min"),
            (false, true) => format!("{h}h"),
            (true, false) => format!("{m} min"),
            (true, true) => raw.to_string(),
        }
    } else {
        raw.to_string()
    }
}

pub fn save_recipe(db: &Database, r: &Recipe) -> Result<i64> {
    let ing_json = serde_json::to_string(&r.ingredients)?;
    let steps_json = serde_json::to_string(&r.steps)?;
    db.conn().execute(
        "INSERT INTO recipes (title, source_url, prep_time, cook_time, servings, ingredients_json, steps_json)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            r.title.trim(),
            r.source_url.trim(),
            r.prep_time.trim(),
            r.cook_time.trim(),
            r.servings.trim(),
            ing_json,
            steps_json
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn list_recipes(db: &Database, ingredient_filter: &str) -> Result<Vec<Recipe>> {
    let filter = ingredient_filter.trim().to_lowercase();
    let mut stmt = db.conn().prepare(
        "SELECT id, title, source_url, prep_time, cook_time, servings, ingredients_json, steps_json
         FROM recipes ORDER BY id DESC",
    )?;
    let rows = stmt.query_map([], |row| {
        let ing_json: String = row.get(6)?;
        let steps_json: String = row.get(7)?;
        Ok(Recipe {
            id: row.get(0)?,
            title: row.get(1)?,
            source_url: row.get(2)?,
            prep_time: row.get(3)?,
            cook_time: row.get(4)?,
            servings: row.get(5)?,
            ingredients: serde_json::from_str(&ing_json).unwrap_or_default(),
            steps: serde_json::from_str(&steps_json).unwrap_or_default(),
        })
    })?;

    let mut out = Vec::new();
    for r in rows {
        let rec = r?;
        if filter.is_empty()
            || rec.title.to_lowercase().contains(&filter)
            || rec
                .ingredients
                .iter()
                .any(|i| i.to_lowercase().contains(&filter))
        {
            out.push(rec);
        }
    }
    Ok(out)
}

pub fn delete_recipe(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM recipes WHERE id = ?1", [id])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_json_ld_recipe_and_persists() {
        let html = r#"
        <html><head>
        <script type="application/ld+json">
        {
          "@context": "https://schema.org",
          "@type": "Recipe",
          "name": "Quiche Lorraine Express",
          "prepTime": "PT15M",
          "cookTime": "PT35M",
          "recipeYield": "4 personnes",
          "recipeIngredient": ["1 pâte brisée", "200g lardons", "3 oeufs", "20cl crème"],
          "recipeInstructions": [
            {"@type": "HowToStep", "text": "Préchauffer le four à 180°C."},
            {"@type": "HowToStep", "text": "Battre les oeufs avec la crème et verser sur la pâte."}
          ]
        }
        </script></head><body>Blabla SEO inutile</body></html>"#;

        let parsed = parse_recipe_from_input(html, "https://cuisine.example/quiche").expect("parse");
        assert_eq!(parsed.title, "Quiche Lorraine Express");
        assert_eq!(parsed.prep_time, "15 min");
        assert_eq!(parsed.cook_time, "35 min");
        assert_eq!(parsed.ingredients.len(), 4);
        assert_eq!(parsed.steps.len(), 2);

        let md = parsed.to_markdown();
        assert!(md.contains("# Quiche Lorraine Express"));
        assert!(md.contains("- 200g lardons"));

        let db = Database::open_in_memory().expect("db");
        save_recipe(&db, &parsed).expect("save");
        let found = list_recipes(&db, "lardons").expect("search");
        assert_eq!(found.len(), 1);
        let empty = list_recipes(&db, "chocolat").expect("search empty");
        assert!(empty.is_empty());
    }
}
