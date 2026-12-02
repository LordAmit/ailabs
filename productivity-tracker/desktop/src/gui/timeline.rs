//! Timeline: records by day, newest first, a record crossing midnight listed under both days.

use std::collections::BTreeMap;

use chrono::{Duration, NaiveDate};
use eframe::egui::{self, Align, Layout};

use super::dialogs::Dialog;
use super::widgets::*;
use super::{App, Snap};
use crate::model::Record;
use crate::timeutil::*;

impl App {
    pub(super) fn timeline_view(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        let pal = self.pal;
        let from = midnight(today() - Duration::days(self.timeline_days - 1));
        let recs = snap.records_in(from, snap.now + 86400);
        if snap.projects.is_empty() {
            empty_text(ui, &pal, "Create a project first.");
            ui.vertical_centered(|ui| {
                if btn(ui, &pal, "+ New project").clicked() {
                    self.dialog = Some(Dialog::new_project(snap));
                }
            });
            return;
        }
        if recs.is_empty() {
            empty_text(ui, &pal, &format!("Nothing tracked in the last {} days.\nStart a timer from Projects, or", self.timeline_days));
            ui.vertical_centered(|ui| {
                if btn(ui, &pal, "+ Add record").clicked() {
                    self.open_record_dialog(snap, None, None);
                }
            });
            return;
        }
        let mut by_day: BTreeMap<NaiveDate, Vec<(Record, Segment)>> = BTreeMap::new();
        for r in &recs {
            for s in segments(r, snap.now) {
                if s.end <= from {
                    continue;
                }
                by_day.entry(s.day).or_default().push((r.clone(), s));
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            if link(ui, &pal, "+ Add record").clicked() {
                self.open_record_dialog(snap, None, None);
            }
        });
        for (day, mut list) in by_day.into_iter().rev() {
            list.sort_by(|a, b| b.1.start.cmp(&a.1.start));
            let total: i64 = list.iter().map(|(_, s)| s.end - s.start).sum();
            section_title(ui, &pal, &fmt_day(day), Some(&fmt_dur(total as f64)), None);
            for (r, s) in &list {
                if self.rec_line(ui, snap, r, Some(s)).clicked() {
                    self.open_record_dialog(snap, Some(r), None);
                }
            }
        }
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            if btn(ui, &pal, "Show earlier").clicked() {
                self.timeline_days += 14;
            }
        });
    }
}
