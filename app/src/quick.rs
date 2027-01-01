//! Schnellnotiz: ein kleines Feld über allem, Enter schreibt in die heutige Tagesnotiz.
use crate::theme::{self, Pal};
use crate::logs::{self, KINDS};
use crate::{Cfg, config_home, icon, read_settings, vault::Vault, wgpu_options, win};
use eframe::egui::{self, Frame, Id, Key, Margin, Stroke, TextEdit, ViewportCommand, vec2};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

struct Quick {
    home: PathBuf,
    pal: Pal,
    log_keywords: BTreeMap<String, Vec<String>>,
    text: String,
    err: String,
}

/// Läuft Basalt, schreibt es selbst; sonst geht der Text direkt in die Datei.
pub fn store(home: &Path, text: &str) -> Result<(), String> {
    if let Some(e) = win::send(&win::line_name(home, "app"), &["--note".into(), text.into()]) {
        return if e.is_empty() { Ok(()) } else { Err(e) };
    }
    let all = read_settings(home);
    let root = all["last"].as_str().map(PathBuf::from).filter(|p| p.is_dir()).ok_or("Öffne Basalt erst einmal normal, damit es deinen Notizordner kennt.")?;
    let mut cfg = Cfg::read(&all);
    cfg.places(&all, &root);
    logs::write(&mut Vault::open(root, None), &cfg, text, None, chrono::Local::now().naive_local()).map(|_| ())
}

impl eframe::App for Quick {
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        let (ctx, p) = (ui.ctx().clone(), self.pal);
        let full = ui.max_rect();
        ui.painter().rect(full, 0, p.island, Stroke::new(1.0, p.accent), egui::StrokeKind::Inside);
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(full.shrink2(vec2(18.0, 14.0))));
        let id = Id::unique("schnellnotiz");
        Frame::new().fill(p.raised).corner_radius(9).inner_margin(Margin::symmetric(12, 9)).show(&mut c, |ui| {
            ui.add(TextEdit::singleline(&mut self.text).id(id).font(theme::sans(17.0)).hint_text("Was war gerade?").frame(Frame::NONE).margin(Margin::ZERO).desired_width(f32::INFINITY))
        });
        c.add_space(3.0);
        // zeigt gleich, als was es im Log landet
        let k = &KINDS[logs::detect_with(&self.text, &self.log_keywords)];
        let help = if self.text.trim().is_empty() { "72,8 kg  ·  Legday 60 min  ·  Idee: …  ·  todo …".to_string() } else { format!("{}  {}      Enter: loggen   Esc: schließen", k.icon, k.name) };
        let (t, col) = if self.err.is_empty() { (help.as_str(), if self.text.trim().is_empty() { p.muted } else { p.accent }) } else { (self.err.as_str(), p.red()) };
        c.label(egui::RichText::new(t).font(theme::sans(12.5)).color(col));
        ctx.memory_mut(|m| m.request_focus(id));
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        } else if ctx.input(|i| i.key_pressed(Key::Enter)) && !self.text.trim().is_empty() {
            match store(&self.home, &self.text) {
                Ok(()) => ctx.send_viewport_cmd(ViewportCommand::Close),
                // der Text bleibt im Feld stehen
                Err(e) => self.err = e,
            }
        }
    }
}

pub fn run() -> eframe::Result {
    let home = config_home();
    // ein Feld reicht; es liegt ohnehin über allem
    let Some(_line) = win::claim(&win::line_name(&home, "quick")) else { return Ok(()) };
    let cfg = Cfg::read(&read_settings(&home));
    let vp = egui::ViewportBuilder::default().with_title("Basalt Schnellnotiz").with_inner_size([600.0, 92.0]).with_decorations(false).with_resizable(false).with_always_on_top().with_taskbar(false).with_icon(icon());
    eframe::run_native(
        "Basalt Schnellnotiz",
        eframe::NativeOptions { viewport: vp, centered: true, wgpu_options: wgpu_options(), ..Default::default() },
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            let pal = Pal::new(cfg.dark, cfg.accent);
            pal.apply(&cc.egui_ctx);
            Ok(Box::new(Quick { home, pal, log_keywords: cfg.log_keywords, text: String::new(), err: String::new() }))
        }),
    )
}
