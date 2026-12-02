//! Reports: totals for a period, daily stacked chart, last 8 weeks, hours of the day, by project.

use chrono::{Datelike, Duration};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke};

use super::theme::Pal;
use super::widgets::*;
use super::{App, Snap};
use crate::report::{self, PERIODS};
use crate::timeutil::*;

struct Series {
    color: Color32,
    values: Vec<f64>,
}

impl App {
    pub(super) fn reports_view(&mut self, ui: &mut egui::Ui, snap: &Snap) {
        let pal = self.pal;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for (k, l) in PERIODS {
                if chip(ui, &pal, l, self.report_period == k).clicked() {
                    self.report_period = k.to_string();
                }
            }
        });
        ui.add_space(8.0);

        let kind = self.report_period.clone();
        let (from, to) = report::period_range(&kind);
        let recs = snap.records_in(from, to);
        let segs = report::clip(&recs, from, to, snap.now);
        let total: i64 = segs.iter().map(|s| s.secs()).sum();
        let mut day_keys: Vec<_> = segs.iter().map(|s| s.day).collect();
        day_keys.sort();
        day_keys.dedup();
        let by_proj = report::by_project(&segs);

        // Stat strip.
        card(ui, &pal, |ui| {
            let w = ui.available_width();
            let (r, _) = ui.allocate_exact_size(vec2(w, 54.0), Sense::hover());
            let cw = w / 3.0;
            let per_day = if day_keys.is_empty() { "0m".to_string() } else { fmt_dur(total as f64 / day_keys.len() as f64) };
            for (i, (big, small)) in [(fmt_dur(total as f64), "tracked"), (day_keys.len().to_string(), "active days"), (per_day, "per active day")].iter().enumerate() {
                let x = r.left() + cw * (i as f32 + 0.5);
                ui.painter().text(pos2(x, r.top() + 6.0), Align2::CENTER_TOP, big, display(20.0), pal.text);
                let g = label_galley(ui, small, pal.muted);
                ui.painter().galley(pos2(x - g.size().x / 2.0, r.top() + 36.0), g, pal.muted);
                if i > 0 {
                    ui.painter().line_segment([pos2(r.left() + cw * i as f32, r.top()), pos2(r.left() + cw * i as f32, r.bottom())], Stroke::new(1.0, pal.border));
                }
            }
        });

        // Daily stacked chart: the period's days; for all time, the last 14 days.
        let t = today();
        let (d_from, d_to) = if kind == "all" { (t - Duration::days(13), t + Duration::days(1)) } else { report::period_days(&kind, t) };
        let mut days = Vec::new();
        let mut d = d_from;
        while d < d_to {
            days.push(d);
            d += Duration::days(1);
        }
        let series: Vec<Series> = by_proj
            .iter()
            .map(|(pid, _)| Series {
                color: snap.color(pid),
                values: days.iter().map(|day| segs.iter().filter(|s| s.day == *day && &s.project_id == pid).map(|s| s.secs()).sum::<i64>() as f64 / 3600.0).collect(),
            })
            .collect();
        let labels: Vec<String> = days.iter().map(|d| if days.len() > 10 { d.day().to_string() } else { d.format("%a").to_string() }).collect();
        section_title(ui, &pal, "Daily", None, None);
        card(ui, &pal, |ui| {
            bar_chart(ui, &pal, &labels, &series);
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                for (pid, _) in &by_proj {
                    dot(ui, snap.color(pid), 10.0);
                    let name = snap.proj(pid).map(|p| p.name.clone()).unwrap_or_default();
                    ui.label(egui::RichText::new(name).size(12.0).color(pal.muted));
                    ui.add_space(6.0);
                }
            });
        });

        // Last 8 weeks, whatever the period.
        let week0 = start_of_week(t);
        let weeks: Vec<_> = (0..8).rev().map(|i| week0 - Duration::days(7 * i)).collect();
        let w_recs = snap.records_in(midnight(weeks[0]), snap.now + 1);
        let week_vals: Vec<f64> = weeks
            .iter()
            .map(|w| {
                let (a, b) = (midnight(*w), midnight(*w + Duration::days(7)));
                w_recs.iter().map(|r| (r.end.unwrap_or(snap.now).min(b) - r.start.max(a)).max(0)).sum::<i64>() as f64 / 3600.0
            })
            .collect();
        let week_labels: Vec<String> = weeks.iter().map(|w| format!("{}/{}", w.month(), w.day())).collect();
        section_title(ui, &pal, "Weekly (last 8 weeks)", None, None);
        card(ui, &pal, |ui| bar_chart(ui, &pal, &week_labels, &[Series { color: pal.accent, values: week_vals }]));

        // Hours of the day.
        let hours = report::by_hour(&segs);
        let best = (0..24).max_by(|a, b| hours[*a].partial_cmp(&hours[*b]).unwrap_or(std::cmp::Ordering::Equal).then(b.cmp(a))).unwrap_or(0);
        let peak = (total > 0).then(|| format!("peak {best:02}:00\u{2013}{:02}:00", best + 1));
        section_title(ui, &pal, "Most productive hours", peak.as_deref(), None);
        let hour_labels: Vec<String> = (0..24).map(|i| if i % 3 == 0 { i.to_string() } else { String::new() }).collect();
        card(ui, &pal, |ui| bar_chart(ui, &pal, &hour_labels, &[Series { color: pal.accent2, values: hours.to_vec() }]));

        // By project.
        section_title(ui, &pal, "By project", None, None);
        card(ui, &pal, |ui| {
            if by_proj.is_empty() {
                ui.label(egui::RichText::new("No data in this period.").color(pal.muted));
            }
            for (pid, secs) in &by_proj {
                let pct = *secs as f64 / total as f64;
                let name = snap.proj(pid).map(|p| p.name.clone()).unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(name).size(12.0).color(pal.text));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!("{} \u{b7} {}%", fmt_dur(*secs as f64), (pct * 100.0).round())).font(mono(12.0)).color(pal.muted));
                    });
                });
                let w = ui.available_width();
                let (r, _) = ui.allocate_exact_size(vec2(w, 6.0), Sense::hover());
                ui.painter().rect_filled(r, 0.0, pal.surface2);
                ui.painter().rect_filled(Rect::from_min_size(r.min, vec2(w * pct as f32, 6.0)), 0.0, snap.color(pid));
                ui.add_space(6.0);
            }
        });
    }
}

