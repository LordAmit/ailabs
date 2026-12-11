//! MCP server over standard input and output (JSON-RPC 2.0, one message per line).
//! Started with `productivity-tracker --mcp`. It works on the same data file as the window,
//! so an assistant's changes show up in an open window within a second.

use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use serde_json::{json, Value};

use crate::model::*;
use crate::report;
use crate::store::{backup_text, RecordPatch, Store, StoreError, TaskPlan};
use crate::taskline::parse_task_line;
use crate::timeutil::{day_key, fmt_dur, now, parse_time_value};

const PROTOCOLS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const INSTRUCTIONS: &str = "Productivity Tracker: a single-user time tracker with projects, tasks \
(up to three levels), stopwatch and countdown timers, and time records. Ids are UUID strings; \
call get_state first to find them. Times are Unix seconds; tools that take a time also accept \
\"YYYY-MM-DD HH:MM\" in local time or RFC 3339. Backups use the web app's JSON format (version 2).";

pub fn serve(data_path: PathBuf) -> io::Result<()> {
    let mut store = Store::open(data_path);
    if let Some(w) = &store.warning {
        eprintln!("productivity-tracker: {w}");
    }
    let stdin = io::stdin();
    let mut out = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Err(e) => Some(error(Value::Null, -32700, &format!("parse error: {e}"))),
            Ok(Value::Array(batch)) => {
                let replies: Vec<Value> = batch.iter().filter_map(|m| handle(&mut store, m)).collect();
                (!replies.is_empty()).then_some(Value::Array(replies))
            }
            Ok(msg) => handle(&mut store, &msg),
        };
        if let Some(r) = reply {
            writeln!(out, "{}", serde_json::to_string(&r).expect("JSON serializes"))?;
            out.flush()?;
        }
    }
    Ok(())
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

