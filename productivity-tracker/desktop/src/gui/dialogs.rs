//! Dialogs: project, task, record, settings, import, keyboard shortcuts, guided tour, messages.

use eframe::egui::{self, vec2, Align, Color32, CursorIcon, Event, Id, Key, Layout, Sense, Stroke, StrokeKind};
use serde_json::Value;

use super::icons::{self, Icon};
use super::theme::{self, Pal, ACCENTS, PALETTE, THEMES};
use super::widgets::*;
use super::{App, Snap, View};
use crate::model::*;
use crate::store::{RecordPatch, TaskPlan};
use crate::taskline::{parse_task_line, split_task_lines};
use crate::timeutil::*;

/// More pasted lines than this asks first.
const CONFIRM_TASKS_ABOVE: usize = 5;

pub enum Dialog {
    Project { id: Option<String>, name: String, color: String },
    Task {
        id: Option<String>,
        project_id: String,
        parent_id: Option<String>,
        name: String,
        estimate: String,
        /// "YYYY-MM-DD" as typed; blank is none.
        target_day: String,
        deadline: String,
        category: Option<String>,
        confirm: Option<Vec<String>>,
    },
    Record { id: Option<String>, running: bool, original: Option<Record>, project_id: String, task_id: Option<String>, start: String, end: String, error: Option<String> },
    Settings,
    Import { payload: Value },
    Shortcuts,
    Tour(usize),
    Alert(String),
}

impl Dialog {
    pub fn new_project(snap: &Snap) -> Dialog {
        Dialog::Project { id: None, name: String::new(), color: PALETTE[snap.projects.len() % PALETTE.len()].to_string() }
    }
    pub fn new_task(project_id: String, parent_id: Option<String>) -> Dialog {
        Dialog::Task {
            id: None,
            project_id,
            parent_id,
            name: String::new(),
            estimate: String::new(),
            target_day: String::new(),
            deadline: String::new(),
            category: None,
            confirm: None,
        }
    }
    pub fn edit_task(t: &Task) -> Dialog {
        Dialog::Task {
            id: Some(t.id.clone()),
            project_id: t.project_id.clone(),
            parent_id: t.parent_id.clone(),
            name: t.name.clone(),
            estimate: t.estimate.map(|e| e.to_string()).unwrap_or_default(),
            target_day: t.target_day.clone().unwrap_or_default(),
            deadline: t.deadline.clone().unwrap_or_default(),
            category: t.category.clone(),
            confirm: None,
        }
    }
}

const SHORTCUTS: [(&str, &str); 10] = [
    ("?", "Keyboard shortcuts"),
    ("1 2 3 4", "Projects, Reports, Timeline, Calendar"),
    ("N", "New project"),
    ("A", "Add a task to the open project"),
    ("R", "Add a record"),
    ("S", "Stop the timer. If none runs, start one on the open project, or else on the last tracked project"),
    ("M", "Switch between stopwatch and countdown"),
    ("\u{2190} \u{2192}", "Previous and next month in Calendar"),
    (",", "Settings"),
    ("Esc", "Close a dialog, or back to the project list"),
];

const TOUR: [(&str, &str); 8] = [
    ("Welcome", "Welcome to the Tour! Let's explore how this app works. Press Esc anytime to stop the tour. You can revisit the Tour from the settings menu."),
    ("Stopwatch or countdown", "The row above the project list sets how the play buttons start. Stopwatch runs until you stop it. Countdown runs for a set number of minutes and ends on its own, even if the app is closed. To give a task its own estimate, end its name with ! and a length, for example \"Write intro !25 min\". Play on that task then counts down the time left on it."),
    ("Start a timer", "The play button on a project card starts a timer on the project. Starting another timer stops this one. Click the card to open the project. Each task there has its own play button, and the records are listed below."),
    ("Tasks", "Inside a project, + Add task adds a task. Paste a Markdown list into the Name field to add one task per line; list markers like \"- \" and \"1. \" are dropped. A line can carry a countdown timer too, for example \"- Write intro !25 min\". Press + Sub on a task row to add a sub-task, up to three levels."),
    ("The running bar", "A bar stays at the bottom of every view while a timer runs. It shows a live clock. The square button stops the timer."),
    ("Four views", "Projects lists your projects. Reports shows totals and charts for a period. Timeline lists records by day; click a record to edit it. Calendar shows a month with a total for each day."),
    ("Backup and assistants", "Settings has Export, which saves everything to a JSON file the web version can import, and Import, which merges a web backup into your data or replaces it. Settings also shows how to connect an AI assistant through MCP."),
    ("Theme", "The theme and the accent color are in Settings too. You can also change them here."),
];

