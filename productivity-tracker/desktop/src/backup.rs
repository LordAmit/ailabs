//! Reading the web app's backup files (version 1 and 2), merging them, and checking the result.
//! Mirrors normalizeImport, reId, mergeInto and settle in store.js.

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::model::*;
use crate::store::{fail, StoreError};

type R<T> = Result<T, StoreError>;

pub struct Tables {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub records: Vec<Record>,
}

fn import_fail<T>(msg: impl Into<String>) -> R<T> {
    fail(400, format!("import failed: {}", msg.into()))
}

/// A reference or id as a string: strings as they are, numbers in decimal (version 1 ids).
fn id_text(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// `x ?? null` for a reference.
fn opt_id(row: &Value, key: &str) -> Option<String> {
    row.get(key).and_then(id_text)
}

fn need(row: &Value, keys: &[&str]) -> R<()> {
    let obj = row.as_object().ok_or_else(|| StoreError::new(400, "import failed: a row is not an object"))?;
    for k in keys {
        if !obj.contains_key(*k) {
            return import_fail(format!("missing {k}"));
        }
    }
    Ok(())
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

fn time(row: &Value, key: &str) -> R<Option<i64>> {
    match row.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64() {
            Some(f) => Ok(Some(f.floor() as i64)),
            None => import_fail(format!("{key} must be a number of seconds")),
        },
    }
}

/// null or absent means none; anything else must be a whole number of minutes a countdown accepts.
pub fn as_estimate(v: Option<&Value>) -> R<Option<i64>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(v) => match v.as_f64() {
            Some(f) if f.fract() == 0.0 && (1.0..=MAX_COUNTDOWN_MINUTES as f64).contains(&f) => Ok(Some(f as i64)),
            _ => fail(400, format!("estimate must be a whole number of minutes, 1 to {MAX_COUNTDOWN_MINUTES}")),
        },
    }
}

/// A target day or deadline: null or absent means none; anything else must be a real calendar
/// date written "YYYY-MM-DD". `key` names the field in the error.
pub fn as_day(v: Option<&Value>, key: &str) -> R<Option<String>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if is_day(s) => Ok(Some(s.clone())),
        _ => fail(400, format!("{key} must be a date YYYY-MM-DD")),
    }
}

fn is_day(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
        && chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok()
}

/// A category: null or absent means none; anything else must be one of `CATEGORIES`.
pub fn as_category(v: Option<&Value>) -> R<Option<String>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if CATEGORIES.contains(&s.as_str()) => Ok(Some(s.clone())),
        _ => {
            let list: Vec<String> = CATEGORIES.iter().map(|c| format!("\"{c}\"")).collect();
            fail(400, format!("category must be one of {}", list.join(", ")))
        }
    }
}