/// Stacked bar chart, values in hours, with four grid lines. Hovering a bar shows its value.
fn bar_chart(ui: &mut egui::Ui, pal: &Pal, labels: &[String], series: &[Series]) {
    let w = ui.available_width();
    let h = (w * 180.0 / 480.0).clamp(140.0, 220.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
    let p = ui.painter();
    let (pad_l, pad_b, pad_t) = (34.0, 22.0, 8.0);
    let n = labels.len().max(1);
    let totals: Vec<f64> = (0..n).map(|i| series.iter().map(|s| s.values.get(i).copied().unwrap_or(0.0)).sum()).collect();
    let max = totals.iter().cloned().fold(1.0, f64::max) * 1.1;
    let cw = (w - pad_l - 6.0) / n as f32;
    let bw = (cw * 0.62).max(2.0);
    let y = |v: f64| rect.top() + pad_t + (h - pad_t - pad_b) * (1.0 - (v / max) as f32);
    for i in 0..=4 {
        let v = max / 4.0 * i as f64;
        let yy = y(v);
        p.line_segment([pos2(rect.left() + pad_l, yy), pos2(rect.right() - 4.0, yy)], Stroke::new(1.0, pal.border));
        let txt = if v >= 10.0 { format!("{}h", v.round()) } else { format!("{v:.1}h") };
        p.text(pos2(rect.left() + pad_l - 6.0, yy), Align2::RIGHT_CENTER, txt, mono(10.0), pal.muted);
    }
    let hover = resp.hover_pos();
    let mut hover_text = None;
    for (i, lab) in labels.iter().enumerate() {
        let x = rect.left() + pad_l + cw * i as f32 + (cw - bw) / 2.0;
        let mut acc = 0.0;
        for s in series {
            let v = s.values.get(i).copied().unwrap_or(0.0);
            if v <= 0.0 {
                continue;
            }
            let (y1, y0) = (y(acc + v), y(acc));
            let bar = Rect::from_min_max(pos2(x, y1), pos2(x + bw, y0.max(y1 + 1.0)));
            p.rect_filled(bar, 2.0, s.color);
            if hover.is_some_and(|h| bar.contains(h)) {
                hover_text = Some(format!("{v:.2}h"));
            }
            acc += v;
        }
        if !lab.is_empty() {
            p.text(pos2(x + bw / 2.0, rect.bottom() - 6.0), Align2::CENTER_BOTTOM, lab, mono(10.0), pal.muted);
        }
    }
    if let Some(t) = hover_text {
        resp.on_hover_text_at_pointer(t);
    }
}
