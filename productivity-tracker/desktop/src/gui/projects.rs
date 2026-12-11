//! Projects: the list with today's time, and one project's detail with tasks and recent records.

use std::collections::HashMap;

use eframe::egui::{self, pos2, vec2, Align, Align2, Color32, CursorIcon, Layout, Rect, Sense, Stroke, StrokeKind};

use super::dialogs::Dialog;
use super::icons::Icon;
use super::widgets::*;
use super::{App, Snap};
use crate::model::*;
use crate::timeutil::*;

const PRESETS: [i64; 4] = [15, 25, 45, 60];

impl App {
    pub(super) fn projects_view(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        if let Some(pid) = self.project_id.clone() {
            match snap.proj(&pid).cloned() {
                Some(p) => return self.project_detail(ui, snap, &p),
                None => self.project_id = None,
            }
        }
        let pal = self.pal;
        if snap.projects.is_empty() {
            empty_text(ui, &pal, "No projects yet.");
            ui.vertical_centered(|ui| {
                if btn(ui, &pal, "+ New project").clicked() {
                    self.dialog = Some(Dialog::new_project(snap));
                }
                if !self.prefs.tour_seen {
                    ui.add_space(10.0);
                    if link(ui, &pal, "Take the tour").clicked() {
                        self.dialog = Some(Dialog::Tour(0));
                    }
                }
            });
            return;
        }
        let t = today();
        let mut today_secs: HashMap<&str, i64> = HashMap::new();
        for r in &snap.records {
            for s in segments(r, snap.now) {
                if s.day == t {
                    *today_secs.entry(r.project_id.as_str()).or_default() += s.end - s.start;
                }
            }
        }
        self.mode_row(ui);
        if add_card(ui, &pal, "+ New project").clicked() {
            self.dialog = Some(Dialog::new_project(snap));
        }
        let (active, archived): (Vec<&Project>, Vec<&Project>) = snap.projects.iter().partition(|p| p.archived == 0);
        for p in active {
            self.project_card(ui, snap, p, today_secs.get(p.id.as_str()).copied().unwrap_or(0));
        }
        if !archived.is_empty() {
            section_title(ui, &pal, "Archived", None, None);
            for p in archived {
                self.project_card(ui, snap, p, today_secs.get(p.id.as_str()).copied().unwrap_or(0));
            }
        }
    }

