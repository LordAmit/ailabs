//! The web app's line icons (the `#i-...` symbols in its index.html), drawn with the painter.
//! Each icon is laid out on the same 24-unit grid as the web's SVG and stroked at 1.75 units
//! with round ends and joins, so it matches the web icon at any size.

use eframe::egui::{self, vec2, Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use std::f32::consts::{FRAC_PI_2, PI};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    List,
    Folder,
    Chart,
    Calendar,
    Back,
    Timer,
    Sliders,
    Prev,
    Next,
    Hourglass,
    Download,
    Upload,
    FolderPlus,
    ClockPlus,
    Compass,
    Keyboard,
}

/// Grid-to-screen mapping for one icon.
struct Pen<'a> {
    p: &'a Painter,
    origin: Pos2,
    k: f32,
    stroke: Stroke,
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + vec2(x, y) * self.k
    }

    /// Round cap or join: a filled disc the width of the stroke.
    fn cap(&self, q: Pos2) {
        self.p.circle_filled(q, self.stroke.width / 2.0, self.stroke.color);
    }

    fn line(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.path(pts, false);
    }

    fn closed(&self, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.at(x, y)).collect();
        self.path(pts, true);
    }

    fn path(&self, pts: Vec<Pos2>, closed: bool) {
        for &q in &pts {
            self.cap(q);
        }
        if closed {
            self.p.add(egui::Shape::closed_line(pts, self.stroke));
        } else {
            self.p.add(egui::Shape::line(pts, self.stroke));
        }
    }

    /// The `h.01` dots of the web icons: a round cap with no length.
    fn dot(&self, x: f32, y: f32) {
        self.cap(self.at(x, y));
    }

    fn circle(&self, x: f32, y: f32, r: f32) {
        self.p.circle_stroke(self.at(x, y), r * self.k, self.stroke);
    }

    fn rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let rect = Rect::from_min_max(self.at(x, y), self.at(x + w, y + h));
        self.p.rect_stroke(rect, r * self.k, self.stroke, StrokeKind::Middle);
    }

    /// The folder outline (`M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z`).
    fn folder(&self) {
        let mut pts = Vec::new();
        let arc = |pts: &mut Vec<Pos2>, cx: f32, cy: f32, a0: f32| {
            for i in 0..=6 {
                let a = a0 + FRAC_PI_2 * i as f32 / 6.0;
                pts.push(self.at(cx + 2.0 * a.cos(), cy + 2.0 * a.sin()));
            }
        };
        arc(&mut pts, 5.0, 7.0, PI);
        pts.push(self.at(9.0, 5.0));
        pts.push(self.at(11.0, 7.0));
        arc(&mut pts, 19.0, 9.0, -FRAC_PI_2);
        arc(&mut pts, 19.0, 18.0, 0.0);
        arc(&mut pts, 5.0, 18.0, FRAC_PI_2);
        self.p.add(egui::Shape::closed_line(pts, self.stroke));
        for (x, y) in [(9.0, 5.0), (11.0, 7.0)] {
            self.cap(self.at(x, y));
        }
    }
}

