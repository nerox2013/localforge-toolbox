use anyhow::Result;
use chrono::{Duration, Local, NaiveTime};
use localforge_core::Database;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlannerTask {
    pub id: i64,
    pub title: String,
    pub estimated_minutes: i64,
    pub deadline: String,
    pub depends_on_id: Option<i64>,
    pub status: String, // "todo" | "in_progress" | "done"
    pub priority: i64,  // 1=Haute, 2=Normale, 3=Basse
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleBlock {
    pub task_id: Option<i64>,
    pub label: String,
    pub start_time: String,
    pub end_time: String,
    pub minutes: i64,
    pub is_buffer: bool,
}

pub fn list_tasks(db: &Database) -> Result<Vec<PlannerTask>> {
    let mut stmt = db.conn().prepare(
        "SELECT id, title, estimated_minutes, deadline, depends_on_id, status, priority
         FROM planner_tasks
         ORDER BY CASE WHEN status = 'done' THEN 1 ELSE 0 END, priority ASC, deadline ASC, id ASC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(PlannerTask {
            id: r.get(0)?,
            title: r.get(1)?,
            estimated_minutes: r.get(2)?,
            deadline: r.get(3)?,
            depends_on_id: r.get(4)?,
            status: r.get(5)?,
            priority: r.get(6)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn create_task(
    db: &Database,
    title: &str,
    estimated_minutes: i64,
    deadline: &str,
    depends_on_id: Option<i64>,
    priority: i64,
) -> Result<i64> {
    db.conn().execute(
        "INSERT INTO planner_tasks (title, estimated_minutes, deadline, depends_on_id, status, priority)
         VALUES (?1, ?2, ?3, ?4, 'todo', ?5)",
        params![
            title.trim(),
            estimated_minutes.max(5),
            deadline.trim(),
            depends_on_id,
            priority.clamp(1, 3)
        ],
    )?;
    Ok(db.conn().last_insert_rowid())
}

pub fn set_task_status(db: &Database, id: i64, status: &str) -> Result<()> {
    db.conn()
        .execute("UPDATE planner_tasks SET status = ?1 WHERE id = ?2", params![status, id])?;
    Ok(())
}

pub fn delete_task(db: &Database, id: i64) -> Result<()> {
    db.conn().execute("DELETE FROM planner_tasks WHERE id = ?1", [id])?;
    Ok(())
}

/// Génère un planning journalier TDAH-friendly respectant les dépendances et insérant un tampon incompressible (ex: 20 %).
pub fn build_daily_schedule(
    tasks: &[PlannerTask],
    start_hour: u32,
    start_min: u32,
    buffer_percent: u8,
) -> Vec<ScheduleBlock> {
    let pending: Vec<&PlannerTask> = tasks.iter().filter(|t| t.status != "done").collect();
    let ordered = topological_sort(&pending);

    let mut blocks = Vec::new();
    let mut cursor = NaiveTime::from_hms_opt(start_hour.min(23), start_min.min(59), 0)
        .unwrap_or_else(|| Local::now().time());

    let buf_ratio = (buffer_percent.clamp(5, 50) as f64) / 100.0;

    for task in ordered {
        let mins = task.estimated_minutes.max(5);
        let end = cursor + Duration::minutes(mins);
        blocks.push(ScheduleBlock {
            task_id: Some(task.id),
            label: task.title.clone(),
            start_time: cursor.format("%H:%M").to_string(),
            end_time: end.format("%H:%M").to_string(),
            minutes: mins,
            is_buffer: false,
        });
        cursor = end;

        // Tampon incompressible proportionnel (au moins 5 minutes)
        let buffer_mins = ((mins as f64) * buf_ratio).ceil().max(5.0) as i64;
        let buf_end = cursor + Duration::minutes(buffer_mins);
        blocks.push(ScheduleBlock {
            task_id: None,
            label: format!("Tampon anti-imprévus (+{}%)", buffer_percent.clamp(5, 50)),
            start_time: cursor.format("%H:%M").to_string(),
            end_time: buf_end.format("%H:%M").to_string(),
            minutes: buffer_mins,
            is_buffer: true,
        });
        cursor = buf_end;
    }

    blocks
}

fn topological_sort<'a>(tasks: &[&'a PlannerTask]) -> Vec<&'a PlannerTask> {
    let mut result = Vec::with_capacity(tasks.len());
    let mut placed: HashSet<i64> = HashSet::new();
    let mut remaining: Vec<&PlannerTask> = tasks.to_vec();

    let mut progress = true;
    while !remaining.is_empty() && progress {
        progress = false;
        let mut next_remaining = Vec::new();
        for t in remaining {
            let dep_satisfied = match t.depends_on_id {
                None => true,
                Some(dep_id) => {
                    placed.contains(&dep_id) || !tasks.iter().any(|other| other.id == dep_id)
                }
            };
            if dep_satisfied {
                placed.insert(t.id);
                result.push(t);
                progress = true;
            } else {
                next_remaining.push(t);
            }
        }
        remaining = next_remaining;
    }
    // En cas de cycle de dépendance, ajoute le reste sans bloquer
    result.extend(remaining);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_respects_dependencies_and_adds_buffer() {
        let db = Database::open_in_memory().expect("db");
        let id1 = create_task(&db, "Préparer dossier", 30, "2026-05-01", None, 1).expect("t1");
        let id2 = create_task(&db, "Envoyer dossier", 15, "2026-05-01", Some(id1), 1).expect("t2");
        let tasks = list_tasks(&db).expect("list");
        let schedule = build_daily_schedule(&tasks, 9, 0, 20);

        assert_eq!(schedule.len(), 4); // 2 tâches + 2 tampons
        assert_eq!(schedule[0].task_id, Some(id1));
        assert_eq!(schedule[0].start_time, "09:00");
        assert_eq!(schedule[0].end_time, "09:30");
        assert!(schedule[1].is_buffer);
        assert_eq!(schedule[1].minutes, 6); // 20% de 30 min = 6 min
        assert_eq!(schedule[2].task_id, Some(id2));
        assert_eq!(schedule[2].start_time, "09:36");
    }
}