    /// One row of the project list: colour edge, name, today's time and open tasks, play button.
    fn project_card(&mut self, ui: &mut egui::Ui, snap: &Snap, p: &Project, today_secs: i64) {
        let pal = self.pal;
        let on = snap.running.as_ref().is_some_and(|r| r.project_id == p.id);
        let open = snap.tasks.iter().filter(|t| t.project_id == p.id && t.completed == 0).count();
        let w = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(vec2(w, 72.0), Sense::click());
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, pal.surface);
        painter.rect_stroke(rect, 0.0, Stroke::new(1.0, if resp.hovered() { pal.border_strong } else { pal.border }), StrokeKind::Inside);
        painter.rect_filled(Rect::from_min_size(rect.min, vec2(4.0, rect.height())), 0.0, super::theme::hex(&p.color));
        let play_rect = Rect::from_center_size(pos2(rect.right() - 14.0 - 21.0, rect.center().y), vec2(42.0, 42.0));
        let body = Rect::from_min_max(pos2(rect.left() + 18.0, rect.top()), pos2(play_rect.left() - 12.0, rect.bottom()));
        let cp = painter.with_clip_rect(body);
        cp.text(pos2(body.left(), rect.top() + 15.0), Align2::LEFT_TOP, &p.name, display(17.0), pal.text);
        let mut sub = format!("{} today", fmt_dur(today_secs as f64));
        if open > 0 {
            sub += &format!(" \u{b7} {open} open task{}", if open > 1 { "s" } else { "" });
        }
        cp.text(pos2(body.left(), rect.top() + 41.0), Align2::LEFT_TOP, sub, mono(12.0), pal.muted);
        let play = ui.interact(play_rect, ui.scope_id().with(("play", &p.id)), Sense::click());
        paint_play(ui, &pal, play_rect, on, pal.accent, play.hovered());
        if play.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if on { "Stop" } else { "Start" }).clicked() {
            self.toggle_play(snap, &p.id, None);
        } else if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.project_id = Some(p.id.clone());
        }
        ui.add_space(2.0);
    }

    /// Stopwatch or countdown chips; for countdown, the length chips and a custom field on the right.
    pub(super) fn mode_row(&mut self, ui: &mut egui::Ui) {
        let pal = self.pal;
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let cd = self.prefs.countdown();
            if chip_with_icon(ui, &pal, Icon::Timer, "Stopwatch", !cd).clicked() {
                self.set_pref(|p| p.mode = "stopwatch".into());
            }
            if chip_with_icon(ui, &pal, Icon::Hourglass, "Countdown", cd).clicked() {
                self.set_pref(|p| p.mode = "countdown".into());
            }
            if cd {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let custom = !PRESETS.contains(&self.prefs.minutes);
                    let field = egui::TextEdit::singleline(&mut self.min_input)
                        .hint_text("min")
                        .desired_width(48.0)
                        .font(mono(12.0))
                        .align(egui::Align2::CENTER_CENTER)
                        .text_color(if custom { pal.accent_ink } else { pal.text });
                    let r = ui.add(field).on_hover_text("Custom minutes");
                    if custom {
                        ui.painter().rect_stroke(r.rect, 0.0, Stroke::new(1.0, pal.accent), StrokeKind::Inside);
                    }
                    if r.lost_focus() {
                        if let Ok(v) = self.min_input.trim().parse::<i64>() {
                            if v > 0 {
                                let m = v.clamp(1, MAX_COUNTDOWN_MINUTES);
                                self.set_pref(|p| p.minutes = m);
                                self.min_input = m.to_string();
                            }
                        }
                    }
                    for m in PRESETS.iter().rev() {
                        if chip(ui, &pal, &m.to_string(), self.prefs.minutes == *m).clicked() {
                            let m = *m;
                            self.set_pref(|p| p.minutes = m);
                            self.min_input.clear();
                        }
                    }
                });
            }
        });
        ui.add_space(6.0);
    }

    fn project_detail(&mut self, ui: &mut egui::Ui, snap: &Snap, p: &Project) {
        let pal = self.pal;
        let week_from = midnight(start_of_week(today()));
        let recs: Vec<Record> = snap.records.iter().filter(|r| r.project_id == p.id).cloned().collect();
        let total: i64 = recs.iter().map(|r| duration(r, snap.now)).sum();
        let week: i64 = recs.iter().flat_map(|r| segments(r, snap.now)).filter(|s| s.start >= week_from).map(|s| s.end - s.start).sum();
        let tasks = snap.task_tree(&p.id);
        // Time per task, all time, with sub-task time rolled into the parent. own: the task's records only.
        let mut task_time: HashMap<String, i64> = HashMap::new();
        for r in &recs {
            if let Some(t) = &r.task_id {
                *task_time.entry(t.clone()).or_default() += duration(r, snap.now);
            }
        }
        let own = task_time.clone();
        for (t, _) in tasks.iter().rev() {
            if let Some(parent) = &t.parent_id {
                let v = task_time.get(&t.id).copied().unwrap_or(0);
                *task_time.entry(parent.clone()).or_default() += v;
            }
        }
        let on = snap.running.as_ref().is_some_and(|r| r.project_id == p.id && r.task_id.is_none());

        self.mode_row(ui);
        ui.add(egui::Label::new(egui::RichText::new(&p.name).font(mono_medium(16.0)).color(pal.text)).wrap());
        ui.add_space(6.0);

        // Coloured head: total, this week, play.
        let color = super::theme::hex(&p.color);
        let w = ui.available_width();
        let (head, _) = ui.allocate_exact_size(vec2(w, 84.0), Sense::hover());
        ui.painter().rect_filled(head, 0.0, color);
        ui.painter().text(pos2(head.left() + 16.0, head.top() + 20.0), Align2::LEFT_TOP, fmt_dur(total as f64), display_bold(32.0), Color32::WHITE);
        ui.painter().text(
            pos2(head.left() + 16.0, head.top() + 58.0),
            Align2::LEFT_TOP,
            format!("total \u{b7} {} this week", fmt_dur(week as f64)),
            mono(12.0),
            Color32::from_white_alpha(217),
        );
        let pr = Rect::from_center_size(pos2(head.right() - 16.0 - 21.0, head.center().y), vec2(42.0, 42.0));
        let play = ui.interact(pr, ui.scope_id().with("projPlay"), Sense::click());
        paint_play(ui, &pal, pr, on, Color32::from_black_alpha(77), play.hovered());
        if play.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            self.toggle_play(snap, &p.id, None);
        }
        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            if link(ui, &pal, "Edit").clicked() {
                self.dialog = Some(Dialog::Project { id: Some(p.id.clone()), name: p.name.clone(), color: p.color.clone() });
            }
            if link(ui, &pal, if p.archived == 1 { "Unarchive" } else { "Archive" }).clicked() {
                let r = self.store.update_project(&p.id, None, None, Some(p.archived == 0));
                self.api(r);
            }
            if link_colored(ui, "Delete", pal.danger, pal.danger).clicked() {
                let ts: Vec<Task> = snap.tasks.iter().filter(|t| t.project_id == p.id).cloned().collect();
                let n = recs.len();
                if { let r = self.store.delete_project(&p.id); self.api(r) }.is_some() {
                    self.project_id = None;
                    self.offer_undo(format!("\"{}\" with {n} record{}", p.name, if n == 1 { "" } else { "s" }), vec![p.clone()], ts, recs.clone());
                }
            }
        });

        if section_title(ui, &pal, "Tasks", None, Some("+ Add task")) {
            self.dialog = Some(Dialog::new_task(p.id.clone(), None));
        }
        if tasks.is_empty() {
            ui.label(egui::RichText::new("No task has been added yet.").color(pal.muted));
        }
        for (t, depth) in &tasks {
            self.task_row(ui, snap, p, t, *depth, task_time.get(&t.id).copied().unwrap_or(0), own.get(&t.id).copied().unwrap_or(0));
        }

        section_title(ui, &pal, "Recent", None, None);
        if recs.is_empty() {
            ui.label(egui::RichText::new("No recent records available.").color(pal.muted));
        }
        for r in recs.iter().take(20) {
            if self.rec_line(ui, snap, r, None).clicked() {
                self.open_record_dialog(snap, Some(r), None);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn task_row(&mut self, ui: &mut egui::Ui, snap: &Snap, p: &Project, t: &Task, depth: usize, time: i64, own: i64) {
        let pal = self.pal;
        let t_on = snap.running.as_ref().is_some_and(|r| r.task_id.as_deref() == Some(t.id.as_str()));
        let indent = 22.0 * (depth.saturating_sub(1)) as f32;
        ui.horizontal(|ui| {
            ui.add_space(indent);
            egui::Frame::new()
                .fill(pal.surface)
                .stroke(Stroke::new(1.0, pal.border))
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let mut done = t.completed == 1;
                        if ui.checkbox(&mut done, "").changed() {
                            let r = self.store.update_task(&t.id, None, Some(done), None, None, None);
                            self.api(r);
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let play = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                            paint_play(ui, &pal, play.0, t_on, super::theme::hex(&p.color), play.1.hovered());
                            if play.1.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(if t_on { "Stop" } else { "Start" }).clicked() {
                                self.toggle_play(snap, &p.id, Some(&t.id));
                            }
                            if depth < MAX_TASK_DEPTH && link_colored(ui, "+ Sub", pal.muted, pal.accent_ink).on_hover_text("Add a sub-task").clicked() {
                                self.dialog = Some(Dialog::new_task(p.id.clone(), Some(t.id.clone())));
                            }
                            if let Some(e) = t.estimate {
                                ui.label(egui::RichText::new(estimate_text(e, own).to_uppercase()).font(mono(11.0)).color(pal.muted)).on_hover_text("Estimate");
                            }
                            if time > 0 {
                                ui.label(egui::RichText::new(fmt_dur(time as f64)).font(mono(12.0)).color(pal.muted));
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                // The name, and under it the plan line when the task has a target day, deadline or category.
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 2.0;
                                    let mut name = egui::RichText::new(&t.name).color(if done { pal.muted } else { pal.text });
                                    if done {
                                        name = name.strikethrough();
                                    }
                                    let mut r = ui.add(egui::Label::new(name).truncate().sense(Sense::click()));
                                    if let Some(plan) = plan_text(t) {
                                        let line = egui::RichText::new(plan.to_uppercase()).font(mono(11.0)).color(pal.muted);
                                        r |= ui.add(egui::Label::new(line).truncate().sense(Sense::click()));
                                    }
                                    if r.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                                        self.dialog = Some(Dialog::edit_task(t));
                                    }
                                });
                            });
                        });
                    });
                });
        });
        ui.add_space(0.0);
    }

    /// A record row; with `seg`, only that day's part of the record.
    pub(super) fn rec_line(&mut self, ui: &mut egui::Ui, snap: &Snap, r: &Record, seg: Option<&Segment>) -> egui::Response {
        let pal = self.pal;
        let live = r.end.is_none() && seg.is_none_or(|s| s.last);
        let start = seg.map(|s| s.start).unwrap_or(r.start);
        let end = seg.map(|s| s.end).unwrap_or(r.end.unwrap_or(snap.now));
        let task = r.task_id.as_ref().and_then(|t| snap.task(t)).map(|t| format!("{} \u{b7} ", t.name)).unwrap_or_default();
        let sub = format!("{task}{} \u{2013} {}", fmt_time(start), if live { "now".to_string() } else { fmt_time(end) });
        let name = snap.proj(&r.project_id).map(|p| p.name.clone()).unwrap_or("?".into());
        rec_row(ui, &pal, RecRow { color: snap.color(&r.project_id), name: &name, sub, dur: fmt_dur((end - start) as f64), live })
    }
}
