//! The web app's store tests (tests/store.test.mjs in the source project, 41 cases), ported case
//! by case, so the desktop store keeps the same rules. Cases that pass values the typed Rust API
//! cannot express (a string for minutes, 2.5 for an estimate) are checked through a JSON import or
//! left to the MCP server's argument checks; each such spot is noted.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};

use crate::store::{RecordPatch, Store, StoreError, TaskPlan};
use crate::taskline::parse_task_line;
use crate::timeutil::now;

static N: AtomicU32 = AtomicU32::new(0);

fn temp_path() -> PathBuf {
    let n = N.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("pt-parity-{}-{n}", std::process::id()));
    let _ = fs::create_dir_all(&dir);
    dir.join("data.json")
}

fn fresh() -> Store {
    Store::open(temp_path())
}

fn status<T: std::fmt::Debug>(r: Result<T, StoreError>, want: u16) {
    match r {
        Ok(v) => panic!("expected an error {want}, got {v:?}"),
        Err(e) => assert_eq!(e.status, want, "{}", e.message),
    }
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

fn all_records(s: &mut Store) -> Vec<crate::model::Record> {
    s.records(0, now() + 86400).unwrap()
}

/// state without `now`, plus every record: what the JS tests compare.
fn snapshot(s: &mut Store) -> Value {
    let st = s.state().unwrap();
    json!({ "projects": st.projects, "tasks": st.tasks, "running": st.running, "records": all_records(s) })
}

#[test]
fn empty_state() {
    let st = fresh().state().unwrap();
    assert!(st.projects.is_empty() && st.tasks.is_empty() && st.running.is_none());
}

#[test]
fn ids_are_uuid_strings() {
    let mut s = fresh();
    let (a, b) = (s.create_project("A", None).unwrap(), s.create_project("B", None).unwrap());
    assert!(is_uuid(&a.id) && is_uuid(&b.id) && a.id != b.id);
}

#[test]
fn project_crud_and_cascade() {
    let mut s = fresh();
    status(s.create_project("  ", None), 400);
    let p = s.create_project("A", None).unwrap();
    let t = s.create_task("t", &p.id, None, None).unwrap();
    s.add_record(&p.id, Some(&t.id), 100, 200).unwrap();
    let up = s.update_project(&p.id, Some("B"), None, Some(true)).unwrap();
    assert_eq!((up.name.as_str(), up.archived), ("B", 1));
    status(s.update_project("nope", Some("x"), None, None), 404);
    s.delete_project(&p.id).unwrap();
    let st = s.state().unwrap();
    assert!(st.projects.is_empty() && st.tasks.is_empty());
    assert!(all_records(&mut s).is_empty());
}

#[test]
fn task_delete_sets_record_task_id_to_null() {
    let mut s = fresh();
    let p = s.create_project("A", None).unwrap();
    let t = s.create_task("t", &p.id, None, None).unwrap();
    let r = s.add_record(&p.id, Some(&t.id), 1, 2).unwrap();
    s.delete_task(&t.id).unwrap();
    assert_eq!(all_records(&mut s)[0].task_id, None);
    assert_eq!(r.task_id.as_deref(), Some(t.id.as_str()), "returned objects are copies");
}

#[test]
fn validation_matches_the_archived_server() {
    let mut s = fresh();
    let (a, b) = (s.create_project("a", None).unwrap(), s.create_project("b", None).unwrap());
    let tb = s.create_task("t", &b.id, None, None).unwrap();
    status(s.create_task("t", "nope", None, None), 404);
    status(s.add_record("nope", None, 1, 2), 404);
    status(s.add_record(&a.id, Some(&tb.id), 1, 2), 400);
    status(s.add_record(&a.id, None, 5, 5), 400);
    let r = s.add_record(&a.id, None, 1, 2).unwrap();
    status(s.update_record(&r.id, RecordPatch { project_id: Some("nope".into()), ..Default::default() }), 404);
    status(s.update_record(&r.id, RecordPatch { task_id: Some(Some(tb.id.clone())), ..Default::default() }), 400);
    status(s.update_record(&r.id, RecordPatch { end: Some(Some(1)), ..Default::default() }), 400);
    status(s.start_timer("", None, None), 400);
    status(s.start_timer("nope", None, None), 404);
}

#[test]
fn timer_start_replaces_running_stop_ends_it_and_drops_zero_length() {
    let mut s = fresh();
    let (a, b) = (s.create_project("a", None).unwrap(), s.create_project("b", None).unwrap());
    let r1 = s.start_timer(&a.id, None, None).unwrap();
    let r2 = s.start_timer(&b.id, None, None).unwrap();
    assert_eq!(s.state().unwrap().running.unwrap().id, r2.id);
    if let Some(ended) = all_records(&mut s).into_iter().find(|r| r.id == r1.id) {
        assert!(ended.end.is_some(), "the first record is ended or already dropped");
    }
    s.stop_timer().unwrap();
    assert!(s.state().unwrap().running.is_none());
    assert!(all_records(&mut s).iter().all(|r| r.end.unwrap() > r.start), "zero-length records are dropped");
}

#[test]
fn records_range_query() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    s.add_record(&p.id, None, 100, 200).unwrap();
    let b = s.add_record(&p.id, None, 300, 400).unwrap();
    let ids: Vec<String> = s.records(250, 500).unwrap().into_iter().map(|r| r.id).collect();
    assert_eq!(ids, vec![b.id]);
}