/// One request or notification. Notifications (no id) get no reply.
fn handle(store: &mut Store, msg: &Value) -> Option<Value> {
    let method = msg.get("method").and_then(Value::as_str);
    let id = msg.get("id").cloned();
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    let id = match id {
        None => return None,
        Some(id) => id,
    };
    let Some(method) = method else {
        // A response to something we never sent; ignore it.
        return None;
    };
    let result = match method {
        "initialize" => {
            let asked = params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOLS[0]);
            let version = if PROTOCOLS.contains(&asked) { asked } else { PROTOCOLS[0] };
            json!({
                "protocolVersion": version,
                "capabilities": { "tools": { "listChanged": false } },
                "serverInfo": { "name": "productivity-tracker", "title": "Productivity Tracker", "version": env!("CARGO_PKG_VERSION") },
                "instructions": INSTRUCTIONS,
            })
        }
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            if !tools().iter().any(|t| t["name"] == name) {
                return Some(error(id, -32602, &format!("unknown tool: {name}")));
            }
            match call(store, name, &args) {
                Ok(v) => json!({ "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).expect("JSON") }], "isError": false }),
                Err(e) => json!({ "content": [{ "type": "text", "text": format!("Error {}: {}", e.status, e.message) }], "isError": true }),
            }
        }
        "resources/list" => json!({ "resources": [] }),
        "prompts/list" => json!({ "prompts": [] }),
        other => return Some(error(id, -32601, &format!("method not found: {other}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

fn tool(name: &str, title: &str, description: &str, props: Value, required: &[&str], read_only: bool) -> Value {
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": { "type": "object", "properties": props, "required": required, "additionalProperties": false },
        "annotations": { "readOnlyHint": read_only, "destructiveHint": !read_only && (name.starts_with("delete") || name == "import_backup"), "openWorldHint": false },
    })
}

fn tools() -> Vec<Value> {
    let id = json!({ "type": "string", "description": "A UUID from get_state." });
    let opt_id = json!({ "type": ["string", "null"], "description": "A UUID from get_state, or null for none." });
    let time = json!({ "type": ["integer", "string"], "description": "Unix seconds, \"YYYY-MM-DD HH:MM\" local time, or RFC 3339." });
    let target_day = json!({ "type": ["string", "null"], "pattern": "^\\d{4}-\\d{2}-\\d{2}$", "description": "The day you plan to work on the task, YYYY-MM-DD. null for none." });
    let deadline = json!({ "type": ["string", "null"], "pattern": "^\\d{4}-\\d{2}-\\d{2}$", "description": "The day the task is due, YYYY-MM-DD. null for none." });
    let category = json!({ "type": ["string", "null"], "enum": [CATEGORIES[0], CATEGORIES[1], CATEGORIES[2], CATEGORIES[3], null], "description": "Urgency and importance. null for none." });
    vec![
        tool("get_state", "Get projects, tasks and the running timer",
            "Lists every project and task (with their ids) and the running record, if any. Projects: archived last, then by name. Tasks: open first, newest first.",
            json!({}), &[], true),
        tool("list_records", "List time records",
            "Records that overlap the range, newest first. Without a range: every record. A record with end null is running.",
            json!({ "from": time, "to": time, "project_id": { "type": "string", "description": "Only this project's records." } }), &[], true),
        tool("time_report", "Report tracked time for a period",
            "Totals for a period, split by project and by day, with records crossing midnight split at midnight. Same numbers as the Reports view.",
            json!({ "period": { "type": "string", "enum": ["week", "7d", "month", "30d", "all"], "description": "week: this week from Monday; 7d: last 7 days; month: this month; 30d: last 30 days; all: all time. Default week." },
                    "from": time, "to": time }), &[], true),
        tool("create_project", "Create a project", "Creates a project and returns it.",
            json!({ "name": { "type": "string" }, "color": { "type": "string", "description": "A CSS hex colour such as #5b8cff." } }), &["name"], false),
        tool("update_project", "Rename, recolour, archive or unarchive a project", "Changes only the fields given.",
            json!({ "id": id, "name": { "type": "string" }, "color": { "type": "string" }, "archived": { "type": "boolean" } }), &["id"], false),
        tool("delete_project", "Delete a project", "Deletes the project with all of its tasks and records.",
            json!({ "id": id }), &["id"], false),
        tool("create_task", "Add a task",
            "Adds a task to a project, or a sub-task under parent_id (at most three levels). A name ending in \"!\" and a length, such as \"Write intro !25 min\", sets the estimate unless estimate is given. Starting a task with an estimate counts down the time left on it. target_day, deadline and category are optional.",
            json!({ "project_id": id, "name": { "type": "string" }, "parent_id": opt_id, "estimate": { "type": ["integer", "null"], "minimum": 1, "maximum": 720, "description": "Minutes." },
                    "target_day": target_day, "deadline": deadline, "category": category }),
            &["project_id", "name"], false),
        tool("update_task", "Rename, complete, re-estimate, plan or move a task",
            "Changes only the fields given. estimate, target_day, deadline and category null clear them. project_id moves the task to another project; parent_id moves it under another task of the same project, and null moves it to the top level. A new project_id without parent_id puts the task at the top level of that project. The task's sub-tasks and all their records move with it. A move is refused, and nothing changes, when it would make a fourth level, when the parent is in another project, or when the parent is the task itself or one of its sub-tasks.",
            json!({ "id": id, "name": { "type": "string" }, "completed": { "type": "boolean" }, "estimate": { "type": ["integer", "null"], "minimum": 1, "maximum": 720 },
                    "project_id": { "type": "string", "description": "A project's UUID from get_state: the project to move the task to." },
                    "parent_id": { "type": ["string", "null"], "description": "A task's UUID from get_state: the task to move this one under. null for the top level." },
                    "target_day": target_day, "deadline": deadline, "category": category }), &["id"], false),
        tool("delete_task", "Delete a task", "Deletes the task and its sub-tasks. Their records stay, without a task.",
            json!({ "id": id }), &["id"], false),
        tool("start_timer", "Start a timer",
            "Stops whatever runs and starts a new record. Without minutes: a stopwatch. With minutes (1 to 720): a countdown that ends by itself. A task with an estimate always counts down what is left of it.",
            json!({ "project_id": id, "task_id": opt_id, "minutes": { "type": ["integer", "null"], "minimum": 1, "maximum": 720 } }), &["project_id"], false),
        tool("stop_timer", "Stop the timer", "Stops the running record, if any.", json!({}), &[], false),
        tool("add_record", "Add a record by hand", "Adds a finished record. end must be after start.",
            json!({ "project_id": id, "task_id": opt_id, "start": time, "end": time }), &["project_id", "start", "end"], false),
        tool("update_record", "Change a record", "Changes only the fields given. end null makes it running again.",
            json!({ "id": id, "project_id": id, "task_id": opt_id, "start": time, "end": { "type": ["integer", "string", "null"] } }), &["id"], false),
        tool("delete_record", "Delete a record", "Deletes one record.", json!({ "id": id }), &["id"], false),
        tool("export_backup", "Export a backup",
            "Returns everything as the web app's backup JSON (version 2). With path, writes the file there instead and returns a summary; the web app's Import reads it.",
            json!({ "path": { "type": "string", "description": "Absolute path of a .json file to write." } }), &[], false),
        tool("import_backup", "Import a backup",
            "Reads a web app backup (version 1 or 2), from a file path or given inline. merge keeps current data and adds or updates rows by id; replace deletes current data first.",
            json!({ "mode": { "type": "string", "enum": ["merge", "replace"] }, "path": { "type": "string", "description": "Absolute path of a backup file." }, "backup": { "type": "object", "description": "The backup itself, instead of path." } }),
            &["mode"], false),
    ]
}

fn bad(msg: impl Into<String>) -> StoreError {
    StoreError::new(400, msg)
}

fn str_arg<'a>(a: &'a Value, k: &str) -> Result<&'a str, StoreError> {
    a.get(k).and_then(Value::as_str).ok_or_else(|| bad(format!("{k} is required and must be a string")))
}

fn opt_str<'a>(a: &'a Value, k: &str) -> Option<&'a str> {
    a.get(k).and_then(Value::as_str)
}