fn field_label(ui: &mut egui::Ui, pal: &Pal, text: &str) {
    let g = label_galley(ui, text, pal.muted);
    let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
    ui.painter().galley(r.min, g, pal.muted);
    ui.add_space(2.0);
}

fn title(ui: &mut egui::Ui, pal: &Pal, text: &str) {
    ui.label(egui::RichText::new(text).font(display(20.0)).color(pal.text));
    ui.add_space(12.0);
}

fn muted(ui: &mut egui::Ui, pal: &Pal, text: &str, size: f32) {
    ui.add(egui::Label::new(egui::RichText::new(text).size(size).color(pal.muted)).wrap());
}

fn input(ui: &mut egui::Ui, text: &mut String, id: Option<Id>, hint: &str) -> egui::Response {
    let mut te = egui::TextEdit::singleline(text).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)).hint_text(hint);
    if let Some(id) = id {
        te = te.id(id);
    }
    ui.add(te)
}

/// The task dialog's Target day, Deadline and Category as a store change. A blank date or "None"
/// is none (on Edit task it clears the field). A date that is not YYYY-MM-DD gives a message
/// naming the field.
fn task_plan(target_day: &str, deadline: &str, category: &Option<String>) -> Result<TaskPlan, String> {
    let day = |label: &str, s: &str| -> Result<Option<Option<String>>, String> {
        let v = Some(s.trim().to_string()).filter(|s| !s.is_empty());
        crate::backup::as_day(v.clone().map(Value::String).as_ref(), label).map_err(|e| format!("{}, for example 2026-12-14.", e.message))?;
        Ok(Some(v))
    };
    Ok(TaskPlan { target_day: day("Target day", target_day)?, deadline: day("Deadline", deadline)?, category: Some(category.clone()) })
}

/// "urgent, important" as "Urgent, important".
fn capitalized(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// A full-width row of a menu: 16-pixel line icon, text, hairline border.
fn menu_item(ui: &mut egui::Ui, pal: &Pal, icon: Icon, text: &str) -> bool {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 42.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, 0.0, pal.surface2);
    }
    ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, pal.border), StrokeKind::Inside);
    icons::paint_at(ui.painter(), rect.left_center() + vec2(22.0, 0.0), 16.0, icon, pal.muted);
    ui.painter().text(rect.left_center() + vec2(40.0, 0.0), egui::Align2::LEFT_CENTER, text, sans(14.0), pal.text);
    ui.add_space(-ui.spacing().item_spacing.y - 1.0);
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// The actions row: buttons on the right; a Delete button, when given, on the left.
fn actions(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(14.0);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        add(ui)
    });
}

/// The MCP server's entry for an assistant's settings file.
pub fn mcp_config(data: &std::path::Path) -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "productivity-tracker".into());
    let default = crate::paths::data_file(None);
    let mut args = vec!["--mcp".to_string()];
    if data != default {
        args.push("--data".into());
        args.push(data.display().to_string());
    }
    let v = serde_json::json!({ "mcpServers": { "productivity-tracker": { "command": exe, "args": args } } });
    serde_json::to_string_pretty(&v).expect("JSON")
}

