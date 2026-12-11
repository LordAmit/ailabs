//! The window: top bar with tabs, the four views, the running bar, the undo bar, dialogs and
//! keyboard shortcuts. Behaviour follows the web app's app.js.

mod calendar;
mod fonts;
mod icons;
mod dialogs;
mod projects;
mod reports;
pub mod shot;
mod sound;
mod theme;
mod timeline;
mod widgets;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CursorIcon, Key, Layout, Rect, Sense, Stroke, StrokeKind};
use serde_json::{json, Value};

use crate::model::*;
use crate::prefs::Prefs;
use crate::store::{self, Store, R};
use crate::timeutil::*;
use dialogs::Dialog;
use icons::Icon;
use theme::Pal;
use widgets::*;

const APP_VERSION: &str = concat!("desktop ", env!("CARGO_PKG_VERSION"));
const COLUMN: f32 = 560.0;
const UNDO_SECONDS: u64 = 8;

pub fn run(data: PathBuf, shot: Option<shot::Shot>) -> Result<(), eframe::Error> {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../../icon-192.png")).ok();
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Productivity Tracker")
        .with_inner_size([600.0, 820.0])
        .with_min_inner_size([360.0, 480.0]);
    if let Some(icon) = icon {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("Productivity Tracker", options, Box::new(move |cc| {
        fonts::install(&cc.egui_ctx);
        let mut app = App::new(data);
        if let Some(s) = shot {
            app.prepare_shot(&s);
            app.shot = Some(s);
        }
        Ok(Box::new(app))
    }))
}

/// Everything the views read in one frame, taken from the store once.
pub struct Snap {
    pub projects: Vec<Project>,
    pub tasks: Vec<Task>,
    pub running: Option<Record>,
    pub now: i64,
    /// Every record, newest first.
    pub records: Vec<Record>,
}

impl Snap {
    pub fn proj(&self, id: &str) -> Option<&Project> {
        self.projects.iter().find(|p| p.id == id)
    }
    pub fn task(&self, id: &str) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }
    pub fn color(&self, pid: &str) -> Color32 {
        self.proj(pid).map(|p| theme::hex(&p.color)).unwrap_or(Color32::from_rgb(0x88, 0x88, 0x88))
    }
    /// Tasks of a project in tree order, children right after their parent, with depth 1 for top level.
    pub fn task_tree(&self, pid: &str) -> Vec<(Task, usize)> {
        let all: Vec<&Task> = self.tasks.iter().filter(|t| t.project_id == pid).collect();
        let mut out = Vec::new();
        fn walk(all: &[&Task], parent: Option<&str>, depth: usize, out: &mut Vec<(Task, usize)>) {
            if depth > MAX_TASK_DEPTH + 1 {
                return;
            }
            for t in all {
                if t.parent_id.as_deref() == parent {
                    out.push(((*t).clone(), depth));
                    walk(all, Some(&t.id), depth + 1, out);
                }
            }
        }
        walk(&all, None, 1, &mut out);
        out
    }
    pub fn descendants(&self, id: &str) -> Vec<Task> {
        let mut out = Vec::new();
        for c in self.tasks.iter().filter(|t| t.parent_id.as_deref() == Some(id)) {
            out.push(c.clone());
            out.extend(self.descendants(&c.id));
        }
        out
    }
    /// Tasks of project `pid` that task `id`, with everything under it, fits under without a fourth
    /// level: tree order, its own subtree left out.
    pub fn parent_choices(&self, id: &str, pid: &str) -> Vec<(Task, usize)> {
        let Some(t) = self.task(id) else { return Vec::new() };
        let mut own: Vec<String> = self.descendants(id).into_iter().map(|x| x.id).collect();
        own.push(id.to_string());
        let home = self.task_tree(&t.project_id);
        let depth_of = |x: &str| home.iter().find(|(h, _)| h.id == x).map(|(_, d)| *d).unwrap_or(1);
        let levels = own.iter().map(|x| depth_of(x)).max().unwrap_or(1) + 1 - depth_of(id);
        self.task_tree(pid).into_iter().filter(|(x, d)| !own.contains(&x.id) && d + levels <= MAX_TASK_DEPTH).collect()
    }
    /// Records overlapping [from, to).
    pub fn records_in(&self, from: i64, to: i64) -> Vec<Record> {
        self.records.iter().filter(|r| r.start < to && r.end.is_none_or(|e| e > from)).cloned().collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    Projects,
    Reports,
    Timeline,
    Calendar,
}

const VIEWS: [(View, &str, Icon); 4] = [
    (View::Projects, "Projects", Icon::Folder),
    (View::Reports, "Reports", Icon::Chart),
    (View::Timeline, "Timeline", Icon::List),
    (View::Calendar, "Calendar", Icon::Calendar),
];

struct Undo {
    text: String,
    rows: Value,
    until: Instant,
}

pub struct App {
    store: Store,
    prefs: Prefs,
    pal: Pal,
    applied: Option<Pal>,
    view: View,
    project_id: Option<String>,
    timeline_days: i64,
    report_period: String,
    cal_month: NaiveDate,
    cal_selected: NaiveDate,
    dialog: Option<Dialog>,
    undo: Option<Undo>,
    /// Id of the countdown whose end this window already announced.
    countdown_done: Option<String>,
    sound: sound::Sound,
    /// The custom-minutes field of the mode row.
    min_input: String,
    /// Take one picture and close (`--screenshot`).
    shot: Option<shot::Shot>,
    frames: u32,
}

impl App {
    fn new(data: PathBuf) -> App {
        let store = Store::open(data);
        let prefs = Prefs::load(&crate::paths::prefs_file(store.path()));
        let t = today();
        let min_input = if [15, 25, 45, 60].contains(&prefs.minutes) { String::new() } else { prefs.minutes.to_string() };
        let mut app = App {
            store,
            pal: Pal::new(true, &prefs.accent),
            prefs,
            applied: None,
            view: View::Projects,
            project_id: None,
            timeline_days: 14,
            report_period: "week".into(),
            cal_month: start_of_month(t),
            cal_selected: t,
            dialog: None,
            undo: None,
            countdown_done: None,
            sound: sound::Sound::default(),
            min_input,
            shot: None,
            frames: 0,
        };
        if let Some(w) = app.store.warning.take() {
            app.dialog = Some(Dialog::Alert(w));
        }
        app
    }

    fn prepare_shot(&mut self, s: &shot::Shot) {
        match s.view.as_str() {
            "reports" => self.view = View::Reports,
            "timeline" => self.view = View::Timeline,
            "calendar" => self.view = View::Calendar,
            "project" => {
                let mut ps = self.store.data().projects.clone();
                ps.sort_by(|a, b| a.archived.cmp(&b.archived).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
                self.project_id = ps.first().map(|p| p.id.clone());
            }
            "settings" => self.dialog = Some(Dialog::Settings),
            "shortcuts" => self.dialog = Some(Dialog::Shortcuts),
            _ => {}
        }
    }

    fn take_shot(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        let Some(s) = &self.shot else { return };
        ctx.request_repaint();
        if self.frames == 6 {
            let (path, c) = (s.path.clone(), ctx.clone());
            ctx.request_screenshot(move |img| {
                let rgba: Vec<u8> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
                let _ = std::fs::write(&path, shot::png(img.size[0], img.size[1], &rgba));
                c.send_viewport_cmd(egui::ViewportCommand::Close);
            });
        }
        if self.frames > 600 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Shows a store error the way the web app's alert() does.
    fn api<T>(&mut self, r: R<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.dialog = Some(Dialog::Alert(e.message));
                None
            }
        }
    }

    fn snapshot(&mut self) -> Snap {
        let st = self.store.state().unwrap_or_else(|_| store::State { projects: vec![], tasks: vec![], running: None, now: now() });
        let mut records = self.store.data().records.clone();
        records.sort_by(|a, b| b.start.cmp(&a.start));
        Snap { projects: st.projects, tasks: st.tasks, running: st.running, now: st.now, records }
    }

    fn set_pref(&mut self, f: impl FnOnce(&mut Prefs)) {
        f(&mut self.prefs);
        self.prefs.save();
    }

    fn start_timer(&mut self, snap: &Snap, pid: &str, tid: Option<&str>) {
        // A task with an estimate counts down what is left of it (the store decides); the chip applies to everything else.
        let has_estimate = tid.and_then(|t| snap.task(t)).and_then(|t| t.estimate).is_some();
        let minutes = (self.prefs.countdown() && !has_estimate).then_some(self.prefs.minutes);
        let r = self.store.start_timer(pid, tid, minutes);
        self.api(r);
    }

    fn stop_timer(&mut self) {
        let r = self.store.stop_timer();
        self.api(r);
    }

    fn toggle_play(&mut self, snap: &Snap, pid: &str, tid: Option<&str>) {
        match &snap.running {
            Some(r) if r.project_id == pid && r.task_id.as_deref() == tid => self.stop_timer(),
            _ => self.start_timer(snap, pid, tid),
        }
    }

    /// A delete happens at once; Undo merges the removed rows back by id for a few seconds.
    fn offer_undo(&mut self, what: String, projects: Vec<Project>, tasks: Vec<Task>, records: Vec<Record>) {
        self.undo = Some(Undo {
            text: format!("Deleted {what}."),
            rows: json!({ "version": 2, "projects": projects, "tasks": tasks, "records": records }),
            until: Instant::now() + Duration::from_secs(UNDO_SECONDS),
        });
    }

    fn undo_delete(&mut self) {
        if let Some(u) = self.undo.take() {
            let r = self.store.import(&u.rows, true);
            self.api(r);
        }
    }

    fn export_backup(&mut self) {
        let r = self.store.export();
        let Some(b) = self.api(r) else { return };
        let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).set_file_name("productivity-backup.json").save_file() else { return };
        if let Err(e) = std::fs::write(&path, store::backup_text(&b)) {
            self.dialog = Some(Dialog::Alert(format!("Could not write {}: {e}", path.display())));
        }
    }

    fn pick_import(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file() else { return };
        let parsed = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        self.dialog = Some(match parsed {
            Some(payload) => Dialog::Import { payload },
            None => Dialog::Alert("Not a JSON file.".into()),
        });
    }

    /// Once a second: pick up changes from the MCP server or another window, end countdowns, sound.
    fn tick(&mut self, ctx: &egui::Context) {
        let before = running(self.store.data()).cloned();
        self.store.sync();
        if let Some(r) = before {
            if let Some(pe) = r.planned_end {
                let ended = running(self.store.data()).is_none_or(|x| x.id != r.id);
                if ended && pe <= now() && self.countdown_done.as_deref() != Some(r.id.as_str()) {
                    self.countdown_done = Some(r.id.clone());
                    sound::chime();
                    ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
                }
            }
        }
        let want = self.prefs.tick && running(self.store.data()).is_some();
        self.sound.sync_tick(want);
        if self.undo.as_ref().is_some_and(|u| Instant::now() >= u.until) {
            self.undo = None;
        }
    }

    fn apply_theme(&mut self, ctx: &egui::Context) {
        let dark = match self.prefs.theme.as_str() {
            "light" => false,
            "dark" => true,
            _ => ctx.system_theme().map(|t| t == egui::Theme::Dark).unwrap_or(true),
        };
        self.pal = Pal::new(dark, &self.prefs.accent);
        if self.applied != Some(self.pal) {
            ctx.set_theme(if dark { egui::Theme::Dark } else { egui::Theme::Light });
            theme::apply(ctx, &self.pal);
            self.applied = Some(self.pal);
        }
    }

    fn set_view(&mut self, v: View) {
        self.view = v;
        self.project_id = None;
    }

    fn top_bar(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        column(ui, COLUMN, |ui| {
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                if self.view == View::Projects && self.project_id.is_some() && icon_button(ui, &pal, Icon::Back, false, "Back").clicked() {
                    self.project_id = None;
                }
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label(egui::RichText::new("Productivity ").font(mono_medium(20.0)).color(pal.text));
                        ui.label(egui::RichText::new("Tracker").font(mono_medium(20.0)).color(pal.accent_ink));
                    });
                    let g = label_galley(ui, &format!("version {APP_VERSION}"), pal.muted);
                    let (r, _) = ui.allocate_exact_size(g.size() * 0.85, Sense::hover());
                    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, format!("VERSION {}", APP_VERSION.to_uppercase()), mono(9.0), pal.muted);
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if icon_button(ui, &pal, Icon::Sliders, false, "Settings").clicked() {
                        self.dialog = Some(Dialog::Settings);
                    }
                    if icon_button(ui, &pal, Icon::Timer, self.prefs.tick, "Ticking sound while a timer runs").clicked() {
                        let t = !self.prefs.tick;
                        self.set_pref(|p| p.tick = t);
                    }
                });
            });
            ui.add_space(4.0);
            // Tabs: equal widths, accent underline on the active one.
            let w = ui.available_width();
            let (row, _) = ui.allocate_exact_size(vec2(w, 40.0), Sense::hover());
            let tw = w / VIEWS.len() as f32;
            for (i, (v, name, icon)) in VIEWS.iter().enumerate() {
                let r = Rect::from_min_size(pos2(row.left() + tw * i as f32, row.top()), vec2(tw, row.height()));
                let resp = ui.interact(r, ui.scope_id().with(("tab", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                let active = self.view == *v;
                let c = if active || resp.hovered() { pal.text } else { pal.muted };
                // Icon, 8-pixel gap, name: centred together, as in the web tabs.
                let g = label_galley(ui, name, c);
                let total = 16.0 + 8.0 + g.size().x;
                let left = r.center().x - total / 2.0;
                icons::paint_at(ui.painter(), pos2(left + 8.0, r.center().y), 16.0, *icon, c);
                ui.painter().galley(pos2(left + 24.0, r.center().y - g.size().y / 2.0), g, c);
                if active {
                    ui.painter().rect_filled(Rect::from_min_max(pos2(r.left(), r.bottom() - 2.0), r.right_bottom()), 0.0, pal.accent);
                }
                if resp.clicked() {
                    self.set_view(*v);
                }
            }
        });
    }

    fn run_bar(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        let Some(r) = &snap.running else { return };
        let pal = self.pal;
        column(ui, COLUMN - 24.0, |ui| {
            egui::Frame::new()
                .fill(pal.surface)
                .stroke(Stroke::new(1.0, pal.border_strong))
                .inner_margin(egui::Margin::symmetric(14, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        dot(ui, snap.color(&r.project_id), 10.0);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let pn = snap.proj(&r.project_id).map(|p| p.name.clone()).unwrap_or("?".into());
                            ui.add(egui::Label::new(egui::RichText::new(pn).font(sans_semi(14.0)).color(pal.text)).truncate());
                            let tn = r.task_id.as_ref().and_then(|t| snap.task(t)).map(|t| t.name.clone()).unwrap_or("No task".into());
                            ui.add(egui::Label::new(egui::RichText::new(tn).font(mono(12.0)).color(pal.muted)).truncate());
                        });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::click());
                            ui.painter().rect_filled(rect, 0.0, pal.invert_bg);
                            stop_icon(ui.painter(), rect.center(), 14.0, pal.invert_fg);
                            if resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Stop").clicked() {
                                self.stop_timer();
                            }
                            let (text, low) = match r.planned_end {
                                Some(pe) => (fmt_clock(pe - snap.now), pe - snap.now < 60),
                                None => (fmt_clock(snap.now - r.start), false),
                            };
                            ui.label(egui::RichText::new(text).font(mono_medium(20.0)).color(if low { pal.danger } else { pal.accent2 }));
                            if r.planned_end.is_some() {
                                let (ir, resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                                icons::paint(ui.painter(), ir, Icon::Hourglass, pal.muted);
                                resp.on_hover_text("Countdown");
                            }
                        });
                    });
                });
        });
    }

    fn undo_bar(&mut self, ui: &mut egui::Ui) {
        let Some(u) = &self.undo else { return };
        let pal = self.pal;
        let text = u.text.clone();
        let mut undo = false;
        column(ui, COLUMN - 24.0, |ui| {
            egui::Frame::new().fill(pal.invert_bg).inner_margin(egui::Margin::symmetric(14, 10)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(text).color(pal.invert_fg));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let st = BoxStyle {
                            fill: Color32::TRANSPARENT,
                            stroke: pal.invert_fg,
                            color: pal.invert_fg,
                            hover_fill: Color32::from_rgba_unmultiplied(128, 128, 128, 64),
                            hover_stroke: pal.invert_fg,
                            hover_color: pal.invert_fg,
                            dashed: false,
                        };
                        undo = boxed(ui, "Undo", vec2(10.0, 6.0), None, &st).clicked();
                    });
                });
            });
        });
        if undo {
            self.undo_delete();
        }
    }

    /// Single keys with no modifier, ignored while typing in a field and while a dialog is open.
    fn keys(&mut self, ctx: &egui::Context, snap: &Snap) {
        if ctx.egui_wants_keyboard_input() {
            return;
        }
        let (pressed, question) = ctx.input(|i| {
            let plain = !i.modifiers.command && !i.modifiers.ctrl && !i.modifiers.alt;
            let keys = [
                Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::N, Key::A, Key::R, Key::S, Key::M, Key::ArrowLeft, Key::ArrowRight, Key::Escape, Key::Comma,
            ];
            let k = if plain { keys.into_iter().find(|k| i.key_pressed(*k)) } else { None };
            let q = i.events.iter().any(|e| matches!(e, egui::Event::Text(t) if t == "?"));
            (k, q)
        });
        if self.dialog.is_some() {
            if question && matches!(self.dialog, Some(Dialog::Shortcuts)) {
                self.dialog = None;
            }
            return;
        }
        if question {
            self.dialog = Some(Dialog::Shortcuts);
            return;
        }
        let Some(k) = pressed else { return };
        match k {
            Key::Num1 => self.set_view(View::Projects),
            Key::Num2 => self.set_view(View::Reports),
            Key::Num3 => self.set_view(View::Timeline),
            Key::Num4 => self.set_view(View::Calendar),
            Key::N => self.dialog = Some(Dialog::new_project(snap)),
            Key::A => {
                if let (View::Projects, Some(pid)) = (self.view, self.project_id.clone()) {
                    self.dialog = Some(Dialog::new_task(pid, None));
                }
            }
            Key::R => self.open_record_dialog(snap, None, None),
            Key::S => {
                // Stop what runs; otherwise start the open project, or the project of the most recent record.
                if snap.running.is_some() {
                    self.stop_timer();
                } else {
                    let pid = self
                        .project_id
                        .clone()
                        .filter(|_| self.view == View::Projects)
                        .or_else(|| snap.records.first().map(|r| r.project_id.clone()));
                    if let Some(pid) = pid.filter(|p| snap.proj(p).is_some()) {
                        self.start_timer(snap, &pid, None);
                    }
                }
            }
            Key::M => {
                let m = if self.prefs.countdown() { "stopwatch" } else { "countdown" };
                self.set_pref(|p| p.mode = m.into());
            }
            Key::ArrowLeft if self.view == View::Calendar => self.cal_month = add_months(self.cal_month, -1),
            Key::ArrowRight if self.view == View::Calendar => self.cal_month = add_months(self.cal_month, 1),
            Key::Escape => {
                if self.view == View::Projects {
                    self.project_id = None;
                }
            }
            Key::Comma => self.dialog = Some(Dialog::Settings),
            _ => {}
        }
    }

    /// r: record to edit, or none to add. defaults: start and end for a new record.
    fn open_record_dialog(&mut self, snap: &Snap, r: Option<&Record>, defaults: Option<(i64, i64)>) {
        let pid = r
            .map(|r| r.project_id.clone())
            .or_else(|| self.project_id.clone())
            .or_else(|| snap.projects.iter().find(|p| p.archived == 0).map(|p| p.id.clone()));
        let Some(pid) = pid else {
            self.dialog = Some(Dialog::new_project(snap));
            return;
        };
        let start = r.map(|r| r.start).or(defaults.map(|d| d.0)).unwrap_or(snap.now - 3600);
        let end = r.and_then(|r| r.end).or(defaults.map(|d| d.1)).unwrap_or(snap.now);
        self.dialog = Some(Dialog::Record {
            id: r.map(|r| r.id.clone()),
            running: r.is_some_and(|r| r.end.is_none()),
            original: r.cloned(),
            project_id: pid,
            task_id: r.and_then(|r| r.task_id.clone()),
            start: to_input(start),
            end: to_input(end),
            error: None,
        });
    }
}