// --- backups ---

fn seed(s: &mut Store) -> crate::model::Project {
    let p = s.create_project("seed", None).unwrap();
    s.add_record(&p.id, None, 100, 200).unwrap();
    p
}

#[test]
fn export_is_version_2_and_round_trips_by_replace() {
    let mut s = fresh();
    seed(&mut s);
    let dump = s.export().unwrap();
    assert_eq!(dump["version"], 2);
    let mut s2 = fresh();
    s2.import(&dump, false).unwrap();
    assert_eq!(snapshot(&mut s2), snapshot(&mut s));
}

#[test]
fn import_validation_keeps_existing_data() {
    let mut s = fresh();
    seed(&mut s);
    let before = snapshot(&mut s);
    status(s.import(&json!({}), false), 400);
    status(s.import(&json!({ "version": 3, "projects": [], "tasks": [], "records": [] }), false), 400);
    status(s.import(&json!({ "version": 2, "projects": [], "tasks": [] }), false), 400);
    status(s.import(&json!({ "version": 2, "projects": [{ "id": "x" }], "tasks": [], "records": [] }), false), 400);
    status(s.import(&json!({ "version": 2, "projects": [{ "id": 1, "name": "int id" }], "tasks": [], "records": [] }), false), 400);
    status(s.import(&json!({ "version": 2, "projects": [], "tasks": [], "records": [{ "id": "r", "project_id": "missing", "start": 1, "end": 2 }] }), true), 400);
    assert_eq!(snapshot(&mut s), before);
}

#[test]
fn version_1_backup_imports_with_fresh_ids_and_intact_references() {
    let mut s = fresh();
    let v1 = json!({ "version": 1, "projects": [{ "id": 1, "name": "p" }], "tasks": [{ "id": 7, "project_id": 1, "name": "t" }],
                     "records": [{ "id": 3, "project_id": 1, "task_id": 7, "start": 1, "end": 2 }] });
    s.import(&v1, false).unwrap();
    let st = s.state().unwrap();
    let rec = all_records(&mut s).remove(0);
    assert!(is_uuid(&st.projects[0].id) && is_uuid(&st.tasks[0].id) && is_uuid(&rec.id));
    assert_eq!(st.tasks[0].project_id, st.projects[0].id);
    assert_eq!(rec.project_id, st.projects[0].id);
    assert_eq!(rec.task_id.as_deref(), Some(st.tasks[0].id.as_str()));
    assert_eq!(rec.planned_end, None, "missing planned_end becomes null");
    status(s.import(&json!({ "version": 1, "projects": [], "tasks": [{ "id": 1, "project_id": 9, "name": "t" }], "records": [] }), false), 400);
}

#[test]
fn merge_adds_new_rows_and_the_file_wins_on_a_shared_id() {
    let (mut a, mut b) = (fresh(), fresh());
    let pa = seed(&mut a);
    let pb = b.create_project("phone", None).unwrap();
    b.add_record(&pb.id, None, 300, 400).unwrap();
    let mut renamed = serde_json::to_value(&pa).unwrap();
    renamed["name"] = json!("renamed on phone");
    b.import(&json!({ "version": 2, "projects": [renamed], "tasks": [], "records": [] }), true).unwrap();
    let dump = b.export().unwrap();
    a.import(&dump, true).unwrap();
    let st = a.state().unwrap();
    assert_eq!(st.projects.len(), 2);
    assert_eq!(st.projects.iter().find(|p| p.id == pa.id).unwrap().name, "renamed on phone");
    assert_eq!(all_records(&mut a).len(), 2);
}

#[test]
fn merging_the_same_file_twice_does_not_duplicate() {
    let mut a = fresh();
    seed(&mut a);
    let dump = a.export().unwrap();
    let mut b = fresh();
    seed(&mut b);
    b.import(&dump, true).unwrap();
    b.import(&dump, true).unwrap();
    assert_eq!(b.state().unwrap().projects.len(), 2);
    assert_eq!(all_records(&mut b).len(), 2);
}

