//! Drawn controls in the web app's look: chips, plain and primary buttons, link buttons, play
//! buttons, section titles and record rows.

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CursorIcon, FontFamily, FontId, Galley, Layout, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::Arc;

pub use super::fonts::*;
use super::icons::{self, Icon};
use super::theme::Pal;

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// The small uppercase mono label text of tabs, chips, buttons and section titles.
pub fn label_galley(ui: &Ui, text: &str, color: Color32) -> Arc<Galley> {
    label_galley_ctx(ui.ctx(), text, color)
}

pub fn label_galley_ctx(ctx: &egui::Context, text: &str, color: Color32) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::default();
    job.append(
        &text.to_uppercase(),
        0.0,
        egui::TextFormat { font_id: mono_medium(11.0), color, extra_letter_spacing: 1.2, ..Default::default() },
    );
    ctx.fonts_mut(|f| f.layout_job(job))
}

pub struct BoxStyle {
    pub fill: Color32,
    pub stroke: Color32,
    pub color: Color32,
    pub hover_fill: Color32,
    pub hover_stroke: Color32,
    pub hover_color: Color32,
    pub dashed: bool,
}

/// A rectangle around a line of text, clickable. `width`: a fixed width, or the text's own.
pub fn boxed(ui: &mut Ui, text: &str, pad: Vec2, width: Option<f32>, st: &BoxStyle) -> Response {
    boxed_lead(ui, text, pad, width, st, 0.0)
}