fn time_arg(a: &Value, k: &str) -> Result<Option<i64>, StoreError> {
    match a.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => parse_time_value(v).map(Some).ok_or_else(|| bad(format!("{k}: not a time (use Unix seconds or \"YYYY-MM-DD HH:MM\")"))),
    }
}

/// `None` when absent, `Some(None)` for null, `Some(Some(n))` for an integer.
fn opt_int(a: &Value, k: &str) -> Result<Option<Option<i64>>, StoreError> {
    match a.get(k) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(v) => v.as_i64().map(|n| Some(Some(n))).ok_or_else(|| bad(format!("{k} must be a whole number"))),
    }
}

/// A target day, deadline or category argument: `None` when absent, `Some(None)` for null, and
/// any other value as text, which the store checks and refuses with the field's own message.
fn opt_plan_field(a: &Value, k: &str) -> Option<Option<String>> {
    a.get(k).map(|v| match v {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        other => Some(other.to_string()),
    })
}

fn plan_args(a: &Value) -> TaskPlan {
    TaskPlan { target_day: opt_plan_field(a, "target_day"), deadline: opt_plan_field(a, "deadline"), category: opt_plan_field(a, "category") }
}

/// `None` when absent, `Some(None)` for null, `Some(Some(id))` for a string.
fn opt_ref<'a>(a: &'a Value, k: &str) -> Result<Option<Option<&'a str>>, StoreError> {
    match a.get(k) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(v) => v.as_str().map(|s| Some(Some(s))).ok_or_else(|| bad(format!("{k} must be a string or null"))),
    }
}

fn names(store: &Store) -> (Vec<Project>, Vec<Task>) {
    (store.data().projects.clone(), store.data().tasks.clone())
}