#[test]
fn merge_with_two_running_records_keeps_the_newest() {
    let (mut a, mut b) = (fresh(), fresh());
    let pa = a.create_project("a", None).unwrap();
    let ra = a.start_timer(&pa.id, None, None).unwrap();
    a.update_record(&ra.id, RecordPatch { start: Some(ra.start - 500), ..Default::default() }).unwrap();
    let pb = b.create_project("b", None).unwrap();
    b.start_timer(&pb.id, None, None).unwrap();
    let dump = b.export().unwrap();
    a.import(&dump, true).unwrap();
    let recs = all_records(&mut a);
    let live: Vec<_> = recs.iter().filter(|r| r.end.is_none()).collect();
    assert_eq!(live.len(), 1);
    assert_eq!(live[0].project_id, pb.id, "the later start stays running");
    let old = recs.iter().find(|r| r.id == ra.id).unwrap();
    assert!(old.end.is_some_and(|e| e > old.start));
}

#[test]
fn version_1_data_already_in_storage_migrates_to_uuid_ids_on_load() {
    let path = temp_path();
    fs::write(
        &path,
        json!({ "version": 1, "projects": [{ "id": 1, "name": "old", "color": "#000", "archived": 0, "created": 1 }], "tasks": [],
                "records": [{ "id": 1, "project_id": 1, "task_id": null, "start": 1, "end": 2 }], "seq": { "projects": 1, "tasks": 0, "records": 1 } })
        .to_string(),
    )
    .unwrap();
    let mut s = Store::open(path.clone());
    let st = s.state().unwrap();
    assert!(is_uuid(&st.projects[0].id));
    assert_eq!(all_records(&mut s)[0].project_id, st.projects[0].id);
    let saved: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(saved["version"], 2, "migrated data is saved");
}

// --- countdown ---

#[test]
fn countdown_start_sets_planned_end_bad_minutes_rejected() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    status(s.start_timer(&p.id, None, Some(0)), 400);
    status(s.start_timer(&p.id, None, Some(999)), 400);
    // minutes: 'x' cannot reach the typed API; the MCP server rejects it as "must be a whole number".
    let r = s.start_timer(&p.id, None, Some(1)).unwrap();
    assert_eq!(r.planned_end, Some(r.start + 60));
    let sw = s.start_timer(&p.id, None, None).unwrap();
    assert_eq!(sw.planned_end, None, "stopwatch has no planned end");
}

#[test]
fn expired_countdown_closes_at_planned_end_on_the_next_request() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    let r = s.start_timer(&p.id, None, Some(25)).unwrap();
    let past = now() - 10;
    s.update_record(&r.id, RecordPatch { start: Some(past - 60), planned_end: Some(Some(past)), ..Default::default() }).unwrap();
    assert!(s.state().unwrap().running.is_none());
    assert_eq!(all_records(&mut s).iter().find(|x| x.id == r.id).unwrap().end, Some(past));
}

#[test]
fn countdown_stopped_early_ends_at_stop_time() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    let r = s.start_timer(&p.id, None, Some(25)).unwrap();
    s.update_record(&r.id, RecordPatch { start: Some(r.start - 100), ..Default::default() }).unwrap();
    s.stop_timer().unwrap();
    let rec = all_records(&mut s).into_iter().find(|x| x.id == r.id).unwrap();
    let end = rec.end.unwrap();
    assert!(end < rec.planned_end.unwrap() && end > rec.start);
}

#[test]
fn a_new_start_ends_a_running_countdown_now_not_at_planned_end() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    let r = s.start_timer(&p.id, None, Some(25)).unwrap();
    s.update_record(&r.id, RecordPatch { start: Some(r.start - 100), ..Default::default() }).unwrap();
    s.start_timer(&p.id, None, None).unwrap();
    let end = all_records(&mut s).into_iter().find(|x| x.id == r.id).unwrap().end.unwrap();
    assert!(end < r.planned_end.unwrap());
}

#[test]
fn data_persists_through_storage() {
    let path = temp_path();
    Store::open(path.clone()).create_project("kept", None).unwrap();
    assert_eq!(Store::open(path).state().unwrap().projects[0].name, "kept");
}

#[test]
fn two_stores_over_one_file_see_each_other_and_a_read_never_overwrites_a_write() {
    let path = temp_path();
    let (mut a, mut b) = (Store::open(path.clone()), Store::open(path.clone()));
    a.state().unwrap();
    let from_b = b.create_project("from B", None).unwrap();
    let before = fs::metadata(&path).unwrap().modified().unwrap();
    assert_eq!(a.state().unwrap().projects[0].id, from_b.id, "a sees b's write");
    assert_eq!(fs::metadata(&path).unwrap().modified().unwrap(), before, "the read wrote nothing");
    assert!(fs::read_to_string(&path).unwrap().contains(&from_b.id));
    a.create_project("from A", None).unwrap();
    let names: Vec<String> = b.state().unwrap().projects.into_iter().map(|p| p.name).collect();
    assert_eq!(names, vec!["from A", "from B"]);
}

// --- sub-tasks ---

struct Tree {
    p: crate::model::Project,
    a: crate::model::Task,
    b: crate::model::Task,
    c: crate::model::Task,
}

