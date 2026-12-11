//! The data store: the same operations and rules as the web app's store.js, kept in one JSON file
//! instead of localStorage. The window and the MCP server can run at the same time on the same
//! file; each re-reads the file when the other has written to it, as two browser tabs do.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;
use serde_json::Value;

use crate::backup::{self, as_category, as_day, as_estimate, new_id, task_depth};
use crate::model::*;
use crate::timeutil::now;

#[derive(Debug, Clone)]
pub struct StoreError {
    /// The status the web app's routes use: 400 bad input, 404 not found.
    pub status: u16,
    pub message: String,
}

impl StoreError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        StoreError { status, message: message.into() }
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

pub fn fail<T>(status: u16, message: impl Into<String>) -> Result<T, StoreError> {
    Err(StoreError::new(status, message))
}

pub type R<T> = Result<T, StoreError>;

#[derive(Serialize, Clone, Debug)]
pub struct State {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub running: Option<Record>,
    pub now: i64,
}

/// Changes to a record. `None` leaves a field as it is; `Some(None)` clears it.
#[derive(Default, Clone, Debug)]
pub struct RecordPatch {
    pub project_id: Option<String>,
    pub task_id: Option<Option<String>>,
    pub start: Option<i64>,
    pub end: Option<Option<i64>>,
    pub planned_end: Option<Option<i64>>,
}

/// A task's target day, deadline and category. `None` leaves a field as it is (on create: none);
/// `Some(None)` clears it.
#[derive(Default, Clone, Debug)]
pub struct TaskPlan {
    pub target_day: Option<Option<String>>,
    pub deadline: Option<Option<String>>,
    pub category: Option<Option<String>>,
}

impl TaskPlan {
    /// Every given value checked before anything is written; the result has the same structure.
    fn checked(&self) -> R<TaskPlan> {
        let text = |v: &Option<String>| v.clone().map(Value::String);
        Ok(TaskPlan {
            target_day: self.target_day.as_ref().map(|v| as_day(text(v).as_ref(), "target_day")).transpose()?,
            deadline: self.deadline.as_ref().map(|v| as_day(text(v).as_ref(), "deadline")).transpose()?,
            category: self.category.as_ref().map(|v| as_category(text(v).as_ref())).transpose()?,
        })
    }
}

pub struct Store {
    path: PathBuf,
    data: Data,
    /// The file text `data` was read from or last written as.
    loaded: Option<String>,
    /// Modification time and length of the file when last read or written; a cheap change check.
    stamp: Option<(SystemTime, u64)>,
    /// Set when the file could not be read and was set aside.
    pub warning: Option<String>,
}

pub fn running(d: &Data) -> Option<&Record> {
    d.records.iter().filter(|r| r.end.is_none()).max_by_key(|r| r.start)
}

fn by_project(a: &Project, b: &Project) -> std::cmp::Ordering {
    a.archived.cmp(&b.archived).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
}

fn by_task(a: &Task, b: &Task) -> std::cmp::Ordering {
    a.completed.cmp(&b.completed).then_with(|| b.created.cmp(&a.created))
}

/// The task and everything nested under it.
pub fn subtree(tasks: &[Task], id: &str) -> Vec<String> {
    let mut ids = vec![id.to_string()];
    let mut grew = true;
    while grew {
        grew = false;
        for t in tasks {
            if let Some(p) = &t.parent_id {
                if ids.contains(p) && !ids.contains(&t.id) {
                    ids.push(t.id.clone());
                    grew = true;
                }
            }
        }
    }
    ids
}

fn check_project_task(d: &Data, pid: &str, tid: Option<&str>) -> R<()> {
    if !d.projects.iter().any(|p| p.id == pid) {
        return fail(404, "project not found");
    }
    if let Some(tid) = tid {
        if !d.tasks.iter().any(|t| t.id == tid && t.project_id == pid) {
            return fail(400, "task does not belong to project");
        }
    }
    Ok(())
}

fn end_running(d: &mut Data, t: i64) {
    for r in d.records.iter_mut().filter(|r| r.end.is_none()) {
        r.end = Some(t);
    }
}