/// A 36-pixel square button with a 20-pixel icon: muted, bordered on hover, accent when active.
fn icon_button(ui: &mut egui::Ui, pal: &Pal, icon: Icon, active: bool, tip: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
    let hov = resp.hovered();
    let (color, border) = if active {
        (pal.accent_ink, pal.accent)
    } else if hov {
        (pal.text, pal.border)
    } else {
        (pal.muted, Color32::TRANSPARENT)
    };
    if border != Color32::TRANSPARENT {
        ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, border), StrokeKind::Inside);
    }
    icons::paint_at(ui.painter(), rect.center(), 20.0, icon, color);
    resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip)
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.apply_theme(&ctx);
        self.tick(&ctx);
        let snap = self.snapshot();
        let pal = self.pal;

        egui::Panel::top("top")
            .frame(egui::Frame::new().fill(pal.bg).stroke(Stroke::NONE))
            .show(ui, |ui| {
                self.top_bar(ui);
                let r = ui.max_rect();
                ui.painter().line_segment([pos2(r.left(), r.bottom()), pos2(r.right(), r.bottom())], Stroke::new(1.0, pal.border_strong));
            });
        if self.undo.is_some() {
            egui::Panel::bottom("undo")
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(egui::Margin { left: 0, right: 0, top: 4, bottom: if snap.running.is_some() { 4 } else { 12 } }))
                .show(ui, |ui| self.undo_bar(ui));
        }
        if snap.running.is_some() {
            egui::Panel::bottom("run")
                .frame(egui::Frame::new().fill(pal.bg).inner_margin(egui::Margin { left: 0, right: 0, top: 6, bottom: 12 }))
                .show(ui, |ui| self.run_bar(ui, &snap));
        }
        egui::CentralPanel::no_frame().frame(egui::Frame::new().fill(pal.bg)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                column(ui, COLUMN - 32.0, |ui| {
                    ui.add_space(10.0);
                    match self.view {
                        View::Projects => self.projects_view(ui, &snap),
                        View::Reports => self.reports_view(ui, &snap),
                        View::Timeline => self.timeline_view(ui, &snap),
                        View::Calendar => self.calendar_view(ui, &snap),
                    }
                    ui.add_space(30.0);
                });
            });
        });
        self.show_dialog(&ctx, &snap);
        self.keys(&ctx, &snap);
        self.take_shot(&ctx);
        ctx.request_repaint_after(Duration::from_millis(if snap.running.is_some() { 250 } else { 1000 }));
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.pal.bg.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self) {
        self.sound.sync_tick(false);
    }
}