fn tree(s: &mut Store) -> Tree {
    let p = s.create_project("P", None).unwrap();
    let a = s.create_task("a", &p.id, None, None).unwrap();
    let b = s.create_task("b", &p.id, Some(&a.id), None).unwrap();
    let c = s.create_task("c", &p.id, Some(&b.id), None).unwrap();
    Tree { p, a, b, c }
}

#[test]
fn task_with_a_parent_in_the_same_project_parent_id_null_by_default() {
    let mut s = fresh();
    let t = tree(&mut s);
    assert_eq!(t.a.parent_id, None);
    assert_eq!(t.b.parent_id.as_deref(), Some(t.a.id.as_str()));
    let st = s.state().unwrap();
    assert_eq!(st.tasks.iter().find(|x| x.id == t.b.id).unwrap().parent_id.as_deref(), Some(t.a.id.as_str()));
}

#[test]
fn a_fourth_level_is_rejected() {
    let mut s = fresh();
    let t = tree(&mut s);
    status(s.create_task("d", &t.p.id, Some(&t.c.id), None), 400);
}

#[test]
fn parent_must_exist_and_belong_to_the_same_project() {
    let mut s = fresh();
    let t = tree(&mut s);
    let q = s.create_project("Q", None).unwrap();
    status(s.create_task("x", &q.id, Some(&t.a.id), None), 400);
    status(s.create_task("x", &q.id, Some("nope"), None), 400);
}

#[test]
fn deleting_a_task_deletes_its_subtree_and_unlinks_their_records() {
    let mut s = fresh();
    let t = tree(&mut s);
    let keep = s.create_task("keep", &t.p.id, None, None).unwrap();
    s.add_record(&t.p.id, Some(&t.c.id), 100, 200).unwrap();
    s.delete_task(&t.a.id).unwrap();
    let ids: Vec<String> = s.state().unwrap().tasks.into_iter().map(|x| x.id).collect();
    assert_eq!(ids, vec![keep.id]);
    assert_eq!(all_records(&mut s)[0].task_id, None);
}

#[test]
fn export_carries_parent_id_and_a_backup_without_it_imports_as_top_level_tasks() {
    let mut s = fresh();
    let t = tree(&mut s);
    let dump = s.export().unwrap();
    let in_dump = dump["tasks"].as_array().unwrap().iter().find(|x| x["id"] == t.b.id.as_str()).unwrap();
    assert_eq!(in_dump["parent_id"], json!(t.b.parent_id));
    let mut s2 = fresh();
    s2.import(&dump, false).unwrap();
    assert_eq!(s2.state().unwrap().tasks.iter().find(|x| x.id == t.b.id).unwrap().parent_id, t.b.parent_id);
    let mut old = dump.clone();
    for task in old["tasks"].as_array_mut().unwrap() {
        task.as_object_mut().unwrap().remove("parent_id");
    }
    let mut s3 = fresh();
    s3.import(&old, false).unwrap();
    assert!(s3.state().unwrap().tasks.iter().all(|x| x.parent_id.is_none()));
}

#[test]
fn import_rejects_a_parent_that_is_missing_in_another_project_or_too_deep() {
    let mut s = fresh();
    let t = tree(&mut s);
    let good = s.export().unwrap();
    let bad = |edit: &dyn Fn(&mut Value)| {
        let mut d = good.clone();
        edit(&mut d);
        status(fresh().import(&d, false), 400);
    };
    // Exported tasks are in creation order: a, b, c.
    bad(&|d| d["tasks"][1]["parent_id"] = json!("nope"));
    bad(&|d| {
        d["projects"].as_array_mut().unwrap().push(json!({ "id": "q", "name": "Q" }));
        d["tasks"][1]["project_id"] = json!("q");
    });
    let pid = t.p.id.clone();
    bad(&move |d| {
        let c = d["tasks"][2]["id"].clone();
        d["tasks"].as_array_mut().unwrap().push(json!({ "id": "d", "project_id": pid, "name": "d", "parent_id": c }));
    });
    bad(&|d| d["tasks"][0]["parent_id"] = d["tasks"][2]["id"].clone()); // cycle
    fresh().import(&good, false).unwrap();
}

#[test]
fn merging_a_snapshot_taken_before_a_delete_restores_the_rows_by_id() {
    let mut s = fresh();
    let t = tree(&mut s);
    let r = s.add_record(&t.p.id, Some(&t.c.id), 100, 200).unwrap();
    let snap = json!({ "version": 2, "projects": [], "tasks": [t.a, t.b, t.c], "records": [r] });
    s.delete_task(&t.a.id).unwrap();
    assert!(s.state().unwrap().tasks.is_empty());
    s.import(&snap, true).unwrap();
    let mut ids: Vec<String> = s.state().unwrap().tasks.into_iter().map(|x| x.id).collect();
    ids.sort();
    let mut want = vec![t.a.id.clone(), t.b.id.clone(), t.c.id.clone()];
    want.sort();
    assert_eq!(ids, want);
    assert_eq!(all_records(&mut s)[0].task_id.as_deref(), Some(t.c.id.as_str()));
    s.delete_project(&t.p.id).unwrap();
    s.import(&json!({ "version": 2, "projects": [t.p], "tasks": [t.a, t.b, t.c], "records": [r] }), true).unwrap();
    assert_eq!(s.state().unwrap().projects[0].id, t.p.id);
    assert_eq!(all_records(&mut s).len(), 1);
}