fn call(store: &mut Store, name: &str, a: &Value) -> Result<Value, StoreError> {
    Ok(match name {
        "get_state" => v(&store.state()?),
        "list_records" => {
            let from = time_arg(a, "from")?.unwrap_or(0);
            let to = time_arg(a, "to")?.unwrap_or(now() + 86400);
            let mut recs = store.records(from, to)?;
            if let Some(p) = opt_str(a, "project_id") {
                recs.retain(|r| r.project_id == p);
            }
            let (projects, tasks) = names(store);
            let t = now();
            Value::Array(
                recs.iter()
                    .map(|r| {
                        let mut o = serde_json::to_value(r).expect("JSON");
                        o["project"] = json!(projects.iter().find(|p| p.id == r.project_id).map(|p| p.name.clone()));
                        o["task"] = json!(r.task_id.as_ref().and_then(|tid| tasks.iter().find(|x| &x.id == tid)).map(|x| x.name.clone()));
                        o["seconds"] = json!(r.end.unwrap_or(t) - r.start);
                        o
                    })
                    .collect(),
            )
        }
        "time_report" => {
            let period = opt_str(a, "period").unwrap_or("week");
            if !report::PERIODS.iter().any(|(k, _)| *k == period) {
                return Err(bad("period must be week, 7d, month, 30d or all"));
            }
            let (mut from, mut to) = report::period_range(period);
            if let Some(f) = time_arg(a, "from")? {
                from = f;
            }
            if let Some(t) = time_arg(a, "to")? {
                to = t;
            }
            let recs = store.records(from, to)?;
            let t = now();
            let segs = report::clip(&recs, from, to, t);
            let total: i64 = segs.iter().map(|s| s.secs()).sum();
            let mut days: Vec<(String, i64)> = Vec::new();
            for s in &segs {
                let k = day_key(s.day);
                match days.iter_mut().find(|(d, _)| *d == k) {
                    Some(x) => x.1 += s.secs(),
                    None => days.push((k, s.secs())),
                }
            }
            days.sort();
            let (projects, _) = names(store);
            let by_project: Vec<Value> = report::by_project(&segs)
                .into_iter()
                .map(|(pid, secs)| {
                    json!({
                        "project_id": pid,
                        "project": projects.iter().find(|p| p.id == pid).map(|p| p.name.clone()),
                        "seconds": secs,
                        "duration": fmt_dur(secs as f64),
                        "percent": if total > 0 { (secs as f64 / total as f64 * 100.0).round() } else { 0.0 },
                    })
                })
                .collect();
            let active = days.len() as i64;
            json!({
                "from": from, "to": to,
                "total_seconds": total, "total": fmt_dur(total as f64),
                "active_days": active,
                "per_active_day": if active > 0 { fmt_dur(total as f64 / active as f64) } else { "0m".into() },
                "by_project": by_project,
                "by_day": days.into_iter().map(|(d, s)| json!({ "day": d, "seconds": s, "duration": fmt_dur(s as f64) })).collect::<Vec<_>>(),
            })
        }
        "create_project" => v(&store.create_project(str_arg(a, "name")?, opt_str(a, "color"))?),
        "update_project" => v(&store.update_project(
            str_arg(a, "id")?,
            opt_str(a, "name"),
            opt_str(a, "color"),
            a.get("archived").and_then(Value::as_bool),
        )?),
        "delete_project" => {
            store.delete_project(str_arg(a, "id")?)?;
            json!({ "ok": true })
        }
        "create_task" => {
            let (name, parsed) = parse_task_line(str_arg(a, "name")?);
            let estimate = match opt_int(a, "estimate")? {
                Some(e) => e,
                None => parsed,
            };
            v(&store.create_task_with(&name, str_arg(a, "project_id")?, opt_str(a, "parent_id"), estimate, &plan_args(a))?)
        }
        "update_task" => v(&store.update_task_with(
            str_arg(a, "id")?,
            opt_str(a, "name"),
            a.get("completed").and_then(Value::as_bool),
            opt_int(a, "estimate")?,
            opt_str(a, "project_id"),
            opt_ref(a, "parent_id")?,
            &plan_args(a),
        )?),
        "delete_task" => {
            store.delete_task(str_arg(a, "id")?)?;
            json!({ "ok": true })
        }
        "start_timer" => {
            let minutes = opt_int(a, "minutes")?.flatten();
            v(&store.start_timer(str_arg(a, "project_id")?, opt_str(a, "task_id"), minutes)?)
        }
        "stop_timer" => json!({ "ok": true, "now": store.stop_timer()? }),
        "add_record" => {
            let start = time_arg(a, "start")?.ok_or_else(|| bad("start is required"))?;
            let end = time_arg(a, "end")?.ok_or_else(|| bad("end is required"))?;
            v(&store.add_record(str_arg(a, "project_id")?, opt_str(a, "task_id"), start, end)?)
        }
        "update_record" => {
            let mut patch = RecordPatch { project_id: opt_str(a, "project_id").map(str::to_string), ..Default::default() };
            if let Some(t) = a.get("task_id") {
                patch.task_id = Some(t.as_str().map(str::to_string));
            }
            patch.start = time_arg(a, "start")?;
            if a.get("end").is_some() {
                patch.end = Some(time_arg(a, "end")?);
            }
            v(&store.update_record(str_arg(a, "id")?, patch)?)
        }
        "delete_record" => {
            store.delete_record(str_arg(a, "id")?)?;
            json!({ "ok": true })
        }
        "export_backup" => {
            let b = store.export()?;
            match opt_str(a, "path") {
                None => b,
                Some(p) => {
                    std::fs::write(p, backup_text(&b)).map_err(|e| StoreError::new(500, format!("could not write {p}: {e}")))?;
                    json!({ "ok": true, "path": p, "projects": count(&b, "projects"), "tasks": count(&b, "tasks"), "records": count(&b, "records") })
                }
            }
        }
        "import_backup" => {
            let merge = match str_arg(a, "mode")? {
                "merge" => true,
                "replace" => false,
                _ => return Err(bad("mode must be merge or replace")),
            };
            let backup = match (opt_str(a, "path"), a.get("backup")) {
                (Some(p), _) => {
                    let text = std::fs::read_to_string(p).map_err(|e| bad(format!("could not read {p}: {e}")))?;
                    serde_json::from_str::<Value>(&text).map_err(|_| bad("Not a JSON file."))?
                }
                (None, Some(b)) => b.clone(),
                (None, None) => return Err(bad("give path or backup")),
            };
            store.import(&backup, merge)?;
            json!({ "ok": true, "mode": if merge { "merge" } else { "replace" },
                    "projects": store.data().projects.len(), "tasks": store.data().tasks.len(), "records": store.data().records.len() })
        }
        _ => return Err(bad(format!("unknown tool {name}"))),
    })
}

