//! The three tables of the data file and the backup file. Field names and order match the web
//! app's store.js, so a file written here is a valid web backup and the other way round.

use serde::{Deserialize, Deserializer, Serialize};

pub const VERSION: u32 = 2;
pub const MAX_COUNTDOWN_MINUTES: i64 = 720;
/// A task, a sub-task, a sub-sub-task.
pub const MAX_TASK_DEPTH: usize = 3;
pub const DEFAULT_COLOR: &str = "#4f8cff";
/// The categories a task can have, written exactly so in the data and in backups.
pub const CATEGORIES: [&str; 4] = ["urgent, important", "important, not urgent", "urgent, not important", "not urgent, not important"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub color: String,
    /// 0 or 1, as in the web app.
    #[serde(deserialize_with = "flag")]
    pub archived: u8,
    pub created: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub project_id: String,
    #[serde(default)]
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(deserialize_with = "flag")]
    pub completed: u8,
    pub created: i64,
    /// Minutes, 1 to 720, or none.
    #[serde(default)]
    pub estimate: Option<i64>,
    /// The day the task is planned for, "YYYY-MM-DD", or none.
    #[serde(default)]
    pub target_day: Option<String>,
    /// "YYYY-MM-DD", or none.
    #[serde(default)]
    pub deadline: Option<String>,
    /// One of `CATEGORIES`, or none.
    #[serde(default)]
    pub category: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Record {
    pub id: String,
    pub project_id: String,
    #[serde(default)]
    pub task_id: Option<String>,
    pub start: i64,
    #[serde(default)]
    pub end: Option<i64>,
    /// Set on a countdown: the moment it ends by itself.
    #[serde(default)]
    pub planned_end: Option<i64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Data {
    pub version: u32,
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub records: Vec<Record>,
}

impl Default for Data {
    fn default() -> Self {
        Data { version: VERSION, projects: vec![], tasks: vec![], records: vec![] }
    }
}

/// What export writes: the web app's backup format, version 2.
#[derive(Serialize, Clone, Debug)]
pub struct Backup<'a> {
    pub version: u32,
    pub exported: i64,
    pub projects: &'a [Project],
    pub tasks: &'a [Task],
    pub records: &'a [Record],
}

/// The web app writes 0 and 1; older copies or hand edits may hold true and false.
fn flag<'de, D: Deserializer<'de>>(d: D) -> Result<u8, D::Error> {
    let v = serde_json::Value::deserialize(d)?;
    Ok(if truthy(&v) { 1 } else { 0 })
}

/// JavaScript truthiness of a JSON value.
pub fn truthy(v: &serde_json::Value) -> bool {
    use serde_json::Value::*;
    match v {
        Null => false,
        Bool(b) => *b,
        Number(n) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(true),
        String(s) => !s.is_empty(),
        Array(_) | Object(_) => true,
    }
}