/// A countdown ends at its planned end even if nobody was watching. Runs before every operation.
fn close_expired(d: &mut Data, t: i64) {
    for r in d.records.iter_mut() {
        if let (None, Some(pe)) = (r.end, r.planned_end) {
            if pe <= t {
                r.end = Some(pe);
            }
        }
    }
}

/// Reads a stored file: version 2 as is, anything older gets fresh ids (as the web app's load()).
fn parse_stored(text: &str) -> Result<Data, String> {
    if text.trim().is_empty() {
        return Ok(Data::default());
    }
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if v.is_null() {
        return Ok(Data::default());
    }
    if v.get("version").and_then(Value::as_f64) == Some(2.0) {
        if let Ok(d) = serde_json::from_value::<Data>(v.clone()) {
            return Ok(d);
        }
    }
    let mut v1 = v.clone();
    if v.get("version").and_then(Value::as_f64) != Some(2.0) {
        v1["version"] = Value::from(1);
    }
    for k in ["projects", "tasks", "records"] {
        if v1.get(k).is_none() {
            v1[k] = Value::Array(vec![]);
        }
    }
    let t = backup::normalize_import(&v1, now()).map_err(|e| e.message)?;
    Ok(Data { version: VERSION, projects: t.projects, tasks: t.tasks, records: t.records })
}

