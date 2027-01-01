//! Farben und Schriften.
use eframe::egui::{self, Color32, CornerRadius, FontData, FontFamily, FontId, Shadow, Stroke};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
pub struct Pal {
    pub dark: bool,
    /// Farben des Cortex
    pub space: bool,
    pub ground: Color32,
    pub island: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
}

const fn c(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

/// Farbtöne für Hauptordner (dunkel, hell). Dieselbe Farbe taucht in Baum, Graph und Karten auf.
const HUES: [(u32, u32); 8] = [
    (0x5BC8C4, 0x0F7F7C),
    (0xF08A7B, 0xBE4436),
    (0xE9CB6A, 0x8F6C00),
    (0x8AB4FF, 0x2E62BE),
    (0x9CD67C, 0x3F7D22),
    (0xD39BF0, 0x8545AE),
    (0xF4A259, 0xB3590F),
    (0xF59AC0, 0xB23A72),
];
pub const ACCENTS: [(&str, u32, u32); 6] = [
    ("Glut", 0xF4A259, 0xB3590F),
    ("Lagune", 0x5BC8C4, 0x0F7F7C),
    ("Koralle", 0xF08A7B, 0xBE4436),
    ("Himmel", 0x8AB4FF, 0x2E62BE),
    ("Moos", 0x9CD67C, 0x3F7D22),
    ("Flieder", 0xD39BF0, 0x8545AE),
];

impl Pal {
    pub fn new(dark: bool, accent: usize) -> Self {
        let a = ACCENTS[accent % ACCENTS.len()];
        if dark {
            Pal {
                dark,
                space: false,
                ground: c(0x0C1517),
                island: c(0x132023),
                raised: c(0x1C2D31),
                line: c(0x27393E),
                text: c(0xE2EBE8),
                muted: c(0x95ABAB),
                faint: c(0x6B8385),
                accent: c(a.1),
            }
        } else {
            Pal {
                dark,
                space: false,
                ground: c(0xD9E3E1),
                island: c(0xF6F9F8),
                raised: c(0xE6EEEC),
                line: c(0xC9D5D3),
                text: c(0x18282A),
                muted: c(0x4C6265),
                faint: c(0x6F8587),
                accent: c(a.2),
            }
        }
    }
    /// Designsprache des Cortex: fast schwarzer Raum, blaugraue Tafeln, Glut als einziger Akzent
    pub fn space() -> Self {
        Pal { dark: true, space: true, ground: c(0x05060B), island: c(0x0D1019), raised: c(0x161B29), line: c(0x232838), text: c(0xE9ECF5), muted: c(0x8D94AA), faint: c(0x667089), accent: c(0xFFB46B) }
    }
    pub fn hue(&self, i: usize) -> Color32 {
        let h = HUES[i % HUES.len()];
        c(if self.dark { h.0 } else { h.1 })
    }
    pub fn green(&self) -> Color32 {
        self.hue(4)
    }
    pub fn red(&self) -> Color32 {
        self.hue(1)
    }
    /// Text auf der Akzentfarbe
    pub fn on_accent(&self) -> Color32 {
        if self.dark { c(0x1A1206) } else { Color32::WHITE }
    }
    pub fn tint(&self, col: Color32, t: f32) -> Color32 {
        self.island.lerp_to_gamma(col, t)
    }
    pub fn shadow(&self) -> Shadow {
        Shadow { offset: [0, 8], blur: 28, spread: 0, color: Color32::from_black_alpha(if self.dark { 110 } else { 40 }) }
    }

    pub fn apply(&self, ctx: &egui::Context) {
        let p = *self;
        ctx.set_theme(if p.dark { egui::Theme::Dark } else { egui::Theme::Light });
        ctx.all_styles_mut(|s| {
            let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
            v.override_text_color = None;
            v.panel_fill = p.ground;
            v.window_fill = p.island;
            v.window_stroke = Stroke::new(1.0, p.line);
            v.window_corner_radius = CornerRadius::same(12);
            v.menu_corner_radius = CornerRadius::same(9);
            v.window_shadow = p.shadow();
            v.popup_shadow = p.shadow();
            v.extreme_bg_color = p.raised;
            v.text_edit_bg_color = Some(p.raised);
            v.faint_bg_color = p.raised;
            v.hyperlink_color = p.accent;
            v.selection.bg_fill = p.accent.gamma_multiply(0.33);
            v.selection.stroke = Stroke::new(1.0, p.accent);
            v.weak_text_color = Some(p.muted);
            let w = &mut v.widgets;
            for (x, fill, fg) in [
                (&mut w.noninteractive, p.island, p.text),
                (&mut w.inactive, p.raised, p.text),
                (&mut w.hovered, p.line, p.text),
                (&mut w.active, p.line, p.accent),
                (&mut w.open, p.line, p.text),
            ] {
                x.bg_fill = fill;
                x.weak_bg_fill = fill;
                x.fg_stroke = Stroke::new(1.0, fg);
                x.bg_stroke = Stroke::NONE;
                x.corner_radius = CornerRadius::same(7);
                x.expansion = 0.0;
            }
            w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
            s.visuals = v;
            s.spacing.item_spacing = egui::vec2(8.0, 5.0);
            s.spacing.button_padding = egui::vec2(9.0, 5.0);
            s.spacing.menu_margin = egui::Margin::same(6);
            s.spacing.scroll.floating = true;
            s.interaction.tooltip_delay = 0.35;
            use egui::TextStyle::*;
            for (k, f) in [(Body, sans(14.0)), (Button, sans(13.5)), (Small, sans(12.0)), (Heading, disp(20.0)), (Monospace, mono(13.0))] {
                s.text_styles.insert(k, f);
            }
        });
    }
}

pub fn sans(s: f32) -> FontId {
    FontId::new(s, FontFamily::Proportional)
}
pub fn semi(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("semi".into()))
}
pub fn bold(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("bold".into()))
}
pub fn disp(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("disp".into()))
}
pub fn ital(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("ital".into()))
}
pub fn boldital(s: f32) -> FontId {
    FontId::new(s, FontFamily::Name("boldital".into()))
}
pub fn mono(s: f32) -> FontId {
    FontId::new(s, FontFamily::Monospace)
}