impl App {
    pub(super) fn show_dialog(&mut self, ctx: &egui::Context, snap: &Snap) {
        let Some(mut d) = self.dialog.take() else { return };
        let pal = self.pal;
        let escape = ctx.input(|i| i.key_pressed(Key::Escape));
        let enter = ctx.input(|i| i.key_pressed(Key::Enter));
        let mut keep = !escape;
        if escape && matches!(d, Dialog::Tour(_)) {
            self.set_pref(|p| p.tour_seen = true);
        }
        // Pasting several lines into a new task's name adds one task per line.
        let name_id = Id::unique("dlg-task-name");
        if let Dialog::Task { id: None, confirm: confirm @ None, .. } = &mut d {
            if ctx.memory(|m| m.has_focus(name_id)) {
                let pasted = ctx.input_mut(|i| {
                    let mut found = None;
                    i.events.retain(|e| match e {
                        Event::Paste(t) => {
                            let lines = split_task_lines(t);
                            if lines.is_empty() {
                                true
                            } else {
                                found = Some(lines);
                                false
                            }
                        }
                        _ => true,
                    });
                    found
                });
                if let Some(lines) = pasted {
                    *confirm = Some(lines);
                }
            }
        }
        if let Dialog::Task { id: None, project_id, parent_id, target_day, deadline, category, confirm: Some(lines), .. } = &d {
            if lines.len() <= CONFIRM_TASKS_ABOVE {
                let (pid, parent, lines) = (project_id.clone(), parent_id.clone(), lines.clone());
                let plan = task_plan(target_day, deadline, category);
                self.create_tasks(&pid, parent.as_deref(), &lines, plan);
                return;
            }
        }

        let modal = egui::Modal::new(Id::unique("dialog"))
            .backdrop_color(Color32::from_black_alpha(153))
            .frame(egui::Frame::new().fill(pal.surface).stroke(Stroke::new(1.0, pal.border_strong)).inner_margin(22));
        modal.show(ctx, |ui| {
            let width = (ctx.content_rect().width() - 80.0).clamp(280.0, 440.0);
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 6.0;
            match &mut d {
                Dialog::Alert(msg) => {
                    ui.add(egui::Label::new(egui::RichText::new(msg.as_str()).color(pal.text)).wrap());
                    actions(ui, |ui| {
                        if btn_primary(ui, &pal, "OK").clicked() || enter {
                            keep = false;
                        }
                    });
                }
                Dialog::Project { id, name, color } => {
                    title(ui, &pal, if id.is_some() { "Edit project" } else { "New project" });
                    field_label(ui, &pal, "Name");
                    let r = input(ui, name, Some(Id::unique("dlg-project-name")), "");
                    if !r.has_focus() && ctx.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    ui.add_space(8.0);
                    field_label(ui, &pal, "Color");
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                        for c in PALETTE {
                            let (rect, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                            ui.painter().rect_filled(rect, 0.0, theme::hex(c));
                            if color.as_str() == c {
                                ui.painter().rect_stroke(rect.expand(4.0), 0.0, Stroke::new(2.0, pal.text), StrokeKind::Inside);
                            }
                            if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                *color = c.to_string();
                            }
                        }
                    });
                    let mut save = enter;
                    actions(ui, |ui| {
                        save |= btn_primary(ui, &pal, "Save").clicked();
                        if btn(ui, &pal, "Cancel").clicked() {
                            keep = false;
                        }
                    });
                    if save && !name.trim().is_empty() {
                        let res = match id {
                            Some(id) => self.store.update_project(id, Some(name), Some(color), None).map(|_| ()),
                            None => self.store.create_project(name, Some(color)).map(|p| {
                                if self.view == View::Projects {
                                    self.project_id = Some(p.id);
                                }
                            }),
                        };
                        self.api(res);
                        keep = false;
                    }
                }
                Dialog::Task { id, project_id, parent_id, name, estimate, target_day, deadline, category, confirm } => {
                    if let Some(lines) = confirm.clone() {
                        title(ui, &pal, &format!("Create {} tasks?", lines.len()));
                        for l in lines.iter().take(8) {
                            muted(ui, &pal, &format!("\u{2022} {l}"), 13.0);
                        }
                        if lines.len() > 8 {
                            muted(ui, &pal, &format!("and {} more", lines.len() - 8), 13.0);
                        }
                        let mut go = enter;
                        actions(ui, |ui| {
                            go |= btn_primary(ui, &pal, "Create").clicked();
                            if btn(ui, &pal, "Cancel").clicked() {
                                *confirm = None;
                            }
                        });
                        if go {
                            let (pid, parent) = (project_id.clone(), parent_id.clone());
                            let plan = task_plan(target_day, deadline, category);
                            self.create_tasks(&pid, parent.as_deref(), &lines, plan);
                            keep = false;
                        }
                        return;
                    }
                    let parent = if id.is_none() { parent_id.as_ref().and_then(|p| snap.task(p)) } else { None };
                    title(ui, &pal, if id.is_some() { "Edit task" } else if parent.is_some() { "New sub-task" } else { "New task" });
                    if let Some(p) = parent {
                        muted(ui, &pal, &format!("Under {}", p.name), 14.0);
                        ui.add_space(6.0);
                    }
                    field_label(ui, &pal, "Name");
                    let r = input(ui, name, Some(name_id), "");
                    if !r.has_focus() && ctx.memory(|m| m.focused().is_none()) {
                        r.request_focus();
                    }
                    muted(
                        ui,
                        &pal,
                        &format!("End with ! and a length for an estimate, for example \"!25 min\".{}", if id.is_none() { " Paste several lines to add one task per line." } else { "" }),
                        12.0,
                    );
                    if id.is_some() {
                        ui.add_space(8.0);
                        field_label(ui, &pal, "Estimate (minutes)");
                        input(ui, estimate, None, "none");
                    }
                    // Optional on New task, New sub-task and Edit task; a pasted list gives every new task these values.
                    {
                        ui.add_space(8.0);
                        field_label(ui, &pal, "Target day");
                        input(ui, target_day, None, "YYYY-MM-DD, or blank for none");
                        ui.add_space(8.0);
                        field_label(ui, &pal, "Deadline");
                        input(ui, deadline, None, "YYYY-MM-DD, or blank for none");
                        ui.add_space(8.0);
                        field_label(ui, &pal, "Category");
                        let shown = category.as_deref().map(capitalized).unwrap_or("None".into());
                        egui::ComboBox::from_id_salt("taskCategory").width(ui.available_width() - 8.0).selected_text(shown).show_ui(ui, |ui| {
                            if ui.selectable_label(category.is_none(), "None").clicked() {
                                *category = None;
                            }
                            for c in CATEGORIES {
                                if ui.selectable_label(category.as_deref() == Some(c), capitalized(c)).clicked() {
                                    *category = Some(c.to_string());
                                }
                            }
                        });
                    }
                    if let Some(tid) = id.as_ref() {
                        // Project and Parent task move the task on Save.
                        ui.add_space(8.0);
                        field_label(ui, &pal, "Project");
                        let home = snap.task(tid).map(|t| t.project_id.clone());
                        let pname = snap.proj(project_id).map(|p| p.name.clone()).unwrap_or_default();
                        egui::ComboBox::from_id_salt("taskProj").width(ui.available_width() - 8.0).selected_text(pname).show_ui(ui, |ui| {
                            for p in snap.projects.iter().filter(|p| p.archived == 0 || Some(&p.id) == home.as_ref()) {
                                if ui.selectable_label(p.id == *project_id, &p.name).clicked() && p.id != *project_id {
                                    *project_id = p.id.clone();
                                    *parent_id = None;
                                }
                            }
                        });
                        ui.add_space(8.0);
                        field_label(ui, &pal, "Parent task");
                        let parent_name = parent_id.as_ref().and_then(|p| snap.task(p)).map(|t| t.name.clone()).unwrap_or("None (top level)".into());
                        egui::ComboBox::from_id_salt("taskParent").width(ui.available_width() - 8.0).selected_text(parent_name).show_ui(ui, |ui| {
                            if ui.selectable_label(parent_id.is_none(), "None (top level)").clicked() {
                                *parent_id = None;
                            }
                            for (t, depth) in snap.parent_choices(tid, project_id) {
                                let label = format!("{}{}", "\u{a0}\u{a0}\u{a0}".repeat(depth - 1), t.name);
                                if ui.selectable_label(parent_id.as_deref() == Some(t.id.as_str()), label).clicked() {
                                    *parent_id = Some(t.id.clone());
                                }
                            }
                        });
                    }
                    let (mut save, mut delete) = (enter, false);
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if id.is_some() {
                            delete = btn_danger(ui, &pal, "Delete").clicked();
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            save |= btn_primary(ui, &pal, "Save").clicked();
                            if btn(ui, &pal, "Cancel").clicked() {
                                keep = false;
                            }
                        });
                    });
                    if delete {
                        if let Some(t) = id.as_ref().and_then(|i| snap.task(i)).cloned() {
                            let mut tasks = vec![t.clone()];
                            tasks.extend(snap.descendants(&t.id));
                            let ids: Vec<&str> = tasks.iter().map(|x| x.id.as_str()).collect();
                            let recs: Vec<Record> = snap.records.iter().filter(|r| r.task_id.as_deref().is_some_and(|x| ids.contains(&x))).cloned().collect();
                            if { let r = self.store.delete_task(&t.id); self.api(r) }.is_some() {
                                let n = tasks.len() - 1;
                                let what = if n > 0 { format!("\"{}\" and {n} sub-task{}", t.name, if n > 1 { "s" } else { "" }) } else { format!("\"{}\"", t.name) };
                                self.offer_undo(what, vec![], tasks, recs);
                            }
                        }
                        keep = false;
                    } else if save && !name.trim().is_empty() {
                        let (n, est) = parse_task_line(name);
                        let plan = match task_plan(target_day, deadline, category) {
                            Ok(p) => p,
                            Err(msg) => {
                                self.dialog = Some(Dialog::Alert(msg));
                                return;
                            }
                        };
                        let res = match id {
                            Some(id) => {
                                // A length typed after "!" in the name wins over the field; a blank field clears the estimate.
                                let field = estimate.trim();
                                let e = match est {
                                    Some(e) => Some(e),
                                    None if field.is_empty() => None,
                                    None => match field.parse::<i64>() {
                                        Ok(v) => Some(v),
                                        Err(_) => {
                                            self.dialog = Some(Dialog::Alert(format!("estimate must be a whole number of minutes, 1 to {MAX_COUNTDOWN_MINUTES}")));
                                            return;
                                        }
                                    },
                                };
                                let moved = snap.task(id).is_some_and(|t| t.project_id != *project_id || t.parent_id != *parent_id);
                                let (to_project, to_parent) = if moved { (Some(project_id.as_str()), Some(parent_id.as_deref())) } else { (None, None) };
                                self.store.update_task_with(id, Some(&n), None, Some(e), to_project, to_parent, &plan).map(|_| ())
                            }
                            None => self.store.create_task_with(&n, project_id, parent_id.as_deref(), est, &plan).map(|_| ()),
                        };
                        self.api(res);
                        keep = false;
                    }
                }
                Dialog::Record { id, running, original, project_id, task_id, start, end, error } => {
                    title(ui, &pal, if id.is_none() { "Add record" } else { "Edit record" });
                    field_label(ui, &pal, "Project");
                    let pname = snap.proj(project_id).map(|p| p.name.clone()).unwrap_or_default();
                    egui::ComboBox::from_id_salt("recProj").width(ui.available_width() - 8.0).selected_text(pname).show_ui(ui, |ui| {
                        let current = project_id.clone();
                        for p in snap.projects.iter().filter(|p| p.archived == 0 || p.id == current) {
                            if ui.selectable_label(p.id == *project_id, &p.name).clicked() && p.id != *project_id {
                                *project_id = p.id.clone();
                                *task_id = None;
                            }
                        }
                    });
                    ui.add_space(8.0);
                    field_label(ui, &pal, "Task");
                    let tname = task_id.as_ref().and_then(|t| snap.task(t)).map(|t| t.name.clone()).unwrap_or("No task".into());
                    egui::ComboBox::from_id_salt("recTask").width(ui.available_width() - 8.0).selected_text(tname).show_ui(ui, |ui| {
                        if ui.selectable_label(task_id.is_none(), "No task").clicked() {
                            *task_id = None;
                        }
                        for (t, depth) in snap.task_tree(project_id) {
                            let label = format!("{}{}", "\u{a0}\u{a0}\u{a0}".repeat(depth - 1), t.name);
                            if ui.selectable_label(task_id.as_deref() == Some(t.id.as_str()), label).clicked() {
                                *task_id = Some(t.id.clone());
                            }
                        }
                    });
                    ui.add_space(8.0);
                    field_label(ui, &pal, "Start");
                    input(ui, start, None, "YYYY-MM-DD HH:MM");
                    ui.add_space(8.0);
                    field_label(ui, &pal, "End");
                    if *running {
                        ui.add_enabled(false, egui::TextEdit::singleline(&mut "now".to_string()).desired_width(f32::INFINITY).margin(vec2(10.0, 8.0)));
                        muted(ui, &pal, "Running \u{2014} leave end as is or stop the timer.", 12.0);
                    } else {
                        input(ui, end, None, "YYYY-MM-DD HH:MM");
                    }
                    if let Some(e) = error {
                        ui.label(egui::RichText::new(e.as_str()).color(pal.danger).size(12.0));
                    }
                    let (mut save, mut delete) = (enter, false);
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if id.is_some() {
                            delete = btn_danger(ui, &pal, "Delete").clicked();
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            save |= btn_primary(ui, &pal, "Save").clicked();
                            if btn(ui, &pal, "Cancel").clicked() {
                                keep = false;
                            }
                        });
                    });
                    if delete {
                        if let (Some(id), Some(r)) = (id.as_ref(), original.clone()) {
                            if { let r = self.store.delete_record(id); self.api(r) }.is_some() {
                                self.offer_undo(format!("a {} record", fmt_dur(duration(&r, snap.now) as f64)), vec![], vec![], vec![r]);
                            }
                        }
                        keep = false;
                    } else if save {
                        let s = from_input(start);
                        let e = if *running { None } else { from_input(end) };
                        *error = match (s, e) {
                            (None, _) => Some("Start: use the form 2026-12-01 09:30.".into()),
                            (_, None) if !*running => Some("End: use the form 2026-12-01 10:30.".into()),
                            (Some(s), Some(e)) if e <= s => Some("End must be after start.".into()),
                            _ => None,
                        };
                        if error.is_none() {
                            let s = s.expect("checked");
                            let res = match id {
                                None => self.store.add_record(project_id, task_id.as_deref(), s, e.expect("checked")).map(|_| ()),
                                Some(id) => {
                                    let patch = RecordPatch {
                                        project_id: Some(project_id.clone()),
                                        task_id: Some(task_id.clone()),
                                        start: Some(s),
                                        end: if *running { None } else { Some(e) },
                                        planned_end: None,
                                    };
                                    self.store.update_record(id, patch).map(|_| ())
                                }
                            };
                            match res {
                                Ok(()) => keep = false,
                                Err(err) => *error = Some(err.message),
                            }
                        }
                    }
                }
                Dialog::Settings => self.settings(ui, snap, &mut keep),
                Dialog::Import { payload } => {
                    let n = |k: &str| payload.get(k).and_then(Value::as_array).map(Vec::len).unwrap_or(0);
                    let when = payload.get("exported").and_then(Value::as_i64).map(|t| local(t).format("%Y-%m-%d %H:%M").to_string()).unwrap_or("unknown date".into());
                    let version = payload.get("version").map(|v| v.to_string()).unwrap_or("?".into());
                    let v1 = payload.get("version").and_then(Value::as_i64) == Some(1);
                    title(ui, &pal, "Import backup");
                    muted(ui, &pal, &format!("{} projects, {} tasks, {} records. Exported {when}. Version {version}.", n("projects"), n("tasks"), n("records")), 14.0);
                    ui.add_space(4.0);
                    muted(
                        ui,
                        &pal,
                        &format!(
                            "Merge keeps your current data and adds or updates rows from the file. Replace all deletes current data first.{}",
                            if v1 { " This is a version 1 file: its rows get new ids, so merging it a second time would duplicate them." } else { "" }
                        ),
                        12.0,
                    );
                    let mut mode = None;
                    actions(ui, |ui| {
                        if btn_primary(ui, &pal, "Replace all").clicked() {
                            mode = Some(false);
                        }
                        if btn(ui, &pal, "Merge").clicked() {
                            mode = Some(true);
                        }
                        if btn(ui, &pal, "Cancel").clicked() {
                            keep = false;
                        }
                    });
                    if let Some(merge) = mode {
                        let r = self.store.import(payload, merge);
                        if self.api(r).is_some() {
                            self.project_id = None;
                        }
                        keep = false;
                    }
                }
                Dialog::Shortcuts => {
                    title(ui, &pal, "Keyboard shortcuts");
                    egui::Grid::new("keys").num_columns(2).spacing(vec2(14.0, 10.0)).show(ui, |ui| {
                        for (k, what) in SHORTCUTS {
                            let g = label_galley(ui, k, pal.text);
                            let (r, _) = ui.allocate_exact_size(g.size() + vec2(12.0, 4.0), Sense::hover());
                            ui.painter().rect_stroke(r, 0.0, Stroke::new(1.0, pal.border_strong), StrokeKind::Inside);
                            ui.painter().galley(r.min + vec2(6.0, 2.0), g, pal.text);
                            ui.add(egui::Label::new(egui::RichText::new(what).size(13.0).color(pal.muted)).wrap());
                            ui.end_row();
                        }
                    });
                    actions(ui, |ui| {
                        if btn(ui, &pal, "Close").clicked() {
                            keep = false;
                        }
                    });
                }
                Dialog::Tour(i) => {
                    let (t, text) = TOUR[*i];
                    field_label(ui, &pal, &format!("{} of {}", *i + 1, TOUR.len()));
                    ui.label(egui::RichText::new(t).font(display(18.0)).color(pal.text));
                    muted(ui, &pal, text, 14.0);
                    if *i == TOUR.len() - 1 {
                        ui.add_space(8.0);
                        self.theme_chips(ui);
                    }
                    let last = *i == TOUR.len() - 1;
                    let (left, right) = ctx.input(|inp| (inp.key_pressed(Key::ArrowLeft), inp.key_pressed(Key::ArrowRight)));
                    let mut step: i32 = 0;
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if btn(ui, &pal, "Skip").clicked() {
                            step = 99;
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if btn_primary(ui, &pal, if last { "Done" } else { "Next" }).clicked() || right || enter {
                                step = 1;
                            }
                            if *i > 0 && (btn(ui, &pal, "Back").clicked() || left) {
                                step = -1;
                            }
                        });
                    });
                    if step == -1 {
                        *i -= 1;
                    } else if step == 1 && !last {
                        *i += 1;
                    } else if step != 0 {
                        self.set_pref(|p| p.tour_seen = true);
                        keep = false;
                    }
                }
            }
        });
        if keep && self.dialog.is_none() {
            self.dialog = Some(d);
        }
    }

    /// One task per pasted line, each with the dialog's target day, deadline and category. A bad
    /// date creates none of them.
    fn create_tasks(&mut self, pid: &str, parent: Option<&str>, lines: &[String], plan: Result<TaskPlan, String>) {
        let plan = match plan {
            Ok(p) => p,
            Err(msg) => {
                self.dialog = Some(Dialog::Alert(msg));
                return;
            }
        };
        for line in lines {
            let (n, est) = parse_task_line(line);
            let r = self.store.create_task_with(&n, pid, parent, est, &plan);
            if self.api(r).is_none() {
                break;
            }
        }
    }

    fn theme_chips(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (v, l) in THEMES {
                if chip(ui, &pal, l, self.prefs.theme == v).clicked() {
                    self.set_pref(|p| p.theme = v.into());
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (v, l, c) in ACCENTS {
                if chip_with_dot(ui, &pal, l, self.prefs.accent == v, Some(theme::hex(c))).clicked() {
                    self.set_pref(|p| p.accent = v.into());
                }
            }
        });
    }

    fn settings(&mut self, ui: &mut egui::Ui, snap: &Snap, keep: &mut bool) {
        let pal = self.pal;
        title(ui, &pal, "Settings");
        muted(ui, &pal, "Offline and privacy friendly. Made with \u{2764} using Claude.", 12.0);
        ui.add_space(10.0);
        egui::ScrollArea::vertical().max_height(ui.ctx().content_rect().height() - 200.0).show(ui, |ui| {
            field_label(ui, &pal, "Theme");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (v, l) in THEMES {
                    if chip(ui, &pal, l, self.prefs.theme == v).clicked() {
                        self.set_pref(|p| p.theme = v.into());
                    }
                }
            });
            ui.add_space(10.0);
            field_label(ui, &pal, "Accent");
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (v, l, c) in ACCENTS {
                    if chip_with_dot(ui, &pal, l, self.prefs.accent == v, Some(theme::hex(c))).clicked() {
                        self.set_pref(|p| p.accent = v.into());
                    }
                }
            });
            ui.add_space(10.0);
            field_label(ui, &pal, "Data");
            if menu_item(ui, &pal, Icon::Download, "Export backup (JSON)") {
                *keep = false;
                self.export_backup();
            }
            if menu_item(ui, &pal, Icon::Upload, "Import backup (merge or replace)") {
                *keep = false;
                self.pick_import();
            }
            if menu_item(ui, &pal, Icon::FolderPlus, "New project") {
                *keep = false;
                self.dialog = Some(Dialog::new_project(snap));
            }
            if menu_item(ui, &pal, Icon::ClockPlus, "Add record manually") {
                *keep = false;
                self.open_record_dialog(snap, None, None);
            }
            ui.add_space(14.0);
            muted(ui, &pal, &format!("Saved on this computer in {}", self.store.path().display()), 11.0);
            ui.add_space(10.0);
            field_label(ui, &pal, "Assistant connection (MCP)");
            muted(ui, &pal, "AI assistants that support MCP can read and change this data: projects, tasks, timers, records, reports, backups. Add this to the assistant's MCP settings:", 12.0);
            let cfg = mcp_config(self.store.path());
            egui::Frame::new().fill(pal.bg).stroke(Stroke::new(1.0, pal.border)).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(egui::Label::new(egui::RichText::new(&cfg).font(mono(11.0)).color(pal.text)).wrap());
            });
            ui.horizontal(|ui| {
                if link(ui, &pal, "Copy").clicked() {
                    ui.ctx().copy_text(cfg.clone());
                }
            });
            ui.add_space(10.0);
            field_label(ui, &pal, "Help");
            if menu_item(ui, &pal, Icon::Compass, "Guided tour") {
                self.view = View::Projects;
                self.project_id = None;
                self.dialog = Some(Dialog::Tour(0));
            }
            if menu_item(ui, &pal, Icon::Keyboard, "Keyboard shortcuts") {
                self.dialog = Some(Dialog::Shortcuts);
            }
        });
        actions(ui, |ui| {
            if btn(ui, &pal, "Close").clicked() {
                *keep = false;
            }
        });
    }
}