impl Store {
    pub fn open(path: PathBuf) -> Store {
        if let Some(dir) = path.parent() {
            let _ = fs::create_dir_all(dir);
        }
        let mut s = Store { path, data: Data::default(), loaded: None, stamp: None, warning: None };
        s.load();
        s
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn file_stamp(&self) -> Option<(SystemTime, u64)> {
        fs::metadata(&self.path).ok().map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()))
    }

    /// Re-read the file when another process has written to it since this one last read or wrote.
    /// Returns true when the data changed.
    fn load(&mut self) -> bool {
        let stamp = self.file_stamp();
        if stamp.is_some() && stamp == self.stamp {
            return false;
        }
        let raw = fs::read_to_string(&self.path).ok();
        self.stamp = stamp;
        if raw.is_some() && raw == self.loaded {
            return false;
        }
        let parsed = match &raw {
            None => Ok(Data::default()),
            Some(text) => parse_stored(text),
        };
        match parsed {
            Ok(d) => {
                let migrated = raw.as_deref().map(|t| serde_json::to_string(&d).ok().as_deref() != Some(t)).unwrap_or(false);
                self.data = d;
                self.loaded = raw;
                // Version 1 or hand-edited files are rewritten once in the current format.
                if migrated && self.data.projects.len() + self.data.tasks.len() + self.data.records.len() > 0 {
                    let _ = self.save();
                }
            }
            Err(e) => {
                // Keep the unreadable file beside the new one instead of overwriting it.
                let aside = self.path.with_extension(format!("unreadable-{}.json", now()));
                let _ = fs::rename(&self.path, &aside);
                self.warning = Some(format!("The data file could not be read ({e}). It was moved to {} and an empty one started.", aside.display()));
                self.data = Data::default();
                self.loaded = None;
                self.stamp = None;
            }
        }
        true
    }

    /// Writes only when something changed. Writes a temporary file and renames it, so a reader
    /// never sees half a file.
    fn save(&mut self) -> R<()> {
        let s = serde_json::to_string(&self.data).map_err(|e| StoreError::new(500, e.to_string()))?;
        if self.loaded.as_deref() == Some(s.as_str()) {
            return Ok(());
        }
        let tmp = self.path.with_extension("json.tmp");
        fs::write(&tmp, &s)
            .and_then(|_| fs::rename(&tmp, &self.path))
            .map_err(|e| StoreError::new(500, format!("could not save {}: {e}", self.path.display())))?;
        self.loaded = Some(s);
        self.stamp = self.file_stamp();
        Ok(())
    }

    /// Every operation: pick up outside changes, close countdowns that have ended, run, save.
    /// A failed operation leaves the data as it was.
    fn run<T>(&mut self, f: impl FnOnce(&mut Data, i64) -> R<T>) -> R<T> {
        self.load();
        let t = now();
        close_expired(&mut self.data, t);
        let before = self.data.clone();
        match f(&mut self.data, t) {
            Ok(v) => {
                self.save()?;
                Ok(v)
            }
            Err(e) => {
                self.data = before;
                let _ = self.save();
                Err(e)
            }
        }
    }

    /// For the window's once-a-second tick. Returns true when the data changed.
    pub fn sync(&mut self) -> bool {
        let before_stamp = self.loaded.clone();
        let _ = self.run(|_, _| Ok(()));
        before_stamp != self.loaded
    }

    /// The data as last read. Call `sync` first to see outside changes.
    pub fn data(&self) -> &Data {
        &self.data
    }

    // ---------- the web app's routes ----------

    pub fn state(&mut self) -> R<State> {
        self.run(|d, t| {
            let mut projects = d.projects.clone();
            projects.sort_by(by_project);
            let mut tasks = d.tasks.clone();
            tasks.sort_by(by_task);
            Ok(State { projects, tasks, running: running(d).cloned(), now: t })
        })
    }

    pub fn create_project(&mut self, name: &str, color: Option<&str>) -> R<Project> {
        self.run(|d, t| {
            let name = name.trim();
            if name.is_empty() {
                return fail(400, "name required");
            }
            let p = Project {
                id: new_id(),
                name: name.to_string(),
                color: color.filter(|c| !c.is_empty()).unwrap_or(DEFAULT_COLOR).to_string(),
                archived: 0,
                created: t,
            };
            d.projects.push(p.clone());
            Ok(p)
        })
    }

    pub fn update_project(&mut self, id: &str, name: Option<&str>, color: Option<&str>, archived: Option<bool>) -> R<Project> {
        self.run(|d, _| {
            let p = d.projects.iter_mut().find(|p| p.id == id).ok_or_else(|| StoreError::new(404, "not found"))?;
            if let Some(n) = name.map(str::trim).filter(|n| !n.is_empty()) {
                p.name = n.to_string();
            }
            if let Some(c) = color.filter(|c| !c.is_empty()) {
                p.color = c.to_string();
            }
            if let Some(a) = archived {
                p.archived = a as u8;
            }
            Ok(p.clone())
        })
    }

    pub fn delete_project(&mut self, id: &str) -> R<()> {
        self.run(|d, _| {
            d.projects.retain(|p| p.id != id);
            d.tasks.retain(|t| t.project_id != id);
            d.records.retain(|r| r.project_id != id);
            Ok(())
        })
    }

    /// `create_task_with` with no target day, deadline or category. The tests use it.
    #[cfg(test)]
    pub fn create_task(&mut self, name: &str, project_id: &str, parent_id: Option<&str>, estimate: Option<i64>) -> R<Task> {
        self.create_task_with(name, project_id, parent_id, estimate, &TaskPlan::default())
    }

    /// `create_task` with a target day, deadline and category.
    pub fn create_task_with(&mut self, name: &str, project_id: &str, parent_id: Option<&str>, estimate: Option<i64>, plan: &TaskPlan) -> R<Task> {
        self.run(|d, t| {
            let name = name.trim();
            if name.is_empty() || project_id.is_empty() {
                return fail(400, "name and project_id required");
            }
            check_project_task(d, project_id, None)?;
            let estimate = as_estimate(estimate.map(Value::from).as_ref())?;
            let plan = plan.checked()?;
            let task = Task {
                id: new_id(),
                project_id: project_id.to_string(),
                parent_id: parent_id.map(str::to_string),
                name: name.to_string(),
                completed: 0,
                created: t,
                estimate,
                target_day: plan.target_day.flatten(),
                deadline: plan.deadline.flatten(),
                category: plan.category.flatten(),
            };
            task_depth(&d.tasks, &task)?;
            d.tasks.push(task.clone());
            Ok(task)
        })
    }

    /// `estimate`: `None` leaves it, `Some(None)` clears it.
    /// `project_id` and `parent_id` move the task with its sub-tasks and their records; `parent_id`
    /// `Some(None)` is the top level. A new project without `parent_id` puts the task at that
    /// project's top level. Fails on an unknown project, a parent that is missing, in another
    /// project or inside the task's own subtree, and on a fourth level.
    pub fn update_task(
        &mut self,
        id: &str,
        name: Option<&str>,
        completed: Option<bool>,
        estimate: Option<Option<i64>>,
        project_id: Option<&str>,
        parent_id: Option<Option<&str>>,
    ) -> R<Task> {
        self.update_task_with(id, name, completed, estimate, project_id, parent_id, &TaskPlan::default())
    }

    /// `update_task` that also sets or clears the target day, deadline and category. A bad value
    /// is refused before anything changes.
    #[allow(clippy::too_many_arguments)]
    pub fn update_task_with(
        &mut self,
        id: &str,
        name: Option<&str>,
        completed: Option<bool>,
        estimate: Option<Option<i64>>,
        project_id: Option<&str>,
        parent_id: Option<Option<&str>>,
        plan: &TaskPlan,
    ) -> R<Task> {
        self.run(|d, _| {
            let est = match estimate {
                Some(e) => Some(as_estimate(e.map(Value::from).as_ref())?),
                None => None,
            };
            let plan = plan.checked()?;
            let cur = d.tasks.iter().find(|t| t.id == id).ok_or_else(|| StoreError::new(404, "not found"))?.clone();
            if project_id.is_some() || parent_id.is_some() {
                let pid = project_id.unwrap_or(&cur.project_id).to_string();
                if pid.is_empty() {
                    return fail(400, "project_id required");
                }
                let parent = match parent_id {
                    Some(p) => p.filter(|p| !p.is_empty()).map(str::to_string),
                    None if pid == cur.project_id => cur.parent_id.clone(),
                    None => None,
                };
                check_project_task(d, &pid, None)?;
                let ids = subtree(&d.tasks, id);
                if parent.as_ref().is_some_and(|p| ids.contains(p)) {
                    return fail(400, "a task cannot move under itself or its own sub-task");
                }
                let mut moved = d.tasks.clone();
                for x in moved.iter_mut().filter(|x| ids.contains(&x.id)) {
                    x.project_id = pid.clone();
                    if x.id == id {
                        x.parent_id = parent.clone();
                    }
                }
                for x in moved.iter().filter(|x| ids.contains(&x.id)) {
                    task_depth(&moved, x)?;
                }
                d.tasks = moved;
                // The records of every moved task go to the same project.
                for r in d.records.iter_mut() {
                    if r.task_id.as_ref().is_some_and(|x| ids.contains(x)) {
                        r.project_id = pid.clone();
                    }
                }
            }
            let t = d.tasks.iter_mut().find(|t| t.id == id).ok_or_else(|| StoreError::new(404, "not found"))?;
            if let Some(n) = name.map(str::trim).filter(|n| !n.is_empty()) {
                t.name = n.to_string();
            }
            if let Some(c) = completed {
                t.completed = c as u8;
            }
            if let Some(e) = est {
                t.estimate = e;
            }
            if let Some(v) = plan.target_day {
                t.target_day = v;
            }
            if let Some(v) = plan.deadline {
                t.deadline = v;
            }
            if let Some(v) = plan.category {
                t.category = v;
            }
            Ok(t.clone())
        })
    }

    pub fn delete_task(&mut self, id: &str) -> R<()> {
        self.run(|d, _| {
            let gone = subtree(&d.tasks, id);
            d.tasks.retain(|t| !gone.contains(&t.id));
            for r in d.records.iter_mut() {
                if r.task_id.as_ref().is_some_and(|x| gone.contains(x)) {
                    r.task_id = None;
                }
            }
            Ok(())
        })
    }

    /// `minutes`: a countdown of that length; none means a stopwatch. A task with an estimate counts
    /// down what is left of it, whatever was asked for; nothing left means a stopwatch.
    pub fn start_timer(&mut self, project_id: &str, task_id: Option<&str>, minutes: Option<i64>) -> R<Record> {
        self.run(|d, t| {
            if project_id.is_empty() {
                return fail(400, "project_id required");
            }
            if let Some(m) = minutes {
                if !(1..=MAX_COUNTDOWN_MINUTES).contains(&m) {
                    return fail(400, format!("minutes must be 1 to {MAX_COUNTDOWN_MINUTES}"));
                }
            }
            check_project_task(d, project_id, task_id)?;
            end_running(d, t);
            let mut planned_end = minutes.map(|m| t + m * 60);
            let estimate = task_id.and_then(|tid| d.tasks.iter().find(|x| x.id == tid)).and_then(|x| x.estimate);
            if let Some(est) = estimate {
                let tracked: i64 = d
                    .records
                    .iter()
                    .filter(|r| r.task_id.as_deref() == task_id && r.end.is_some())
                    .map(|r| r.end.unwrap_or(r.start) - r.start)
                    .sum();
                let left = est * 60 - tracked;
                planned_end = if left > 0 { Some(t + left) } else { None };
            }
            let r = Record {
                id: new_id(),
                project_id: project_id.to_string(),
                task_id: task_id.map(str::to_string),
                start: t,
                end: None,
                planned_end,
            };
            d.records.push(r.clone());
            Ok(r)
        })
    }

    /// Returns the stop time.
    pub fn stop_timer(&mut self) -> R<i64> {
        self.run(|d, t| {
            end_running(d, t);
            d.records.retain(|r| !matches!(r.end, Some(e) if e <= r.start));
            Ok(t)
        })
    }

    /// Records overlapping [from, to), newest first.
    pub fn records(&mut self, from: i64, to: i64) -> R<Vec<Record>> {
        self.run(|d, _| {
            let mut v: Vec<Record> = d.records.iter().filter(|r| r.start < to && r.end.is_none_or(|e| e > from)).cloned().collect();
            v.sort_by(|a, b| b.start.cmp(&a.start));
            Ok(v)
        })
    }

    pub fn add_record(&mut self, project_id: &str, task_id: Option<&str>, start: i64, end: i64) -> R<Record> {
        self.run(|d, _| {
            if project_id.is_empty() || end <= start {
                return fail(400, "project_id, start, end required and end > start");
            }
            check_project_task(d, project_id, task_id)?;
            let r = Record {
                id: new_id(),
                project_id: project_id.to_string(),
                task_id: task_id.map(str::to_string),
                start,
                end: Some(end),
                planned_end: None,
            };
            d.records.push(r.clone());
            Ok(r)
        })
    }

    pub fn update_record(&mut self, id: &str, patch: RecordPatch) -> R<Record> {
        self.run(|d, _| {
            let r = d.records.iter().find(|r| r.id == id).ok_or_else(|| StoreError::new(404, "not found"))?.clone();
            let pid = patch.project_id.unwrap_or(r.project_id.clone());
            let tid = patch.task_id.unwrap_or(r.task_id.clone());
            let start = patch.start.unwrap_or(r.start);
            let end = patch.end.unwrap_or(r.end);
            let planned_end = patch.planned_end.unwrap_or(r.planned_end);
            if pid.is_empty() {
                return fail(400, "project_id required");
            }
            if matches!(end, Some(e) if e <= start) {
                return fail(400, "end must be after start");
            }
            check_project_task(d, &pid, tid.as_deref())?;
            let r = d.records.iter_mut().find(|r| r.id == id).expect("found above");
            *r = Record { id: r.id.clone(), project_id: pid, task_id: tid, start, end, planned_end };
            Ok(r.clone())
        })
    }

    pub fn delete_record(&mut self, id: &str) -> R<()> {
        self.run(|d, _| {
            d.records.retain(|r| r.id != id);
            Ok(())
        })
    }

    /// The web app's backup: version 2, every table in stored order.
    pub fn export(&mut self) -> R<Value> {
        self.run(|d, t| {
            let b = Backup { version: VERSION, exported: t, projects: &d.projects, tasks: &d.tasks, records: &d.records };
            serde_json::to_value(b).map_err(|e| StoreError::new(500, e.to_string()))
        })
    }

    /// Merge keeps local rows and adds or replaces by id; replace starts from nothing.
    pub fn import(&mut self, backup: &Value, merge: bool) -> R<()> {
        self.run(|d, t| {
            let incoming = backup::normalize_import(backup, t)?;
            let mut next = if merge { d.clone() } else { Data::default() };
            backup::merge_into(&mut next, incoming);
            backup::settle(&mut next)?;
            *d = next;
            Ok(())
        })
    }
}