use crate::store::running;

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, project: &str, parent: Option<&str>) -> Task {
        Task { id: id.into(), project_id: project.into(), parent_id: parent.map(str::to_string), name: id.into(), completed: 0, created: 0, estimate: None, target_day: None, deadline: None, category: None }
    }

    #[test]
    fn parent_choices_leave_out_the_own_subtree_and_parents_that_would_make_a_fourth_level() {
        // P: a > b, x > y > z.  Q: qa > qb.
        let tasks = vec![
            task("a", "P", None), task("b", "P", Some("a")),
            task("x", "P", None), task("y", "P", Some("x")), task("z", "P", Some("y")),
            task("qa", "Q", None), task("qb", "Q", Some("qa")),
        ];
        let snap = Snap { projects: vec![], tasks, running: None, now: 0, records: vec![] };
        let ids = |id: &str, pid: &str| -> Vec<String> { snap.parent_choices(id, pid).into_iter().map(|(t, _)| t.id).collect() };
        assert_eq!(ids("a", "P"), ["x"], "a and b fit under x only");
        assert_eq!(ids("b", "P"), ["a", "x", "y"]);
        assert_eq!(ids("z", "P"), ["a", "b", "x", "y"]);
        assert!(ids("x", "P").is_empty(), "three levels fit at the top level only");
        assert_eq!(ids("a", "Q"), ["qa"]);
        assert_eq!(ids("b", "Q"), ["qa", "qb"]);
        assert!(ids("x", "Q").is_empty());
    }
}