// --- moving a task: update_task with project_id and parent_id ---

fn task_of(s: &mut Store, id: &str) -> crate::model::Task {
    s.state().unwrap().tasks.into_iter().find(|t| t.id == id).unwrap()
}

fn record_of(s: &mut Store, id: &str) -> crate::model::Record {
    all_records(s).into_iter().find(|r| r.id == id).unwrap()
}

#[test]
fn a_task_moves_to_another_project_with_its_sub_tasks_and_all_their_records() {
    let mut s = fresh();
    let t = tree(&mut s);
    let q = s.create_project("Q", None).unwrap();
    let other = s.create_task("other", &t.p.id, None, None).unwrap();
    let ra = s.add_record(&t.p.id, Some(&t.a.id), 100, 200).unwrap();
    let rc = s.add_record(&t.p.id, Some(&t.c.id), 300, 400).unwrap();
    let r_other = s.add_record(&t.p.id, Some(&other.id), 500, 600).unwrap();
    let r_project = s.add_record(&t.p.id, None, 700, 800).unwrap();
    let live = s.start_timer(&t.p.id, Some(&t.b.id), None).unwrap();
    let moved = s.update_task(&t.a.id, None, None, None, Some(&q.id), None).unwrap();
    assert_eq!((moved.project_id.as_str(), moved.parent_id), (q.id.as_str(), None));
    for id in [&t.a.id, &t.b.id, &t.c.id] {
        assert_eq!(task_of(&mut s, id).project_id, q.id);
    }
    assert_eq!(task_of(&mut s, &t.b.id).parent_id.as_deref(), Some(t.a.id.as_str()));
    assert_eq!(task_of(&mut s, &t.c.id).parent_id.as_deref(), Some(t.b.id.as_str()));
    for id in [&ra.id, &rc.id, &live.id] {
        assert_eq!(record_of(&mut s, id).project_id, q.id);
    }
    assert_eq!(record_of(&mut s, &rc.id).task_id.as_deref(), Some(t.c.id.as_str()));
    assert_eq!(record_of(&mut s, &live.id).end, None, "the running record keeps running");
    assert_eq!(task_of(&mut s, &other.id).project_id, t.p.id);
    assert_eq!(record_of(&mut s, &r_other.id).project_id, t.p.id);
    assert_eq!(record_of(&mut s, &r_project.id).project_id, t.p.id);
}

#[test]
fn a_task_moves_under_another_parent_in_the_same_project_and_back_to_the_top_level() {
    let mut s = fresh();
    let t = tree(&mut s);
    let x = s.create_task("x", &t.p.id, None, None).unwrap();
    let r = s.add_record(&t.p.id, Some(&t.c.id), 100, 200).unwrap();
    assert_eq!(s.update_task(&t.b.id, None, None, None, None, Some(Some(&x.id))).unwrap().parent_id.as_deref(), Some(x.id.as_str()));
    assert_eq!(task_of(&mut s, &t.c.id).parent_id.as_deref(), Some(t.b.id.as_str()), "c stays under b");
    assert_eq!(task_of(&mut s, &t.a.id).parent_id, None);
    assert_eq!(s.update_task(&t.b.id, None, None, None, None, Some(None)).unwrap().parent_id, None);
    assert_eq!(record_of(&mut s, &r.id), r);
    // The same project and parent again: nothing to move, the other fields still apply.
    let same = s.update_task(&t.b.id, Some("b2"), None, None, Some(&t.p.id), Some(None)).unwrap();
    assert_eq!((same.name.as_str(), same.parent_id), ("b2", None));
}

#[test]
fn a_sub_task_moved_to_another_project_lands_at_the_top_level_or_under_a_given_parent_of_that_project() {
    let mut s = fresh();
    let t = tree(&mut s);
    let q = s.create_project("Q", None).unwrap();
    let qa = s.create_task("qa", &q.id, None, None).unwrap();
    let top = s.update_task(&t.c.id, None, None, None, Some(&q.id), None).unwrap();
    assert_eq!((top.project_id.as_str(), top.parent_id), (q.id.as_str(), None));
    let under = s.update_task(&t.b.id, None, None, None, Some(&q.id), Some(Some(&qa.id))).unwrap();
    assert_eq!((under.project_id.as_str(), under.parent_id.as_deref()), (q.id.as_str(), Some(qa.id.as_str())));
    assert_eq!(task_of(&mut s, &t.a.id).parent_id, None);
}