fn count(b: &Value, k: &str) -> usize {
    b.get(k).and_then(Value::as_array).map(Vec::len).unwrap_or(0)
}

fn v<T: serde::Serialize>(x: &T) -> Value {
    serde_json::to_value(x).expect("JSON serializes")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_store(name: &str) -> Store {
        let dir = std::env::temp_dir().join(format!("pt-mcp-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Store::open(dir.join("data.json"))
    }

    #[test]
    fn update_task_moves_a_task_by_project_id_and_parent_id() {
        let mut s = temp_store("move");
        let p = s.create_project("P", None).unwrap();
        let q = s.create_project("Q", None).unwrap();
        let a = s.create_task("a", &p.id, None, None).unwrap();
        let b = s.create_task("b", &p.id, Some(&a.id), None).unwrap();
        let qa = s.create_task("qa", &q.id, None, None).unwrap();
        let r = s.add_record(&p.id, Some(&b.id), 100, 200).unwrap();

        let schema = tools().into_iter().find(|t| t["name"] == "update_task").unwrap();
        assert!(schema["inputSchema"]["properties"]["project_id"].is_object());
        assert!(schema["inputSchema"]["properties"]["parent_id"].is_object());

        let out = call(&mut s, "update_task", &json!({ "id": a.id, "project_id": q.id, "parent_id": qa.id })).unwrap();
        assert_eq!((out["project_id"].as_str(), out["parent_id"].as_str()), (Some(q.id.as_str()), Some(qa.id.as_str())));
        assert_eq!(s.data().tasks.iter().find(|t| t.id == b.id).unwrap().project_id, q.id);
        assert_eq!(s.data().records.iter().find(|x| x.id == r.id).unwrap().project_id, q.id);

        let out = call(&mut s, "update_task", &json!({ "id": b.id, "parent_id": null })).unwrap();
        assert_eq!(out["parent_id"], Value::Null);
        // A rename alone leaves the task where it is.
        let out = call(&mut s, "update_task", &json!({ "id": b.id, "name": "b2" })).unwrap();
        assert_eq!((out["name"].as_str(), out["project_id"].as_str(), &out["parent_id"]), (Some("b2"), Some(q.id.as_str()), &Value::Null));
    }

    #[test]
    fn create_task_and_update_task_take_target_day_deadline_and_category_and_null_clears() {
        let mut s = temp_store("plan");
        let p = s.create_project("P", None).unwrap();
        for tool_name in ["create_task", "update_task"] {
            let schema = tools().into_iter().find(|t| t["name"] == tool_name).unwrap();
            for k in ["target_day", "deadline", "category"] {
                assert!(schema["inputSchema"]["properties"][k].is_object(), "{tool_name} {k}");
            }
        }
        let out = call(&mut s, "create_task", &json!({ "project_id": p.id, "name": "x", "target_day": "2026-12-14", "deadline": "2026-12-18", "category": "urgent, not important" })).unwrap();
        assert_eq!((out["target_day"].as_str(), out["deadline"].as_str(), out["category"].as_str()), (Some("2026-12-14"), Some("2026-12-18"), Some("urgent, not important")));
        let id = out["id"].as_str().unwrap().to_string();
        let state = call(&mut s, "get_state", &json!({})).unwrap();
        assert_eq!(state["tasks"][0]["deadline"], "2026-12-18", "get_state returns them");
        let out = call(&mut s, "update_task", &json!({ "id": id, "deadline": null })).unwrap();
        assert_eq!((out["target_day"].as_str(), &out["deadline"], out["category"].as_str()), (Some("2026-12-14"), &Value::Null, Some("urgent, not important")));
        let out = call(&mut s, "update_task", &json!({ "id": id, "target_day": null, "category": null })).unwrap();
        assert_eq!((&out["target_day"], &out["category"]), (&Value::Null, &Value::Null));
        let before = s.data().clone();
        for args in [
            json!({ "id": id, "name": "y", "target_day": "2026-02-30" }),
            json!({ "id": id, "name": "y", "deadline": 20261218 }),
            json!({ "id": id, "name": "y", "category": "urgent" }),
            json!({ "id": id, "name": "y", "category": true }),
        ] {
            assert!(call(&mut s, "update_task", &args).is_err(), "{args}");
        }
        assert_eq!(s.data(), &before);
        assert!(call(&mut s, "create_task", &json!({ "project_id": p.id, "name": "z", "deadline": "tomorrow" })).is_err());
        assert_eq!(s.data().tasks.len(), 1);
    }

    #[test]
    fn update_task_refuses_a_bad_move_and_leaves_the_data_as_it_was() {
        let mut s = temp_store("refuse");
        let p = s.create_project("P", None).unwrap();
        let q = s.create_project("Q", None).unwrap();
        let a = s.create_task("a", &p.id, None, None).unwrap();
        let b = s.create_task("b", &p.id, Some(&a.id), None).unwrap();
        let qa = s.create_task("qa", &q.id, None, None).unwrap();
        let before = s.data().clone();
        for args in [
            json!({ "id": a.id, "name": "x", "parent_id": b.id }),
            json!({ "id": b.id, "name": "x", "parent_id": qa.id }),
            json!({ "id": b.id, "name": "x", "project_id": "nope" }),
            json!({ "id": b.id, "name": "x", "parent_id": 7 }),
        ] {
            assert!(call(&mut s, "update_task", &args).is_err(), "{args}");
            assert_eq!(s.data(), &before);
        }
    }
}