/// Draws `icon` filling the square `rect` (the web's 24-unit viewBox) in `color`.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let k = rect.width().min(rect.height()) / 24.0;
    let origin = rect.center() - vec2(12.0, 12.0) * k;
    let pen = Pen { p, origin, k, stroke: Stroke::new(1.75 * k, color) };
    match icon {
        Icon::List => {
            for y in [6.0, 12.0, 18.0] {
                pen.line(&[(8.0, y), (21.0, y)]);
                pen.dot(3.0, y);
            }
        }
        Icon::Folder => pen.folder(),
        Icon::Chart => {
            pen.line(&[(4.0, 20.0), (4.0, 10.0)]);
            pen.line(&[(10.0, 20.0), (10.0, 4.0)]);
            pen.line(&[(16.0, 20.0), (16.0, 13.0)]);
            pen.line(&[(22.0, 20.0), (2.0, 20.0)]);
        }
        Icon::Calendar => {
            pen.rrect(3.0, 4.0, 18.0, 18.0, 2.0);
            pen.line(&[(16.0, 2.0), (16.0, 6.0)]);
            pen.line(&[(8.0, 2.0), (8.0, 6.0)]);
            pen.line(&[(3.0, 10.0), (21.0, 10.0)]);
        }
        Icon::Back => {
            pen.line(&[(19.0, 12.0), (5.0, 12.0)]);
            pen.line(&[(12.0, 19.0), (5.0, 12.0), (12.0, 5.0)]);
        }
        Icon::Timer => {
            pen.circle(12.0, 13.0, 8.0);
            pen.line(&[(12.0, 9.0), (12.0, 13.0), (14.0, 15.0)]);
            pen.line(&[(10.0, 2.0), (14.0, 2.0)]);
        }
        Icon::Sliders => {
            for (a, b, y) in [(21.0, 14.0, 4.0), (10.0, 3.0, 4.0), (21.0, 12.0, 12.0), (8.0, 3.0, 12.0), (21.0, 16.0, 20.0), (12.0, 3.0, 20.0)] {
                pen.line(&[(a, y), (b, y)]);
            }
            for (x, y) in [(14.0, 2.0), (8.0, 10.0), (16.0, 18.0)] {
                pen.line(&[(x, y), (x, y + 4.0)]);
            }
        }
        Icon::Prev => pen.line(&[(15.0, 18.0), (9.0, 12.0), (15.0, 6.0)]),
        Icon::Next => pen.line(&[(9.0, 18.0), (15.0, 12.0), (9.0, 6.0)]),
        Icon::Hourglass => {
            pen.line(&[(6.0, 2.0), (18.0, 2.0)]);
            pen.line(&[(6.0, 22.0), (18.0, 22.0)]);
            pen.line(&[(8.0, 2.0), (8.0, 6.0), (12.0, 10.0), (16.0, 6.0), (16.0, 2.0)]);
            pen.line(&[(8.0, 22.0), (8.0, 18.0), (12.0, 14.0), (16.0, 18.0), (16.0, 22.0)]);
        }
        Icon::Download => {
            pen.line(&[(12.0, 3.0), (12.0, 15.0)]);
            pen.line(&[(7.0, 10.0), (12.0, 15.0), (17.0, 10.0)]);
            pen.line(&[(4.0, 17.0), (4.0, 20.0), (20.0, 20.0), (20.0, 17.0)]);
        }
        Icon::Upload => {
            pen.line(&[(12.0, 15.0), (12.0, 3.0)]);
            pen.line(&[(7.0, 8.0), (12.0, 3.0), (17.0, 8.0)]);
            pen.line(&[(4.0, 17.0), (4.0, 20.0), (20.0, 20.0), (20.0, 17.0)]);
        }
        Icon::FolderPlus => {
            pen.folder();
            pen.line(&[(12.0, 11.0), (12.0, 17.0)]);
            pen.line(&[(9.0, 14.0), (15.0, 14.0)]);
        }
        Icon::ClockPlus => {
            pen.circle(12.0, 12.0, 9.0);
            pen.line(&[(12.0, 8.0), (12.0, 12.0), (14.5, 13.5)]);
            pen.line(&[(18.0, 2.0), (18.0, 6.0)]);
            pen.line(&[(16.0, 4.0), (20.0, 4.0)]);
        }
        Icon::Compass => {
            pen.circle(12.0, 12.0, 9.0);
            pen.closed(&[(15.5, 8.5), (13.5, 13.5), (8.5, 15.5), (10.5, 10.5)]);
        }
        Icon::Keyboard => {
            pen.rrect(2.0, 6.0, 20.0, 12.0, 2.0);
            for (x, y) in [(6.0, 10.0), (10.0, 10.0), (14.0, 10.0), (18.0, 10.0), (6.0, 14.0), (18.0, 14.0)] {
                pen.dot(x, y);
            }
            pen.line(&[(9.0, 14.0), (15.0, 14.0)]);
        }
    }
}

/// Draws `icon` as a `size`-pixel square centred on `c`.
pub fn paint_at(p: &Painter, c: Pos2, size: f32, icon: Icon, color: Color32) {
    paint(p, Rect::from_center_size(c, vec2(size, size)), icon, color);
}