#[test]
fn a_move_that_breaks_a_task_rule_is_refused_and_changes_nothing() {
    let path = temp_path();
    let mut s = Store::open(path.clone());
    let t = tree(&mut s);
    let x = s.create_task("x", &t.p.id, None, None).unwrap();
    s.create_task("y", &t.p.id, Some(&x.id), None).unwrap();
    let q = s.create_project("Q", None).unwrap();
    let qa = s.create_task("qa", &q.id, None, None).unwrap();
    let qb = s.create_task("qb", &q.id, Some(&qa.id), None).unwrap();
    s.add_record(&t.p.id, Some(&t.c.id), 100, 200).unwrap();
    let before = fs::read_to_string(&path).unwrap();
    let mut refused = |id: &str, project: Option<&str>, parent: Option<Option<&str>>, want: u16| {
        status(s.update_task(id, Some("renamed"), Some(true), Some(Some(5)), project, parent), want);
        s.state().unwrap(); // a later request must not save a half-made change either
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
    };
    let (a, b, c) = (t.a.id.as_str(), t.b.id.as_str(), t.c.id.as_str());
    refused(a, None, Some(Some(&x.id)), 400); // a, b, c under x: four levels
    refused(&x.id, None, Some(Some(b)), 400); // x, y under b: four levels
    refused(c, None, Some(Some(c)), 400); // under itself
    refused(a, None, Some(Some(b)), 400); // under its own sub-task
    refused(a, None, Some(Some(c)), 400); // under its own sub-sub-task
    refused(c, None, Some(Some(&qa.id)), 400); // parent in another project
    refused(c, Some(&q.id), Some(Some(&x.id)), 400); // parent left behind in the old project
    refused(a, Some(&q.id), Some(Some(&qa.id)), 400); // a, b, c under qa: four levels
    refused(&x.id, Some(&q.id), Some(Some(&qb.id)), 400); // x, y under qb: four levels
    refused(c, None, Some(Some("nope")), 400); // unknown parent
    refused(c, Some("nope"), None, 404); // unknown project
    refused(c, Some(""), None, 400); // project_id null cannot reach the typed API; empty is refused the same way
    refused("nope", Some(&q.id), None, 404); // unknown task
}

// --- task estimates ---

#[test]
fn parse_task_line_splits_name_and_length() {
    let cases = [
        ("do blah !15 min", 15), ("do blah!15min", 15), ("do blah !15m", 15), ("do blah !15 mins", 15), ("do blah !15 minutes", 15),
        ("do blah !1h", 60), ("do blah !1 hr", 60), ("do blah !2 hours", 120), ("do blah !1h30m", 90), ("do blah !1h 30 min", 90),
        ("do blah !1:30", 90), ("do blah !90", 90), ("do blah ! 25 MIN ", 25), ("do blah !720", 720),
    ];
    for (text, minutes) in cases {
        assert_eq!(parse_task_line(text), ("do blah".to_string(), Some(minutes)), "{text}");
    }
}

#[test]
fn parse_task_line_leaves_text_without_a_valid_length_as_the_name() {
    for text in ["name only", "Ship it!", "a !b", "x !0", "x !721", "x !2.5", "x !1h61m", "x !1:60", "x !15 days"] {
        assert_eq!(parse_task_line(&format!("  {text}  ")), (text.to_string(), None), "{text}");
    }
    assert_eq!(parse_task_line("!15"), ("!15".to_string(), None));
    assert_eq!(parse_task_line(""), (String::new(), None));
}

#[test]
fn parse_task_line_splits_at_the_last_exclamation_mark() {
    assert_eq!(parse_task_line("Ship it! !15 min"), ("Ship it!".to_string(), Some(15)));
    assert_eq!(parse_task_line("Ship it! now"), ("Ship it! now".to_string(), None));
}

#[test]
fn task_estimate_create_update_clear_bad_values_rejected() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    let t = s.create_task("x", &p.id, None, Some(15)).unwrap();
    assert_eq!(t.estimate, Some(15));
    assert_eq!(s.create_task("y", &p.id, None, None).unwrap().estimate, None, "absent means none");
    assert_eq!(s.update_task(&t.id, Some("x2"), None, None, None, None).unwrap().estimate, Some(15), "update without the field keeps it");
    assert_eq!(s.update_task(&t.id, None, None, Some(Some(25)), None, None).unwrap().estimate, Some(25));
    assert_eq!(s.update_task(&t.id, None, None, Some(None), None, None).unwrap().estimate, None, "null clears");
    for bad in [0, 721] {
        status(s.create_task("z", &p.id, None, Some(bad)), 400);
        status(s.update_task(&t.id, Some("z"), None, Some(Some(bad)), None, None), 400);
    }
    // 2.5 and "abc" cannot reach the typed API; through a backup they are rejected the same way.
    for bad in [json!(2.5), json!("abc")] {
        let d = json!({ "version": 2, "projects": [{ "id": "p", "name": "a" }], "tasks": [{ "id": "t", "project_id": "p", "name": "x", "estimate": bad }], "records": [] });
        status(fresh().import(&d, false), 400);
    }
}