/// `boxed` with `lead` pixels of room before the text, for an icon the caller paints.
fn boxed_lead(ui: &mut Ui, text: &str, pad: Vec2, width: Option<f32>, st: &BoxStyle, lead: f32) -> Response {
    let ctx = ui.ctx().clone();
    let galley = |c: Color32| label_galley_ctx(&ctx, text, c);
    let probe = galley(st.color);
    let size = vec2(width.unwrap_or(probe.size().x + lead + 2.0 * pad.x), probe.size().y + 2.0 * pad.y);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hov = resp.hovered();
    let p = ui.painter();
    p.rect_filled(rect, 0.0, if hov { st.hover_fill } else { st.fill });
    let stroke = Stroke::new(1.0, if hov { st.hover_stroke } else { st.stroke });
    if st.dashed && !hov {
        dashed_rect(p, rect, stroke);
    } else if stroke.color != Color32::TRANSPARENT {
        p.rect_stroke(rect, 0.0, stroke, StrokeKind::Inside);
    }
    let g = galley(if hov { st.hover_color } else { st.color });
    let pos = rect.center() - g.size() / 2.0 + vec2(lead / 2.0, 0.0);
    p.galley(pos, g, st.color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

fn dashed_rect(p: &egui::Painter, r: Rect, stroke: Stroke) {
    let r = r.shrink(0.5);
    let pts = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    for w in pts.windows(2) {
        p.add(egui::Shape::dashed_line(&[w[0], w[1]], stroke, 4.0, 3.0));
    }
}

pub fn chip(ui: &mut Ui, pal: &Pal, text: &str, active: bool) -> Response {
    chip_with_dot(ui, pal, text, active, None)
}

/// A chip, optionally with a small colour square before the text.
pub fn chip_with_dot(ui: &mut Ui, pal: &Pal, text: &str, active: bool, dot: Option<Color32>) -> Response {
    let st = chip_style(pal, active);
    let label = if dot.is_some() { format!("   {text}") } else { text.to_string() };
    let resp = boxed(ui, &label, vec2(12.0, 7.0), None, &st);
    if let Some(c) = dot {
        let r = Rect::from_center_size(pos2(resp.rect.left() + 16.0, resp.rect.center().y), vec2(8.0, 8.0));
        ui.painter().rect_filled(r, 0.0, c);
    }
    resp
}

/// A chip with a 13-pixel line icon and a 6-pixel gap before the text, as in the web chips.
pub fn chip_with_icon(ui: &mut Ui, pal: &Pal, icon: Icon, text: &str, active: bool) -> Response {
    let st = chip_style(pal, active);
    let resp = boxed_lead(ui, text, vec2(12.0, 7.0), None, &st, 19.0);
    let color = if resp.hovered() { st.hover_color } else { st.color };
    icons::paint_at(ui.painter(), pos2(resp.rect.left() + 12.0 + 6.5, resp.rect.center().y), 13.0, icon, color);
    resp
}

fn chip_style(pal: &Pal, active: bool) -> BoxStyle {
    if active {
        BoxStyle { fill: pal.accent, stroke: pal.accent, color: pal.on_accent, hover_fill: pal.accent, hover_stroke: pal.accent, hover_color: pal.on_accent, dashed: false }
    } else {
        BoxStyle { fill: Color32::TRANSPARENT, stroke: pal.border, color: pal.muted, hover_fill: Color32::TRANSPARENT, hover_stroke: pal.border_strong, hover_color: pal.text, dashed: false }
    }
}

pub fn btn(ui: &mut Ui, pal: &Pal, text: &str) -> Response {
    let st = BoxStyle { fill: Color32::TRANSPARENT, stroke: pal.border_strong, color: pal.text, hover_fill: pal.surface2, hover_stroke: pal.border_strong, hover_color: pal.text, dashed: false };
    boxed(ui, text, vec2(16.0, 10.0), None, &st)
}

pub fn btn_primary(ui: &mut Ui, pal: &Pal, text: &str) -> Response {
    let st = BoxStyle { fill: pal.invert_bg, stroke: pal.invert_bg, color: pal.invert_fg, hover_fill: pal.invert_bg.gamma_multiply(0.9), hover_stroke: pal.invert_bg, hover_color: pal.invert_fg, dashed: false };
    boxed(ui, text, vec2(16.0, 10.0), None, &st)
}

pub fn btn_danger(ui: &mut Ui, pal: &Pal, text: &str) -> Response {
    let st = BoxStyle { fill: Color32::TRANSPARENT, stroke: Color32::TRANSPARENT, color: pal.danger, hover_fill: pal.surface2, hover_stroke: Color32::TRANSPARENT, hover_color: pal.danger, dashed: false };
    boxed(ui, text, vec2(16.0, 10.0), None, &st)
}

/// Accent-coloured text button, underlined on hover.
pub fn link(ui: &mut Ui, pal: &Pal, text: &str) -> Response {
    link_colored(ui, text, pal.accent_ink, pal.accent_ink)
}

pub fn link_colored(ui: &mut Ui, text: &str, color: Color32, hover: Color32) -> Response {
    let g = label_galley(ui, text, color);
    let (rect, resp) = ui.allocate_exact_size(g.size() + vec2(0.0, 12.0), Sense::click());
    let hov = resp.hovered();
    let g = if hov { label_galley(ui, text, hover) } else { g };
    let pos = pos2(rect.left(), rect.center().y - g.size().y / 2.0);
    if hov {
        let y = pos.y + g.size().y + 1.0;
        ui.painter().line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0, hover));
    }
    ui.painter().galley(pos, g, color);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// The dashed "+ New project" box across the full width.
pub fn add_card(ui: &mut Ui, pal: &Pal, text: &str) -> Response {
    let st = BoxStyle { fill: Color32::TRANSPARENT, stroke: pal.border_strong, color: pal.text, hover_fill: pal.surface, hover_stroke: pal.border_strong, hover_color: pal.text, dashed: true };
    let w = ui.available_width();
    let r = boxed(ui, text, vec2(12.0, 12.0), Some(w), &st);
    ui.add_space(4.0);
    r
}

pub fn paint_play(ui: &Ui, pal: &Pal, rect: Rect, on: bool, fill: Color32, hovered: bool) {
    let p = ui.painter();
    let mut bg = if on { pal.accent2 } else { fill };
    if hovered {
        bg = bg.gamma_multiply(1.08);
    }
    p.rect_filled(rect, 0.0, bg);
    let s = rect.width() * if rect.width() < 38.0 { 0.44 } else { 0.43 };
    if on {
        stop_icon(p, rect.center(), s * 0.75, pal.on_accent);
    } else {
        play_icon(p, rect.center(), s, pal.on_accent);
    }
}

pub fn play_icon(p: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    let (w, h) = (s * 0.8, s);
    let pts = vec![pos2(c.x - w * 0.4, c.y - h / 2.0), pos2(c.x + w * 0.6, c.y), pos2(c.x - w * 0.4, c.y + h / 2.0)];
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

pub fn stop_icon(p: &egui::Painter, c: egui::Pos2, s: f32, color: Color32) {
    p.rect_filled(Rect::from_center_size(c, vec2(s, s)), 2.0, color);
}

/// "TASKS ............. + ADD TASK": a muted uppercase title with optional right-hand text and link.
/// Returns true when the link was clicked.
pub fn section_title(ui: &mut Ui, pal: &Pal, title: &str, right: Option<&str>, link_text: Option<&str>) -> bool {
    ui.add_space(16.0);
    let mut clicked = false;
    ui.horizontal(|ui| {
        let g = label_galley(ui, title, pal.muted);
        let (r, _) = ui.allocate_exact_size(g.size(), Sense::hover());
        ui.painter().galley(r.min, g, pal.muted);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if let Some(l) = link_text {
                clicked = link(ui, pal, l).clicked();
            }
            if let Some(t) = right {
                ui.label(egui::RichText::new(t).font(mono(12.0)).color(pal.text));
            }
        });
    });
    ui.add_space(4.0);
    clicked
}

