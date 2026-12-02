//! The web app's four fonts (Inter, Archivo, Geist Mono, Instrument Serif; SIL Open Font
//! License, see fonts/OFL.txt), embedded as static TTF files made by tools/make_fonts.py.
//! egui's own fonts stay behind them for symbols and emoji the Latin subsets lack.

use std::sync::Arc;

use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};

const FILES: [(&str, &[u8]); 7] = [
    ("Inter-Regular", include_bytes!("../../fonts/Inter-Regular.ttf")),
    ("Inter-SemiBold", include_bytes!("../../fonts/Inter-SemiBold.ttf")),
    ("Archivo-SemiBold", include_bytes!("../../fonts/Archivo-SemiBold.ttf")),
    ("Archivo-Bold", include_bytes!("../../fonts/Archivo-Bold.ttf")),
    ("GeistMono-Regular", include_bytes!("../../fonts/GeistMono-Regular.ttf")),
    ("GeistMono-Medium", include_bytes!("../../fonts/GeistMono-Medium.ttf")),
    ("InstrumentSerif-Italic", include_bytes!("../../fonts/InstrumentSerif-Italic.ttf")),
];

const SANS_SEMI: &str = "sans-semi";
const DISPLAY: &str = "display";
const DISPLAY_BOLD: &str = "display-bold";
const MONO_MEDIUM: &str = "mono-medium";
const SERIF: &str = "serif-italic";

pub fn install(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    for (name, bytes) in FILES {
        defs.font_data.insert(name.to_string(), Arc::new(FontData::from_static(bytes)));
    }
    let fallback_sans = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let fallback_mono = defs.families.get(&FontFamily::Monospace).cloned().unwrap_or_default();
    let with = |first: &str, rest: &[String]| -> Vec<String> {
        let mut v = vec![first.to_string()];
        v.extend(rest.iter().cloned());
        v
    };
    defs.families.insert(FontFamily::Proportional, with("Inter-Regular", &fallback_sans));
    defs.families.insert(FontFamily::Monospace, with("GeistMono-Regular", &fallback_mono));
    defs.families.insert(FontFamily::Name(SANS_SEMI.into()), with("Inter-SemiBold", &fallback_sans));
    defs.families.insert(FontFamily::Name(DISPLAY.into()), with("Archivo-SemiBold", &fallback_sans));
    defs.families.insert(FontFamily::Name(DISPLAY_BOLD.into()), with("Archivo-Bold", &fallback_sans));
    defs.families.insert(FontFamily::Name(MONO_MEDIUM.into()), with("GeistMono-Medium", &fallback_mono));
    defs.families.insert(FontFamily::Name(SERIF.into()), with("InstrumentSerif-Italic", &fallback_sans));
    ctx.set_fonts(defs);
}

/// Inter, weight 600: record and running-bar names.
pub fn sans_semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SANS_SEMI.into()))
}

/// Archivo, weight 600: project names, headings, stats.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY.into()))
}

/// Archivo, weight 700: the big total on a project's page.
pub fn display_bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(DISPLAY_BOLD.into()))
}

/// Geist Mono, weight 500: labels, tabs, chips, the app name.
pub fn mono_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(MONO_MEDIUM.into()))
}

/// Instrument Serif italic: empty states.
pub fn serif(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SERIF.into()))
}