#[test]
fn estimate_survives_export_and_import_old_data_and_backups_read_as_null() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    s.create_task("x", &p.id, None, Some(15)).unwrap();
    let mut dump = s.export().unwrap();
    assert_eq!(dump["tasks"][0]["estimate"], 15);
    let mut s2 = fresh();
    s2.import(&dump, false).unwrap();
    assert_eq!(s2.state().unwrap().tasks[0].estimate, Some(15), "replace keeps it");
    let mut s3 = fresh();
    s3.import(&dump, true).unwrap();
    assert_eq!(s3.state().unwrap().tasks[0].estimate, Some(15), "merge keeps it");
    dump["tasks"][0].as_object_mut().unwrap().remove("estimate");
    let mut s4 = fresh();
    s4.import(&dump, false).unwrap();
    assert_eq!(s4.state().unwrap().tasks[0].estimate, None, "backup without the field");
    dump["tasks"][0]["estimate"] = json!(900);
    status(fresh().import(&dump, false), 400);
    let path = temp_path();
    fs::write(
        &path,
        json!({ "version": 2, "projects": [{ "id": "p", "name": "a", "color": "#000", "archived": 0, "created": 1 }],
                "tasks": [{ "id": "t", "project_id": "p", "parent_id": null, "name": "x", "completed": 0, "created": 1 }], "records": [] })
        .to_string(),
    )
    .unwrap();
    assert_eq!(Store::open(path).state().unwrap().tasks[0].estimate, None, "stored before estimates existed");
}

#[test]
fn start_on_a_task_with_an_estimate_counts_down_what_is_left_ignoring_minutes() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    let t = s.create_task("x", &p.id, None, Some(15)).unwrap();
    let sub = s.create_task("sub", &p.id, Some(&t.id), None).unwrap();
    let t0 = now() - 86400;
    s.add_record(&p.id, Some(&t.id), t0, t0 + 300).unwrap();
    s.add_record(&p.id, Some(&sub.id), t0 + 1000, t0 + 1600).unwrap(); // sub-task: does not count
    s.add_record(&p.id, None, t0 + 2000, t0 + 2600).unwrap(); // project only: does not count
    let r = s.start_timer(&p.id, Some(&t.id), Some(60)).unwrap();
    assert_eq!(r.planned_end, Some(r.start + 600), "15 min estimate minus 5 tracked, minutes ignored");
    s.update_record(&r.id, RecordPatch { start: Some(r.start - 700), end: Some(Some(r.start - 100)), planned_end: Some(None), ..Default::default() })
        .unwrap();
    let r = s.start_timer(&p.id, Some(&t.id), None).unwrap();
    assert_eq!(r.planned_end, None, "estimate used up: stopwatch");
    s.stop_timer().unwrap();
    let plain = s.start_timer(&p.id, Some(&sub.id), Some(3)).unwrap();
    assert_eq!(plain.planned_end, Some(plain.start + 180), "a task without an estimate still honours minutes");
}

#[test]
fn remaining_time_is_in_seconds_and_a_running_record_on_the_task_does_not_count_twice() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    let t = s.create_task("x", &p.id, None, Some(1)).unwrap();
    let t0 = now() - 86400;
    s.add_record(&p.id, Some(&t.id), t0, t0 + 45).unwrap();
    let r = s.start_timer(&p.id, Some(&t.id), None).unwrap();
    assert_eq!(r.planned_end, Some(r.start + 15));
}

// --- target day, deadline and category ---

fn plan(day: Option<&str>, deadline: Option<&str>, category: Option<&str>) -> TaskPlan {
    let f = |v: Option<&str>| Some(v.map(str::to_string));
    TaskPlan { target_day: f(day), deadline: f(deadline), category: f(category) }
}

fn plan_of(t: &crate::model::Task) -> (Option<&str>, Option<&str>, Option<&str>) {
    (t.target_day.as_deref(), t.deadline.as_deref(), t.category.as_deref())
}