/// A record row: colour bar, project name, task and times, duration. The whole row is clickable.
pub struct RecRow<'a> {
    pub color: Color32,
    pub name: &'a str,
    pub sub: String,
    pub dur: String,
    pub live: bool,
}

pub fn rec_row(ui: &mut Ui, pal: &Pal, row: RecRow) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 56.0), Sense::click());
    let p = ui.painter();
    p.rect_filled(rect, 0.0, pal.surface);
    p.rect_stroke(rect, 0.0, Stroke::new(1.0, if resp.hovered() { pal.border_strong } else { pal.border }), StrokeKind::Inside);
    p.rect_filled(Rect::from_min_size(rect.min + vec2(14.0, 12.0), vec2(4.0, rect.height() - 24.0)), 0.0, row.color);
    let dur_color = if row.live { pal.accent2 } else { pal.text };
    let dr = p.text(pos2(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, &row.dur, mono(13.0), dur_color);
    let body = Rect::from_min_max(pos2(rect.left() + 30.0, rect.top()), pos2(dr.left() - 12.0, rect.bottom()));
    let cp = p.with_clip_rect(body);
    cp.text(pos2(body.left(), rect.top() + 10.0), Align2::LEFT_TOP, row.name, sans_semi(14.0), pal.text);
    cp.text(pos2(body.left(), rect.top() + 30.0), Align2::LEFT_TOP, &row.sub, mono(12.0), pal.muted);
    ui.add_space(-ui.spacing().item_spacing.y + 6.0);
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

/// Text in the web app's empty-state style: muted, centred, italic.
pub fn empty_text(ui: &mut Ui, pal: &Pal, text: &str) {
    ui.add_space(40.0);
    ui.vertical_centered(|ui| {
        for line in text.lines() {
            ui.label(egui::RichText::new(line).font(serif(20.0)).color(pal.muted));
        }
    });
    ui.add_space(14.0);
}

/// A small coloured square.
pub fn dot(ui: &mut Ui, color: Color32, size: f32) {
    let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().rect_filled(r, 0.0, color);
}

/// A card: surface fill, hairline border, padding.
pub fn card<R>(ui: &mut Ui, pal: &Pal, add: impl FnOnce(&mut Ui) -> R) -> R {
    let r = egui::Frame::new()
        .fill(pal.surface)
        .stroke(Stroke::new(1.0, pal.border))
        .inner_margin(14)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner;
    ui.add_space(6.0);
    r
}

/// A column at most `max` wide, centred in the space available.
pub fn column<R>(ui: &mut Ui, max: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let avail = ui.available_width();
    let w = avail.min(max);
    let left = ((avail - w) / 2.0).max(0.0);
    ui.horizontal_top(|ui| {
        ui.add_space(left);
        ui.vertical(|ui| {
            ui.set_width(w);
            ui.set_max_width(w);
            add(ui)
        })
        .inner
    })
    .inner
}