/// A backup as the web app writes it: JSON with one-space indentation.
pub fn backup_text(v: &Value) -> String {
    let mut out = Vec::new();
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b" ");
    let mut ser = serde_json::Serializer::with_formatter(&mut out, fmt);
    v.serialize(&mut ser).expect("JSON value serializes");
    String::from_utf8(out).expect("JSON is UTF-8")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("pt-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::open(dir.join("data.json"))
    }

    #[test]
    fn web_backup_round_trip() {
        let web = serde_json::json!({
            "version": 2, "exported": 1764547200,
            "projects": [{"id": "p1", "name": "Writing", "color": "#5b8cff", "archived": 0, "created": 1764500000}],
            "tasks": [
                {"id": "t1", "project_id": "p1", "parent_id": null, "name": "Intro", "completed": 0, "created": 1764500001, "estimate": 25,
                 "target_day": "2026-12-14", "deadline": "2026-12-18", "category": "urgent, important"},
                {"id": "t2", "project_id": "p1", "parent_id": "t1", "name": "Outline", "completed": 1, "created": 1764500002, "estimate": null,
                 "target_day": null, "deadline": null, "category": null}
            ],
            "records": [{"id": "r1", "project_id": "p1", "task_id": "t1", "start": 1764500100, "end": 1764501000, "planned_end": null}]
        });
        let mut s = temp_store("rt");
        s.import(&web, false).unwrap();
        let out = s.export().unwrap();
        for k in ["projects", "tasks", "records"] {
            assert_eq!(out[k], web[k], "{k} differs");
        }
        assert_eq!(out["version"], 2);
        // Merging the same file again changes nothing.
        s.import(&web, true).unwrap();
        assert_eq!(s.export().unwrap()["records"], web["records"]);
    }

    #[test]
    fn version_1_gets_new_ids() {
        let v1 = serde_json::json!({
            "version": 1,
            "projects": [{"id": 1, "name": "Old", "color": "#ff5b7f", "archived": false}],
            "tasks": [{"id": 3, "project_id": 1, "name": "T", "completed": true}],
            "records": [{"id": 9, "project_id": 1, "task_id": 3, "start": 100, "end": 200}]
        });
        let mut s = temp_store("v1");
        s.import(&v1, false).unwrap();
        let d = s.data();
        assert_eq!(d.projects.len(), 1);
        assert_eq!(d.projects[0].id.len(), 36);
        assert_eq!(d.tasks[0].project_id, d.projects[0].id);
        assert_eq!(d.records[0].task_id.as_deref(), Some(d.tasks[0].id.as_str()));
        assert_eq!(d.tasks[0].completed, 1);
    }

    #[test]
    fn timers_and_estimates() {
        let mut s = temp_store("timer");
        let p = s.create_project("P", None).unwrap();
        let t = s.create_task("Task", &p.id, None, Some(10)).unwrap();
        let r = s.start_timer(&p.id, Some(&t.id), None).unwrap();
        assert_eq!(r.planned_end, Some(r.start + 600));
        assert!(s.state().unwrap().running.is_some());
        s.stop_timer().unwrap();
        assert!(s.state().unwrap().running.is_none());
        let a = s.create_task("A", &p.id, None, None).unwrap();
        let b = s.create_task("B", &p.id, Some(&a.id), None).unwrap();
        let c = s.create_task("C", &p.id, Some(&b.id), None).unwrap();
        assert!(s.create_task("D", &p.id, Some(&c.id), None).is_err());
        s.delete_task(&a.id).unwrap();
        assert_eq!(s.data().tasks.len(), 1);
    }

    #[test]
    fn import_rejects_bad_files() {
        let mut s = temp_store("bad");
        assert!(s.import(&serde_json::json!({"version": 3}), false).is_err());
        let orphan = serde_json::json!({"version": 2, "projects": [], "tasks": [], "records": [{"id": "r", "project_id": "x", "start": 1}]});
        assert!(s.import(&orphan, true).is_err());
    }
}