/// Lädt die Schriften des Systems; fehlt eine, springt die eingebaute Schrift ein.
pub fn install_fonts(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:/Windows".into())).join("Fonts");
    let load = |f: &mut egui::FontDefinitions, key: &str, files: &[&str]| -> bool {
        files.iter().any(|n| match std::fs::read(dir.join(n)) {
            Ok(b) => {
                f.font_data.insert(key.into(), Arc::new(FontData::from_owned(b)));
                true
            }
            Err(_) => false,
        })
    };
    if load(&mut f, "ui", &["segoeui.ttf"]) {
        f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "ui".into());
    }
    if load(&mut f, "code", &["CascadiaMono.ttf", "consola.ttf"]) {
        f.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "code".into());
    }
    // Zeichen und Symbole, die der Hauptschrift fehlen
    if load(&mut f, "symbole", &["seguisym.ttf"]) {
        f.families.get_mut(&FontFamily::Proportional).unwrap().push("symbole".into());
    }
    egui_phosphor::add_to_fonts(&mut f, egui_phosphor::Variant::Regular);
    let base = f.families[&FontFamily::Proportional].clone();
    for (fam, files) in [
        ("semi", &["seguisb.ttf", "segoeuib.ttf"][..]),
        ("bold", &["segoeuib.ttf"][..]),
        ("ital", &["segoeuii.ttf"][..]),
        ("boldital", &["segoeuiz.ttf"][..]),
        ("disp", &["bahnschrift.ttf", "seguisb.ttf"][..]),
    ] {
        let mut keys = base.clone();
        let key = format!("f-{fam}");
        if load(&mut f, &key, files) {
            keys.insert(0, key);
        }
        f.families.insert(FontFamily::Name(fam.into()), keys);
    }
    ctx.set_fonts(f);
}