/// Validate a backup and return clean tables with string ids. Version 1 gets fresh ids.
pub fn normalize_import(b: &Value, now: i64) -> R<Tables> {
    let version = b.get("version").and_then(Value::as_f64);
    if version != Some(1.0) && version != Some(2.0) {
        return import_fail("expected a version 1 or 2 backup");
    }
    let v1 = version == Some(1.0);
    let list = |k: &str| -> R<&Vec<Value>> {
        b.get(k).and_then(Value::as_array).ok_or_else(|| StoreError::new(400, format!("import failed: '{k}' list missing")))
    };
    let (ps, ts, rs) = (list("projects")?, list("tasks")?, list("records")?);

    // Ids are kept as written for now; version 1 rows get new ones below.
    let raw_id = |row: &Value| -> R<String> {
        match row.get("id") {
            Some(Value::String(s)) if !s.is_empty() => Ok(s.clone()),
            Some(v @ Value::Number(_)) if v1 => Ok(v.to_string()),
            Some(v) if v1 => Ok(text(v)),
            _ => import_fail("version 2 ids must be strings"),
        }
    };

    let mut projects = Vec::with_capacity(ps.len());
    for p in ps {
        need(p, &["id", "name"])?;
        let color = p.get("color").filter(|c| truthy(c)).map(text).unwrap_or_else(|| DEFAULT_COLOR.to_string());
        projects.push(Project {
            id: raw_id(p)?,
            name: text(&p["name"]),
            color,
            archived: p.get("archived").map(truthy).unwrap_or(false) as u8,
            created: time(p, "created")?.unwrap_or(now),
        });
    }
    let mut tasks = Vec::with_capacity(ts.len());
    for x in ts {
        need(x, &["id", "project_id", "name"])?;
        tasks.push(Task {
            id: raw_id(x)?,
            project_id: opt_id(x, "project_id").unwrap_or_default(),
            parent_id: opt_id(x, "parent_id"),
            name: text(&x["name"]),
            completed: x.get("completed").map(truthy).unwrap_or(false) as u8,
            created: time(x, "created")?.unwrap_or(now),
            estimate: as_estimate(x.get("estimate"))?,
            target_day: as_day(x.get("target_day"), "target_day")?,
            deadline: as_day(x.get("deadline"), "deadline")?,
            category: as_category(x.get("category"))?,
        });
    }
    let mut records = Vec::with_capacity(rs.len());
    for r in rs {
        need(r, &["id", "project_id", "start"])?;
        records.push(Record {
            id: raw_id(r)?,
            project_id: opt_id(r, "project_id").unwrap_or_default(),
            task_id: opt_id(r, "task_id"),
            start: time(r, "start")?.ok_or_else(|| StoreError::new(400, "import failed: start must be a number of seconds"))?,
            end: time(r, "end")?,
            planned_end: time(r, "planned_end")?,
        });
    }
    let t = Tables { projects, tasks, records };
    if v1 { re_id(t) } else { Ok(t) }
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Give every row a fresh UUID and rewrite the references. Used for version 1 data.
/// Version 1 had no sub-tasks, so parent links are dropped.
pub fn re_id(t: Tables) -> R<Tables> {
    let mut pm = HashMap::new();
    let mut tm = HashMap::new();
    let projects = t
        .projects
        .into_iter()
        .map(|p| {
            let id = new_id();
            pm.insert(p.id.clone(), id.clone());
            Project { id, ..p }
        })
        .collect();
    let mut tasks = Vec::new();
    for x in t.tasks {
        let project_id = pm.get(&x.project_id).cloned().ok_or_else(|| StoreError::new(400, "import failed: task references a missing project"))?;
        let id = new_id();
        tm.insert(x.id.clone(), id.clone());
        tasks.push(Task { id, project_id, parent_id: None, ..x });
    }
    let mut records = Vec::new();
    for r in t.records {
        let project_id = pm.get(&r.project_id).cloned().ok_or_else(|| StoreError::new(400, "import failed: record references a missing project"))?;
        let task_id = match &r.task_id {
            None => None,
            Some(tid) => Some(tm.get(tid).cloned().ok_or_else(|| StoreError::new(400, "import failed: record references a missing task"))?),
        };
        records.push(Record { id: new_id(), project_id, task_id, ..r });
    }
    Ok(Tables { projects, tasks, records })
}

/// Rows with a known id are replaced by the incoming version in place; new ids are added at the end.
fn merge_table<T: Clone>(target: &mut Vec<T>, incoming: Vec<T>, id: impl Fn(&T) -> &str) {
    let mut at: HashMap<String, usize> = target.iter().enumerate().map(|(i, x)| (id(x).to_string(), i)).collect();
    for row in incoming {
        match at.get(id(&row)) {
            Some(&i) => target[i] = row,
            None => {
                at.insert(id(&row).to_string(), target.len());
                target.push(row);
            }
        }
    }
}

pub fn merge_into(target: &mut Data, incoming: Tables) {
    merge_table(&mut target.projects, incoming.projects, |p| &p.id);
    merge_table(&mut target.tasks, incoming.tasks, |t| &t.id);
    merge_table(&mut target.records, incoming.records, |r| &r.id);
}

/// 1 for a top-level task. Fails on a missing parent, a parent in another project, or a chain
/// longer than MAX_TASK_DEPTH (which also catches a cycle).
pub fn task_depth(tasks: &[Task], t: &Task) -> R<usize> {
    let mut d = 1;
    let mut cur = t;
    while let Some(pid) = &cur.parent_id {
        cur = tasks.iter().find(|x| &x.id == pid).ok_or_else(|| StoreError::new(400, "parent task not found"))?;
        if cur.project_id != t.project_id {
            return fail(400, "parent task is in another project");
        }
        if d >= MAX_TASK_DEPTH {
            return fail(400, format!("tasks nest at most {MAX_TASK_DEPTH} levels"));
        }
        d += 1;
    }
    Ok(d)
}

/// After an import: every reference resolves, and at most one record is running.
pub fn settle(d: &mut Data) -> R<()> {
    let pids: HashSet<&str> = d.projects.iter().map(|p| p.id.as_str()).collect();
    let tids: HashSet<&str> = d.tasks.iter().map(|t| t.id.as_str()).collect();
    for t in &d.tasks {
        if !pids.contains(t.project_id.as_str()) {
            return import_fail("task references a missing project");
        }
    }
    for t in &d.tasks {
        task_depth(&d.tasks, t)?;
    }
    for r in &d.records {
        if !pids.contains(r.project_id.as_str()) {
            return import_fail("record references a missing project");
        }
        if let Some(tid) = &r.task_id {
            if !tids.contains(tid.as_str()) {
                return import_fail("record references a missing task");
            }
        }
    }
    let mut live: Vec<usize> = (0..d.records.len()).filter(|&i| d.records[i].end.is_none()).collect();
    live.sort_by(|&a, &b| d.records[b].start.cmp(&d.records[a].start));
    if let Some(&first) = live.first() {
        let keep_start = d.records[first].start;
        for &i in &live[1..] {
            let r = &mut d.records[i];
            r.end = Some(keep_start.max(r.start + 1));
        }
    }
    Ok(())
}