#[test]
fn target_day_deadline_and_category_create_update_clear_keep_when_absent() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    let plain = s.create_task("y", &p.id, None, None).unwrap();
    assert_eq!(plan_of(&plain), (None, None, None), "absent means none");
    let t = s.create_task_with("x", &p.id, None, None, &plan(Some("2026-12-14"), Some("2026-12-18"), Some("urgent, important"))).unwrap();
    assert_eq!(plan_of(&t), (Some("2026-12-14"), Some("2026-12-18"), Some("urgent, important")));
    let kept = s.update_task(&t.id, Some("x2"), None, Some(Some(10)), None, None).unwrap();
    assert_eq!(plan_of(&kept), (Some("2026-12-14"), Some("2026-12-18"), Some("urgent, important")), "update without the fields keeps them");
    let only = TaskPlan { deadline: Some(Some("2027-01-05".into())), category: Some(Some("not urgent, not important".into())), ..Default::default() };
    let one = s.update_task_with(&t.id, None, None, None, None, None, &only).unwrap();
    assert_eq!(plan_of(&one), (Some("2026-12-14"), Some("2027-01-05"), Some("not urgent, not important")), "only the given fields change");
    let cleared = s.update_task_with(&t.id, None, None, None, None, None, &plan(None, None, None)).unwrap();
    assert_eq!(plan_of(&cleared), (None, None, None), "null clears");
    for c in crate::model::CATEGORIES {
        let set = TaskPlan { category: Some(Some(c.into())), ..Default::default() };
        assert_eq!(s.update_task_with(&t.id, None, None, None, None, None, &set).unwrap().category.as_deref(), Some(c));
    }
    let st = s.state().unwrap();
    assert_eq!(st.tasks.iter().find(|x| x.id == t.id).unwrap().category.as_deref(), Some("not urgent, not important"), "state returns them");
}

#[test]
fn a_bad_target_day_deadline_or_category_is_refused_and_changes_nothing() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    let t = s.create_task_with("x", &p.id, None, None, &plan(Some("2026-12-14"), None, None)).unwrap();
    let before = snapshot(&mut s);
    let day = |v: &str| TaskPlan { target_day: Some(Some(v.into())), ..Default::default() };
    let due = |v: &str| TaskPlan { deadline: Some(Some(v.into())), ..Default::default() };
    let cat = |v: &str| TaskPlan { category: Some(Some(v.into())), ..Default::default() };
    let bad = [
        day("2026-02-30"), day("2026-1-5"), day("14/12/2026"), day(""), day("20261214"),
        due("2026-13-01"), due("2026-12-14T10:00"), due("true"),
        cat("urgent"), cat("Urgent, important"), cat(""), cat("1"),
    ];
    for b in &bad {
        status(s.create_task_with("z", &p.id, None, None, b), 400);
        status(s.update_task_with(&t.id, Some("renamed"), Some(true), None, None, None, b), 400);
    }
    assert_eq!(snapshot(&mut s), before);
    assert_eq!(s.update_task_with(&t.id, None, None, None, None, None, &day("2028-02-29")).unwrap().target_day.as_deref(), Some("2028-02-29"), "a leap day is a date");
}

#[test]
fn target_day_deadline_and_category_survive_export_and_import_old_data_and_backups_read_as_null() {
    let mut s = fresh();
    let p = s.create_project("a", None).unwrap();
    s.create_task_with("x", &p.id, None, None, &plan(Some("2026-12-14"), Some("2026-12-18"), Some("important, not urgent"))).unwrap();
    let mut dump = s.export().unwrap();
    let want = (Some("2026-12-14"), Some("2026-12-18"), Some("important, not urgent"));
    assert_eq!((dump["tasks"][0]["target_day"].as_str(), dump["tasks"][0]["deadline"].as_str(), dump["tasks"][0]["category"].as_str()), want);
    let mut s2 = fresh();
    s2.import(&dump, false).unwrap();
    assert_eq!(plan_of(&s2.state().unwrap().tasks[0]), want, "replace keeps them");
    let mut s3 = fresh();
    s3.import(&dump, true).unwrap();
    assert_eq!(plan_of(&s3.state().unwrap().tasks[0]), want, "merge keeps them");
    for k in ["target_day", "deadline", "category"] {
        dump["tasks"][0].as_object_mut().unwrap().remove(k);
    }
    let mut s4 = fresh();
    s4.import(&dump, false).unwrap();
    assert_eq!(plan_of(&s4.state().unwrap().tasks[0]), (None, None, None), "backup without the fields");
    for (k, bad) in [("target_day", "2026-02-30"), ("deadline", "soon"), ("category", "later")] {
        let mut d = dump.clone();
        d["tasks"][0][k] = json!(bad);
        status(fresh().import(&d, false), 400);
    }
    // A data file written before these fields existed.
    let path = temp_path();
    fs::write(&path, json!({ "version": 2, "projects": [{ "id": "p", "name": "a", "color": "#000", "archived": 0, "created": 1 }],
        "tasks": [{ "id": "t", "project_id": "p", "parent_id": null, "name": "x", "completed": 0, "created": 1, "estimate": null }], "records": [] }).to_string()).unwrap();
    assert_eq!(plan_of(&Store::open(path).state().unwrap().tasks[0]), (None, None, None), "stored before these fields existed");
    let v1 = json!({ "version": 1, "projects": [{ "id": 1, "name": "a" }], "tasks": [{ "id": 1, "project_id": 1, "name": "x" }], "records": [] });
    let mut s5 = fresh();
    s5.import(&v1, false).unwrap();
    assert_eq!(plan_of(&s5.state().unwrap().tasks[0]), (None, None, None), "version 1 backup");
}
