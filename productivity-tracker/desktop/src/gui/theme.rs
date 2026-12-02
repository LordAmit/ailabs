//! Colours of the web app's style.css (dark and light, three accents) and the egui style that
//! follows them: hairline borders, square corners, small uppercase mono labels.

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke, Visuals};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pal {
    pub dark: bool,
    pub bg: Color32,
    pub surface: Color32,
    pub surface2: Color32,
    pub border: Color32,
    pub border_strong: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub danger: Color32,
    pub invert_bg: Color32,
    pub invert_fg: Color32,
    pub accent: Color32,
    pub accent_ink: Color32,
    /// The running state.
    pub accent2: Color32,
    pub on_accent: Color32,
}

pub const ACCENTS: [(&str, &str, &str); 3] = [("teal", "Teal", "#14b8a6"), ("blue", "Blue", "#2d81ff"), ("purple", "Purple", "#7c5cff")];
pub const THEMES: [(&str, &str); 3] = [("system", "System"), ("light", "Light"), ("dark", "Dark")];
pub const PALETTE: [&str; 12] =
    ["#5b8cff", "#ff5b7f", "#ffb545", "#2ecc8f", "#a66bff", "#ff7a45", "#22c3e6", "#e6c822", "#f06ab8", "#7bd45c", "#ff4d4d", "#8fa3c7"];

/// "#rrggbb" or "#rgb"; anything else is grey, as the web app's fallback.
pub fn hex(s: &str) -> Color32 {
    let h = s.trim().trim_start_matches('#');
    let p = |i: usize, n: usize| u8::from_str_radix(&h[i..i + n], 16).ok();
    let rgb = match h.len() {
        6 => p(0, 2).zip(p(2, 2)).zip(p(4, 2)).map(|((r, g), b)| (r, g, b)),
        3 => p(0, 1).zip(p(1, 1)).zip(p(2, 1)).map(|((r, g), b)| (r * 17, g * 17, b * 17)),
        _ => None,
    };
    rgb.map(|(r, g, b)| Color32::from_rgb(r, g, b)).unwrap_or(Color32::from_rgb(0x88, 0x88, 0x88))
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a * 255.0).round() as u8)
}

impl Pal {
    pub fn new(dark: bool, accent: &str) -> Pal {
        let (acc, ink) = match (dark, accent) {
            (true, "teal") => ("#14b8a6", "#5eead4"),
            (true, "purple") => ("#7c5cff", "#b4a3ff"),
            (true, _) => ("#2d81ff", "#74aaff"),
            (false, "teal") => ("#0f9d8a", "#0b7a6b"),
            (false, "purple") => ("#6d4aff", "#5436d6"),
            (false, _) => ("#2d81ff", "#1659c4"),
        };
        if dark {
            Pal {
                dark,
                bg: hex("#121316"),
                surface: hex("#17181c"),
                surface2: hex("#0c0d10"),
                border: rgba(242, 241, 238, 0.15),
                border_strong: rgba(242, 241, 238, 0.4),
                text: hex("#f2f1ee"),
                muted: rgba(242, 241, 238, 0.6),
                danger: hex("#ff6259"),
                invert_bg: hex("#f2f1ee"),
                invert_fg: hex("#0b0b0c"),
                accent: hex(acc),
                accent_ink: hex(ink),
                accent2: hex("#e8590c"),
                on_accent: Color32::WHITE,
            }
        } else {
            Pal {
                dark,
                bg: hex("#f2f1ee"),
                surface: hex("#faf9f7"),
                surface2: hex("#e9e8e4"),
                border: rgba(16, 16, 20, 0.16),
                border_strong: rgba(16, 16, 20, 0.4),
                text: hex("#101014"),
                muted: rgba(16, 16, 20, 0.62),
                danger: hex("#b3261e"),
                invert_bg: hex("#101014"),
                invert_fg: hex("#f2f1ee"),
                accent: hex(acc),
                accent_ink: hex(ink),
                accent2: hex("#d9480f"),
                on_accent: Color32::WHITE,
            }
        }
    }

    /// The egui look that matches: used by text fields, drop-downs, check boxes and scroll bars.
    pub fn visuals(&self) -> Visuals {
        let mut v = if self.dark { Visuals::dark() } else { Visuals::light() };
        let square = CornerRadius::ZERO;
        v.override_text_color = Some(self.text);
        v.panel_fill = self.bg;
        v.window_fill = self.surface;
        v.window_stroke = Stroke::new(1.0, self.border_strong);
        v.window_corner_radius = square;
        v.menu_corner_radius = square;
        v.extreme_bg_color = self.bg;
        v.faint_bg_color = self.surface2;
        v.code_bg_color = self.surface2;
        v.selection.bg_fill = self.accent;
        v.selection.stroke = Stroke::new(1.0, self.on_accent);
        v.hyperlink_color = self.accent_ink;
        v.text_cursor.stroke = Stroke::new(2.0, self.accent);
        for (w, stroke) in [
            (&mut v.widgets.noninteractive, self.border),
            (&mut v.widgets.inactive, self.border),
            (&mut v.widgets.hovered, self.border_strong),
            (&mut v.widgets.active, self.accent),
            (&mut v.widgets.open, self.accent),
        ] {
            w.corner_radius = square;
            w.bg_stroke = Stroke::new(1.0, stroke);
            w.fg_stroke = Stroke::new(1.0, self.text);
            w.weak_bg_fill = self.surface;
            w.bg_fill = self.surface;
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, self.muted);
        v.widgets.noninteractive.bg_fill = self.bg;
        v.widgets.hovered.weak_bg_fill = self.surface2;
        v.widgets.hovered.bg_fill = self.surface2;
        v.widgets.active.bg_fill = self.accent;
        v.widgets.active.fg_stroke = Stroke::new(1.0, self.on_accent);
        v
    }
}

pub fn apply(ctx: &egui::Context, pal: &Pal) {
    ctx.set_visuals(pal.visuals());
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(10.0, 6.0);
        s.spacing.interact_size.y = 28.0;
        s.text_styles.insert(egui::TextStyle::Body, FontId::new(14.0, FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Button, FontId::new(14.0, FontFamily::Proportional));
        s.text_styles.insert(egui::TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace));
        s.visuals = pal.visuals();
    });
}
