//! Calendar: a month grid with each day's total and project dots, and the selected day's records.

use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{self, pos2, vec2, Align2, CursorIcon, Rect, Sense, Stroke, StrokeKind};

use super::icons::{self, Icon};
use super::widgets::*;
use super::{App, Snap};
use crate::timeutil::*;

impl App {
    pub(super) fn calendar_view(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        let pal = self.pal;
        let m = self.cal_month;
        let grid_start = start_of_week(m);
        let grid_end = grid_start + Duration::days(42);
        let recs = snap.records_in(midnight(grid_start), midnight(grid_end));
        let mut day_total: HashMap<NaiveDate, i64> = HashMap::new();
        let mut day_projects: HashMap<NaiveDate, Vec<String>> = HashMap::new();
        for r in &recs {
            for s in segments(r, snap.now) {
                *day_total.entry(s.day).or_default() += s.end - s.start;
                let v = day_projects.entry(s.day).or_default();
                if !v.contains(&r.project_id) {
                    v.push(r.project_id.clone());
                }
            }
        }
        let month_total: i64 = day_total.iter().filter(|(d, _)| d.year() == m.year() && d.month() == m.month()).map(|(_, v)| v).sum();
        let t = today();

        // Head: previous, month and total, next.
        let w = ui.available_width();
        let (head, _) = ui.allocate_exact_size(vec2(w, 44.0), Sense::hover());
        let arrow = |ui: &mut egui::Ui, rect: Rect, icon: Icon, id: &str, tip: &str| -> bool {
            let r = ui.interact(rect, ui.scope_id().with(id), Sense::click()).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(tip);
            if r.hovered() {
                ui.painter().rect_stroke(rect, 0.0, Stroke::new(1.0, pal.border), StrokeKind::Inside);
            }
            icons::paint_at(ui.painter(), rect.center(), 20.0, icon, if r.hovered() { pal.text } else { pal.muted });
            r.clicked()
        };
        if arrow(ui, Rect::from_min_size(head.min + vec2(0.0, 4.0), vec2(36.0, 36.0)), Icon::Prev, "prevM", "Previous month") {
            self.cal_month = add_months(m, -1);
        }
        if arrow(ui, Rect::from_min_size(pos2(head.right() - 36.0, head.top() + 4.0), vec2(36.0, 36.0)), Icon::Next, "nextM", "Next month") {
            self.cal_month = add_months(m, 1);
        }
        ui.painter().text(pos2(head.center().x, head.top() + 4.0), Align2::CENTER_TOP, m.format("%B %Y").to_string(), display(17.0), pal.text);
        ui.painter().text(pos2(head.center().x, head.top() + 26.0), Align2::CENTER_TOP, format!("{} this month", fmt_dur(month_total as f64)), sans(12.0), pal.muted);
        ui.add_space(6.0);

        // Grid: weekday row, then six weeks. One-pixel gaps show the border colour.
        let cell = ((w - 8.0) / 7.0).floor();
        let gw = cell * 7.0 + 8.0;
        let left = ui.cursor().left() + (w - gw) / 2.0;
        let (grid, _) = ui.allocate_exact_size(vec2(w, 26.0 + 6.0 * (cell + 1.0) + 1.0), Sense::hover());
        let p = ui.painter().clone();
        let outer = Rect::from_min_size(pos2(left, grid.top()), vec2(gw, grid.height()));
        p.rect_filled(outer, 0.0, pal.border);
        for (i, name) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
            let r = Rect::from_min_size(pos2(left + 1.0 + i as f32 * (cell + 1.0), grid.top() + 1.0), vec2(cell, 24.0));
            p.rect_filled(r, 0.0, pal.bg);
            let g = label_galley(ui, name, pal.muted);
            p.galley(r.center() - g.size() / 2.0, g, pal.muted);
        }
        for i in 0..42 {
            let d = grid_start + Duration::days(i);
            let (row, col) = (i / 7, i % 7);
            let r = Rect::from_min_size(
                pos2(left + 1.0 + col as f32 * (cell + 1.0), grid.top() + 26.0 + row as f32 * (cell + 1.0)),
                vec2(cell, cell),
            );
            let resp = ui.interact(r, ui.scope_id().with(("day", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            let sel = d == self.cal_selected;
            let other = d.month() != m.month();
            let bg = if sel { pal.accent } else if resp.hovered() { pal.surface2 } else { pal.surface };
            p.rect_filled(r, 0.0, bg);
            if d == t && !sel {
                p.rect_stroke(r, 0.0, Stroke::new(2.0, pal.accent), StrokeKind::Inside);
            }
            let fg = if sel { pal.on_accent } else if other { pal.muted.gamma_multiply(0.5) } else { pal.text };
            let small = if sel { pal.on_accent } else if other { pal.muted.gamma_multiply(0.5) } else { pal.muted };
            let total = day_total.get(&d).copied().unwrap_or(0);
            let dots = day_projects.get(&d).cloned().unwrap_or_default();
            let lines = 1.0 + (total > 0) as i32 as f32 * 0.8 + (!dots.is_empty()) as i32 as f32 * 0.4;
            let mut y = r.center().y - lines * 8.0;
            p.text(pos2(r.center().x, y), Align2::CENTER_TOP, d.day().to_string(), sans(13.0), fg);
            y += 17.0;
            if total > 0 {
                p.text(pos2(r.center().x, y), Align2::CENTER_TOP, fmt_dur(total as f64), mono(9.0), small);
                y += 13.0;
            }
            let n = dots.len().min(4) as f32;
            for (k, pid) in dots.iter().take(4).enumerate() {
                let x = r.center().x - (n * 6.0 - 2.0) / 2.0 + k as f32 * 6.0;
                p.rect_filled(Rect::from_min_size(pos2(x, y + 1.0), vec2(4.0, 4.0)), 0.0, snap.color(pid));
            }
            if resp.clicked() {
                self.cal_selected = d;
            }
        }

        // The selected day's rows show that day's segment only, matching the total above them.
        let sel = self.cal_selected;
        let mut rows: Vec<_> = recs.iter().flat_map(|r| segments(r, snap.now).into_iter().filter(|s| s.day == sel).map(move |s| (r.clone(), s))).collect();
        rows.sort_by(|a, b| b.1.start.cmp(&a.1.start));
        let title = format!("{} \u{b7} {}", fmt_day(sel), fmt_dur(day_total.get(&sel).copied().unwrap_or(0) as f64));
        if section_title(ui, &pal, &title, None, Some("+ Add record")) {
            // Pre-fill the selected day: 09:00 to 10:00, or the last hour if the day is today.
            let defaults = (sel != t).then(|| (midnight(sel) + 9 * 3600, midnight(sel) + 10 * 3600));
            self.open_record_dialog(snap, None, defaults);
        }
        if rows.is_empty() {
            ui.label(egui::RichText::new("Nothing tracked.").color(pal.muted));
        }
        for (r, s) in &rows {
            if self.rec_line(ui, snap, r, Some(s)).clicked() {
                self.open_record_dialog(snap, Some(r), None);
            }
        }
    }
}
