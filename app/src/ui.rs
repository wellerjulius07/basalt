//! Das Fenster: fünf Anordnungen für dieselben Notizen.
use crate::editor::Env;
use crate::graph::{ARRS, Arr, Event, Graph, Kind};
use crate::theme::{self, Pal};
use crate::vault::{self, Vault};
use crate::{Act, App, C, DAYS, FindBar, LeftTab, MONTHS, RightTab, View, Where, editor, hit, md, reader, search};
use chrono::Datelike;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Frame, Id, Key, Layout, Margin, Modifiers, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;
use std::ops::Range;
use std::rc::Rc;

const GAP: f32 = 8.0;
const LAYOUTS: [(&str, &str, &str); 9] = [
    (ico::LAYOUT, "Werkbank", "Ordner, Notiz und lebender Graph nebeneinander"),
    (ico::PLANET, "Orbit", "Der Graph füllt das Fenster, die Notiz schwebt darüber"),
    (ico::COLUMNS, "Stapel", "Jeder Link öffnet die nächste Spalte"),
    (ico::CARDS, "Kartenwand", "Alle Notizen als Karten"),
    (ico::ARTICLE, "Fokus", "Nur der Text"),
    (ico::KANBAN, "Tafel", "Spalten nach Ordner oder Eigenschaft, Karten zum Verschieben"),
    (ico::CLOCK_COUNTER_CLOCKWISE, "Zeitleiste", "Alle Notizen nach Datum, Monat für Monat"),
    (ico::CALENDAR_DOTS, "Kalender", "Monatsansicht, Notizen auf andere Tage ziehen"),
    (ico::SHOOTING_STAR, "Kosmos", "Deine Notizen als Sterne um ein schwarzes Loch, in 3D"),
];
const SORTS: [&str; 6] = ["Name A–Z", "Name Z–A", "Zuletzt geändert", "Am längsten unverändert", "Neueste zuerst", "Älteste zuerst"];

#[derive(Default)]
pub struct Wall {
    pub q: String,
    dir: Option<String>,
}

pub fn island(ui: &Ui, r: Rect, p: &Pal) {
    ui.painter().rect(r, 14, p.island, Stroke::new(1.0, p.line.gamma_multiply(if p.dark { 0.55 } else { 0.9 })), StrokeKind::Inside);
}
pub fn at(ui: &mut Ui, r: Rect, salt: impl std::hash::Hash + std::fmt::Debug) -> Ui {
    let mut c = ui.new_child(UiBuilder::new().max_rect(r).id_salt(egui::IdSalt::new(salt)).layout(Layout::top_down(Align::Min)));
    c.set_clip_rect(r.expand(1.0).intersect(ui.clip_rect()));
    c
}
pub fn icon(ui: &mut Ui, i: &str, tip: &str, on: bool, p: &Pal) -> Response {
    let (r, s) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    paint_icon(ui, r, i, &s, on, p);
    s.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, tip));
    s.on_hover_text(tip)
}
fn paint_icon(ui: &Ui, r: Rect, i: &str, s: &Response, on: bool, p: &Pal) {
    if on || s.hovered() || s.has_focus() {
        ui.painter().rect_filled(r, 8, if on { p.accent.gamma_multiply(0.16) } else { p.raised });
    }
    let c = if on { p.accent } else if s.hovered() { p.text } else { p.muted };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, i, theme::sans(17.0), c);
}
pub fn clip(ui: &Ui, t: &str, f: egui::FontId, c: Color32, w: f32) -> std::sync::Arc<egui::Galley> {
    let mut j = LayoutJob::simple_singleline(t.into(), f, c);
    j.wrap = egui::text::TextWrapping::truncate_at_width(w.max(8.0));
    ui.painter().layout_job(j)
}
pub fn field(ui: &mut Ui, t: &mut String, hint: &str, p: &Pal, id: Id) -> Response {
    Frame::new().fill(p.raised).corner_radius(9).inner_margin(Margin::symmetric(10, 7)).show(ui, |ui| ui.add(TextEdit::singleline(t).id(id).hint_text(hint.to_string()).frame(Frame::NONE).margin(Margin::ZERO).desired_width(f32::INFINITY))).inner
}
/// Anklickbare Zeile über die volle Breite
pub fn row(ui: &mut Ui, h: f32, on: bool, p: &Pal) -> (Rect, Response) {
    let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click_and_drag());
    if on || s.hovered() || s.has_focus() {
        ui.painter().rect_filled(r, 7, if on { p.accent.gamma_multiply(0.15) } else { p.raised });
    }
    (r, s)
}
fn how(ui: &Ui, s: &Response) -> Where {
    if s.middle_clicked() { Where::Tab } else { Where::from(ui.input(|i| i.modifiers)) }
}
pub fn dot(v: &Vault, path: &str, p: &Pal) -> Color32 {
    v.tone.get(path).filter(|_| p.space).copied().or_else(|| v.hue(path).map(|h| p.hue(h))).unwrap_or(p.muted)
}
pub fn head(ui: &mut Ui, t: &str, p: &Pal) {
    ui.add_space(6.0);
    ui.label(RichText::new(t).font(theme::semi(12.5)).color(p.muted));
}
fn day(t: std::time::SystemTime) -> String {
    let d: chrono::DateTime<chrono::Local> = t.into();
    crate::moment("D. MMM YYYY", d.naive_local())
}

impl App {
    pub fn frame_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let p = self.pal;
        let full = ui.max_rect();
        ui.painter().rect_filled(full, 0, p.ground);
        let mut acts: Vec<Act> = vec![];
        let bar = Rect::from_min_size(full.min, vec2(full.width(), 50.0));
        let body = Rect::from_min_max(pos2(full.left() + GAP, bar.bottom()), full.max - vec2(GAP, GAP));
        self.g.set_center(&self.note().unwrap_or_default());
        self.g.sync(&self.v, None);
        match self.cfg.layout {
            1 => self.orbit(ui, full, body, &mut acts),
            2 => self.stack(ui, body, &mut acts),
            3 => self.wall(ui, body, &mut acts),
            4 => self.focus(ui, body, &mut acts),
            5 => self.board(ui, body, &mut acts),
            6 => self.timeline(ui, body, &mut acts),
            7 => self.month_view(ui, body, &mut acts),
            8 => self.cosmos(ui, full, body, &mut acts),
            _ => self.bench(ui, body, &mut acts),
        }
        self.top(ui, bar, &mut acts);
        self.picker(&ctx, &mut acts);
        self.dialogs(&ctx, &mut acts);
        self.show_slides(&ctx, &mut acts);
        self.show_toasts(&ctx, full);
        self.ghost(&ctx);
        for a in acts {
            self.act(&ctx, a);
        }
    }

    // ------------------------------------------------------------ Kopfleiste

    fn top(&mut self, ui: &mut Ui, bar: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let lang = self.cfg.lang;
        let tr = |de: &'static str, en: &'static str| crate::i18n::pick(lang, de, en);
        let wide = bar.width() > 1430.0;
        let lay = self.cfg.layout;
        let mut l = at(ui, bar.shrink2(vec2(12.0, 10.0)), "kopf-links");
        l.spacing_mut().interact_size.y = 30.0;
        l.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.spacing_mut().interact_size.y = 30.0;
            if lay != 4 && icon(ui, ico::SIDEBAR_SIMPLE, tr("Linke Leiste", "Left sidebar"), self.show_left[lay], &p).clicked() {
                acts.push(Act::Run(C::Left));
            }
            let short = |v: &str| std::path::Path::new(v).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(v.into());
            let name = short(&self.v.root.to_string_lossy());
            let mut other = None;
            ui.menu_button(RichText::new(format!("{name}  {}", ico::CARET_DOWN)).font(theme::disp(15.0)).color(p.text), |ui| {
                ui.set_min_width(240.0);
                for v in &self.vaults {
                    let here = std::path::Path::new(v) == self.v.root;
                    if ui.selectable_label(here, short(v)).on_hover_text(v.as_str()).clicked() && !here {
                        other = Some(v.clone());
                        ui.close();
                    }
                }
                ui.separator();
                for (c, t) in [
                    (C::OpenVault, tr("Anderen Ordner öffnen …", "Open another folder …")),
                    (C::Reveal, tr("Im Explorer zeigen", "Show in Explorer")),
                    (C::Settings, tr("Einstellungen", "Settings")),
                ] {
                    if ui.button(t).clicked() {
                        acts.push(Act::Run(c));
                        ui.close();
                    }
                }
            });
            if let Some(v) = other {
                self.load(v.into());
            }
            for (b, i, t, c) in [(true, ico::ARROW_LEFT, tr("Zurück", "Back"), C::Back), (false, ico::ARROW_RIGHT, tr("Vorwärts", "Forward"), C::Forward)] {
                let can = self.can(b);
                if ui.add_enabled_ui(can, |ui| icon(ui, i, t, false, &p)).inner.clicked() && can {
                    acts.push(Act::Run(c));
                }
            }
        });
        // Anordnungen in der Mitte
        let w = if wide { 100.0 } else { 40.0 };
        let r = Rect::from_center_size(bar.center() + vec2(0.0, 1.0), vec2(w * LAYOUTS.len() as f32 + 6.0, 36.0));
        ui.painter().rect(r, 12, p.island, Stroke::new(1.0, p.line), StrokeKind::Inside);
        let slide = ui.ctx().animate_value_with_time(Id::unique("anordnung"), lay as f32, 0.18);
        let knob = Rect::from_min_size(r.min + vec2(3.0 + slide * w, 3.0), vec2(w, 30.0));
        ui.painter().rect_filled(knob, 10, p.accent);
        for (i, (ic, de_name, de_tip)) in LAYOUTS.iter().enumerate() {
            let (name, tip) = crate::i18n::layout_info(lang, i, *de_name, *de_tip);
            let b = Rect::from_min_size(r.min + vec2(3.0 + i as f32 * w, 3.0), vec2(w, 30.0));
            let s = ui.interact(b, Id::unique(("anordnung", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            s.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == lay, name));
            let c = if i == lay { p.on_accent() } else if s.hovered() { p.text } else { p.muted };
            let t = if wide { format!("{ic} {name}") } else { ic.to_string() };
            ui.painter().text(b.center(), Align2::CENTER_CENTER, t, if wide { theme::semi(13.0) } else { theme::sans(17.0) }, c);
            if s.on_hover_text(format!("{name} (Alt+{})\n{tip}", i + 1)).clicked() {
                acts.push(Act::Run(C::Layout(i)));
            }
        }
        let mut rr = at(ui, bar.shrink2(vec2(12.0, 10.0)), "kopf-rechts");
        rr.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            for (i, t, c) in [
                (ico::GEAR_SIX, tr("Einstellungen (Strg+,)", "Settings (Ctrl+,)"), C::Settings),
                (if p.dark { ico::SUN } else { ico::MOON }, tr("Hell oder dunkel", "Light or dark theme"), C::Theme),
                (ico::COMMAND, tr("Alle Befehle (Strg+P)", "All commands (Ctrl+P)"), C::Palette),
                (ico::CALENDAR_BLANK, tr("Heutige Tagesnotiz", "Today's daily note"), C::Daily),
                (ico::MAGNIFYING_GLASS, tr("Notiz schnell öffnen (Strg+O)", "Quick open note (Ctrl+O)"), C::Switcher),
                (ico::NOTE_PENCIL, tr("Neue Notiz (Strg+N)", "New note (Ctrl+N)"), C::NewNote),
            ] {
                if icon(ui, i, t, false, &p).clicked() {
                    acts.push(Act::Run(c));
                }
            }
        });
    }

    // ------------------------------------------------------------ Anordnung 1: Werkbank

    fn bench(&mut self, ui: &mut Ui, mut r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let max = r.width() * 0.8;
        if self.show_left[0] {
            let w = self.cfg.left_w.clamp(200.0, max.min(r.width() - 420.0).max(200.0));
            self.left_panel(ui, r.with_max_x(r.left() + w), acts);
            r.min.x += w + GAP;
            self.cfg.left_w += self.grip(ui, r.left() - GAP, r, "griff-links");
            self.cfg.left_w = self.cfg.left_w.clamp(200.0, max);
        }
        if self.show_right && r.width() > 720.0 {
            let w = self.cfg.right_w.clamp(200.0, r.width() - 420.0);
            let q = r.with_min_x(r.right() - w);
            r.max.x -= w + GAP;
            self.cfg.right_w -= self.grip(ui, r.right(), r, "griff-rechts");
            self.cfg.right_w = self.cfg.right_w.clamp(200.0, max);
            // Oben der lebende Umgebungsgraph, darunter die Verweise
            let h = (q.height() * 0.42).min(w * 1.05);
            let a = q.with_max_y(q.top() + h);
            island(ui, a, &p);
            match self.note() {
                Some(n) => {
                    self.lg.sync(&self.v, Some(&n));
                    let mut c = at(ui, a.shrink(2.0), "umgebung");
                    if let Some(e) = self.lg.ui(&mut c, a.shrink(2.0), a.shrink(8.0), &p, Some(&n), true) {
                        self.graph_event(e, acts);
                    }
                    let mut c = at(ui, Rect::from_min_size(a.right_top() + vec2(-72.0, 6.0), vec2(66.0, 30.0)), "umgebung-tiefe");
                    c.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let d = self.lg.o.depth;
                        if icon(ui, if d == 1 { ico::PLUS } else { ico::MINUS }, if d == 1 { "Auch Nachbarn der Nachbarn zeigen" } else { "Nur direkte Nachbarn zeigen" }, d > 1, &p).clicked() {
                            self.lg.o.depth = if d == 1 { 2 } else { 1 };
                            self.lg.follow = true;
                        }
                        if icon(ui, ico::ARROWS_OUT, "Ganzen Graphen öffnen", false, &p).clicked() {
                            acts.push(Act::Run(C::Graph));
                        }
                    });
                }
                None => {
                    ui.painter().text(a.center(), Align2::CENTER_CENTER, "Öffne eine Notiz, um ihre\nNachbarn zu sehen.", theme::sans(13.0), p.faint);
                }
            }
            self.info(ui, q.with_min_y(a.bottom() + GAP), acts);
        }
        let split = self.split.and_then(|id| self.tabs.iter().position(|t| t.id == id)).filter(|i| *i != self.cur && r.width() > 620.0);
        if let Some(j) = split {
            let w = (r.width() - GAP) / 2.0;
            let b = r.with_min_x(r.right() - w);
            r.max.x -= w + GAP;
            island(ui, b, &p);
            let mut h = at(ui, Rect::from_min_size(b.min, vec2(b.width(), 40.0)).shrink2(vec2(10.0, 5.0)), "daneben-kopf");
            h.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if icon(ui, ico::X, "Zweite Ansicht schließen", false, &p).clicked() {
                    self.split = None;
                }
                if icon(ui, ico::ARROW_LEFT, "Seiten tauschen", false, &p).clicked() {
                    self.split = self.tabs.get(self.cur).map(|t| t.id);
                    self.cur = j;
                }
                self.read_switch(ui, j);
            });
            self.content(ui, b.with_min_y(b.top() + 40.0), j, acts);
        }
        island(ui, r, &p);
        self.tab_bar(ui, Rect::from_min_size(r.min, vec2(r.width(), 42.0)), acts);
        self.content(ui, r.with_min_y(r.top() + 42.0), self.cur, acts);
    }

    fn grip(&mut self, ui: &mut Ui, x: f32, r: Rect, id: &str) -> f32 {
        let g = Rect::from_min_max(pos2(x, r.top()), pos2(x + GAP, r.bottom()));
        let s = ui.interact(g, Id::unique(id), Sense::drag()).on_hover_cursor(CursorIcon::ResizeHorizontal);
        if s.hovered() || s.dragged() {
            ui.painter().rect_filled(Rect::from_center_size(g.center(), vec2(3.0, 60.0)), 2, self.pal.accent);
        }
        if s.drag_stopped() {
            self.cfg_dirty = true;
        }
        s.drag_delta().x
    }

    fn read_switch(&mut self, ui: &mut Ui, i: usize) {
        let p = self.pal;
        if let Some(t) = self.tabs.get_mut(i).filter(|t| matches!(t.view, View::Note(_))) {
            if icon(ui, if t.read { ico::PENCIL_SIMPLE } else { ico::BOOK_OPEN }, if t.read { "Schreiben (Strg+E)" } else { "Lesen (Strg+E)" }, false, &p).clicked() {
                t.read ^= true;
            }
        }
    }

    fn tab_bar(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let mut rr = at(ui, r.shrink2(vec2(8.0, 6.0)), "tab-rechts");
        rr.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            if icon(ui, ico::SIDEBAR_SIMPLE, "Rechte Leiste", self.show_right, &p).clicked() {
                acts.push(Act::Run(C::Right));
            }
            self.note_menu(ui, acts);
            self.read_switch(ui, self.cur);
        });
        let area = r.shrink2(vec2(8.0, 6.0)).with_max_x(r.right() - 108.0);
        let n = self.tabs.len() as f32;
        let w = ((area.width() - 34.0) / n).clamp(44.0, 190.0);
        let c = at(ui, area, "tabs");
        let mut moved = None;
        for (i, t) in self.tabs.iter().enumerate() {
            let b = Rect::from_min_size(area.min + vec2(i as f32 * w, 0.0), vec2(w - 4.0, 30.0));
            if b.right() > area.right() {
                break;
            }
            let s = c.interact(b, Id::unique(("tab", t.id)), Sense::click_and_drag());
            let on = i == self.cur;
            if on || s.hovered() {
                c.painter().rect_filled(b, 8, if on { p.raised } else { p.raised.gamma_multiply(0.5) });
            }
            let mut x = b.left() + 10.0;
            if let Some(f) = t.view.path() {
                c.painter().circle_filled(pos2(x + 3.0, b.center().y), 3.5, dot(&self.v, f, &p));
                x += 14.0;
            }
            let g = clip(&c, t.view.title(), theme::sans(13.0), if on { p.text } else { p.muted }, b.right() - x - 22.0);
            c.painter().galley(pos2(x, b.center().y - g.size().y / 2.0), g, p.text);
            if on || s.contains_pointer() {
                let cr = Rect::from_center_size(b.right_center() - vec2(13.0, 0.0), Vec2::splat(18.0));
                let cs = c.interact(cr, Id::unique(("tab-zu", t.id)), Sense::click()).on_hover_text("Schließen (Strg+W)");
                if cs.hovered() {
                    c.painter().rect_filled(cr, 5, p.line);
                }
                c.painter().text(cr.center(), Align2::CENTER_CENTER, ico::X, theme::sans(11.0), p.muted);
                if cs.clicked() {
                    acts.push(Act::Close(i));
                }
            }
            if s.clicked() {
                acts.push(Act::Focus(i));
            }
            if s.middle_clicked() {
                acts.push(Act::Close(i));
            }
            if s.dragged() {
                if let Some(q) = s.interact_pointer_pos() {
                    let to = (((q.x - area.left()) / w).max(0.0) as usize).min(self.tabs.len() - 1);
                    if to != i {
                        moved = Some((i, to));
                    }
                }
            }
        }
        if let Some((a, b)) = moved {
            let id = self.tabs[self.cur].id;
            let t = self.tabs.remove(a);
            self.tabs.insert(b, t);
            self.cur = self.tabs.iter().position(|t| t.id == id).unwrap_or(0);
        }
        let plus = Rect::from_min_size(area.min + vec2((n * w).min(area.width() - 30.0), 0.0), Vec2::splat(30.0));
        let s = c.interact(plus, Id::unique("tab-neu"), Sense::click());
        paint_icon(&c, plus, ico::PLUS, &s, false, &p);
        if s.on_hover_text("Neuer Tab (Strg+T)").clicked() {
            self.show(View::Empty, Where::Tab);
        }
    }

    fn note_menu(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let Some(f) = self.view().path().map(String::from) else { return };
        let p = self.pal;
        let s = icon(ui, ico::DOTS_THREE, "Mehr", false, &p);
        egui::Popup::menu(&s).show(|ui| {
            ui.set_min_width(210.0);
            let marked = self.marks.contains(&f);
            let note = vault::ext(&f) == "md";
            for (c, t, ok) in [
                (C::Rename, "Umbenennen …", true),
                (C::Mark, if marked { "Lesezeichen entfernen" } else { "Lesezeichen setzen" }, true),
                (C::Side, "Zwei Ansichten nebeneinander", true),
                (C::Find, "In der Notiz suchen", note),
                (C::Template, "Vorlage einfügen", note),
                (C::Props, "Eigenschaften bearbeiten", note),
                (C::Slides, "Als Präsentation zeigen", note),
                (C::Versions, "Frühere Stände", note),
                (C::Delete, "Löschen …", true),
            ] {
                if ok && ui.button(t).clicked() {
                    acts.push(Act::Run(c));
                    ui.close();
                }
            }
        });
    }

    fn content(&mut self, ui: &mut Ui, r: Rect, i: usize, acts: &mut Vec<Act>) {
        let p = self.pal;
        let Some(t) = self.tabs.get(i) else { return };
        match t.view.clone() {
            View::Note(n) => self.sheet(ui, r, &n, i, self.cfg.layout != 0, acts),
            View::Graph => self.big_graph(ui, r, r, acts),
            View::Canvas(f) => {
                let c = self.canvases.entry(f.clone()).or_insert_with(|| crate::canvas::Canvas::open(&self.v, &f));
                let mut u = at(ui, r.shrink(2.0), ("canvas", i));
                c.ui(&mut u, r.shrink(2.0), &self.v, &p, self.cfg.size * 0.95, acts);
            }
            View::Image(f) => {
                let mut u = at(ui, r.shrink(24.0), ("bild", i));
                u.centered_and_justified(|ui| ui.add(editor::image(&self.v, &f).shrink_to_fit()));
            }
            View::Empty => self.start(ui, r, acts),
        }
    }

    fn start(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let w = 420.0f32.min(r.width() - 40.0);
        let mut c = at(ui, Rect::from_min_size(pos2(r.center().x - w / 2.0, r.top() + (r.height() * 0.2).min(140.0)), vec2(w, r.height() * 0.8)), "start");
        c.label(RichText::new("Womit geht es weiter?").font(theme::disp(26.0)));
        c.add_space(10.0);
        for (i, t, cmd, k) in [(ico::NOTE_PENCIL, "Neue Notiz", C::NewNote, "Strg+N"), (ico::MAGNIFYING_GLASS, "Notiz öffnen", C::Switcher, "Strg+O"), (ico::CALENDAR_BLANK, "Tagesnotiz", C::Daily, ""), (ico::GRAPH, "Graph", C::Graph, "Strg+G"), (ico::DICE_FIVE, "Zufällige Notiz", C::Random, "")] {
            let (b, s) = row(&mut c, 34.0, false, &p);
            c.painter().text(b.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, format!("{i}   {t}"), theme::sans(14.5), p.text);
            c.painter().text(b.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, k, theme::sans(12.5), p.faint);
            if s.clicked() {
                acts.push(Act::Run(cmd));
            }
        }
        if !self.recent.is_empty() {
            c.add_space(12.0);
            head(&mut c, "Zuletzt offen", &p);
            for f in self.recent.iter().take(6) {
                self.file_row(&mut c, f, vault::parent(f), false, acts);
            }
        }
    }

    fn file_row(&self, ui: &mut Ui, f: &str, sub: &str, on: bool, acts: &mut Vec<Act>) -> Response {
        let p = self.pal;
        let (b, s) = row(ui, 29.0, on, &p);
        ui.painter().circle_filled(b.left_center() + vec2(13.0, 0.0), 3.5, dot(&self.v, f, &p));
        let g = clip(ui, vault::title(f), theme::sans(13.5), p.text, b.width() - 36.0);
        let x = b.left() + 25.0 + g.size().x + 10.0;
        ui.painter().galley(pos2(b.left() + 25.0, b.center().y - g.size().y / 2.0), g, p.text);
        if b.right() - x > 40.0 {
            let g = clip(ui, sub, theme::sans(12.0), p.faint, b.right() - x - 8.0);
            ui.painter().galley(pos2(b.right() - 8.0 - g.size().x, b.center().y - g.size().y / 2.0), g, p.faint);
        }
        if s.clicked() || s.middle_clicked() {
            acts.push(Act::Open(f.into(), how(ui, &s)));
        }
        if s.drag_started() {
            s.dnd_set_drag_payload(f.to_string());
        }
        s
    }

    // ------------------------------------------------------------ Notizblatt

    /// Zeichnet eine Notiz. `foot`: Verweise stehen unter dem Text statt in einer Leiste.
    fn sheet(&mut self, ui: &mut Ui, mut r: Rect, n: &str, i: usize, foot: bool, acts: &mut Vec<Act>) {
        let p = self.pal;
        let Some(note) = self.v.notes.get(n) else {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, "Diese Notiz gibt es nicht mehr.", theme::sans(14.0), p.muted);
            return;
        };
        let read = self.tabs.get(i).is_some_and(|t| t.read);
        let locked = note.locked;
        if let Some(f) = self.find.as_ref().filter(|_| i == self.cur && !read) {
            let b = r.with_max_y(r.top() + if f.replace { 84.0 } else { 46.0 });
            self.find_bar(ui, b.shrink2(vec2(16.0, 4.0)), n);
            r.min.y = b.bottom();
        } else if let Some(e) = self.eds.get_mut(n) {
            e.marks.clear();
        }
        let size = self.cfg.size;
        let status = r.with_min_y(r.bottom() - 28.0);
        let area = r.with_max_y(status.top());
        let pad = if area.width() < 480.0 { 20.0 } else { 36.0 };
        let col = if self.cfg.narrow { (area.width() - 2.0 * pad).min(700.0) } else { area.width() - 2.0 * pad };
        let mut u = at(ui, area, ("blatt", i, n));
        ScrollArea::vertical().id_salt(("notiz", n, read)).auto_shrink([false; 2]).show(&mut u, |ui| {
            let x = area.center().x - col / 2.0;
            let top = ui.cursor().top();
            let mut c = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(pos2(x, top + 18.0), vec2(col, 1.0e6))).id_salt("spalte"));
            let ui2 = &mut c;
            ui2.spacing_mut().item_spacing.y = 0.0;
            // Eigenschaften stehen als Liste da, außer man schreibt gerade in ihnen
            let body = self.v.notes[n].meta.body;
            let raw = !read && self.eds.get(n).is_some_and(|e| e.in_front(ui2.ctx(), body));
            self.sheet_head(ui2, n, size, !raw, !read, acts);
            if read {
                let note = &self.v.notes[n];
                let hit = self.parsed.get(n).filter(|x| x.0 == note.rev).map(|x| x.1.clone());
                let b = hit.unwrap_or_else(|| {
                    let b = Rc::new(md::blocks(&note.text));
                    self.parsed.insert(n.into(), (note.rev, b.clone()));
                    b
                });
                reader::R { e: Env { pal: &p, size, vault: &self.v, path: n }, acts, depth: 0, peek: false }.show(ui2, &b);
            } else {
                let mut t = std::mem::take(&mut self.v.notes.get_mut(n).unwrap().text);
                let mut e = self.eds.remove(n).unwrap_or_else(|| editor::Ed::new(Id::unique(("schreiben", n))));
                let min = (area.height() - (ui2.cursor().top() - top) - if foot { 200.0 } else { 40.0 }).max(80.0);
                let o = e.ui(ui2, &mut t, &Env { pal: &p, size, vault: &self.v, path: n }, locked, min);
                self.eds.insert(n.into(), e);
                self.v.notes.get_mut(n).unwrap().text = t;
                if o.changed {
                    self.v.touch(n);
                }
                acts.extend(o.acts);
                if i == self.cur {
                    self.sel_text = o.sel;
                }
            }
            if foot {
                self.foot(ui2, n, acts);
            }
            ui2.add_space(area.height() * 0.25);
            let h = ui2.min_rect().bottom() - top;
            ui.allocate_space(vec2(area.width(), h));
        });
        // Fußzeile
        let note = &self.v.notes[n];
        let q = ui.painter();
        let s = if self.sel_text.is_empty() || i != self.cur || read { &note.text[note.meta.body..] } else { &self.sel_text };
        let words = md::count_words(s);
        let state = if locked { "nur lesbar" } else if note.dirty.is_some() { "wird gespeichert …" } else { "gespeichert" };
        q.text(status.left_center() + vec2(16.0, -2.0), Align2::LEFT_CENTER, state, theme::sans(12.0), p.faint);
        let back = self.v.back.get(n).map_or(0, Vec::len);
        let tasks = &note.meta.tasks;
        let mut t = format!("{words} {}   {} Zeichen", if words == 1 { "Wort" } else { "Wörter" }, s.chars().count());
        if !tasks.is_empty() {
            t = format!("{} von {} erledigt   {t}", tasks.iter().filter(|x| x.1 != ' ').count(), tasks.len());
        }
        if back > 0 && status.width() > 480.0 {
            t = format!("{back} {}   {t}", if back == 1 { "Verweis" } else { "Verweise" });
        }
        q.text(status.right_center() + vec2(-16.0, -2.0), Align2::RIGHT_CENTER, t, theme::sans(12.0), p.faint);
    }

    fn sheet_head(&mut self, ui: &mut Ui, n: &str, size: f32, list: bool, edit: bool, acts: &mut Vec<Act>) {
        let p = self.pal;
        let dir = vault::parent(n);
        let note = &self.v.notes[n];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let (r, _) = ui.allocate_exact_size(vec2(9.0, 18.0), Sense::hover());
            ui.painter().circle_filled(r.center(), 4.5, dot(&self.v, n, &p));
            let d = if dir.is_empty() { "Ohne Ordner".to_string() } else { dir.replace('/', " / ") };
            ui.label(RichText::new(format!("{d}   {}", day(note.mtime))).font(theme::sans(12.5)).color(p.muted));
        });
        ui.add_space(4.0);
        let mut j = LayoutJob::simple(vault::title(n).into(), theme::disp(size * 2.0), p.text, ui.available_width());
        j.sections[0].format.line_height = Some(size * 2.3);
        let g = ui.painter().layout_job(j);
        let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::click());
        ui.painter().galley(r.min, g, p.text);
        if s.on_hover_cursor(CursorIcon::Text).on_hover_text_at_pointer("Klicken zum Umbenennen (F2)").clicked() {
            acts.push(Act::Rename(n.into()));
        }
        ui.add_space(8.0);
        if list && !note.meta.props.is_empty() {
            let props = &note.meta.props;
            let w = props.iter().map(|x| ui.painter().layout_no_wrap(x.0.clone(), theme::sans(13.0), p.muted).size().x).fold(60.0, f32::max) + 18.0;
            for (i, (k, v)) in props.iter().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(5.0, 4.0);
                    let (r, _) = ui.allocate_exact_size(vec2(w, 25.0), Sense::hover());
                    ui.painter().text(r.left_center(), Align2::LEFT_CENTER, k, theme::sans(13.0), p.muted);
                    for x in v {
                        if k == "tags" || k == "tag" {
                            if ui.add(egui::Button::new(RichText::new(format!("#{x}")).size(12.5).color(p.accent)).fill(p.accent.gamma_multiply(0.14)).corner_radius(9)).clicked() {
                                acts.push(Act::Tag(x.clone()));
                            }
                        } else {
                            ui.label(RichText::new(md::plain(x)).size(13.0));
                        }
                    }
                    if i == 0 && edit {
                        let b = ui.add(egui::Label::new(RichText::new(ico::PENCIL_SIMPLE).size(14.0).color(p.faint)).sense(Sense::click()));
                        if b.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Eigenschaften bearbeiten").clicked() {
                            acts.push(Act::Run(C::Props));
                        }
                    }
                });
            }
            ui.add_space(14.0);
        }
    }

    fn foot(&mut self, ui: &mut Ui, n: &str, acts: &mut Vec<Act>) {
        let p = self.pal;
        let back = self.v.back.get(n).cloned().unwrap_or_default();
        if back.is_empty() {
            return;
        }
        ui.add_space(28.0);
        let y = ui.cursor().top();
        ui.painter().hline(ui.max_rect().x_range(), y, Stroke::new(1.0, p.line));
        ui.add_space(8.0);
        head(ui, "Wird erwähnt in", &p);
        ui.add_space(4.0);
        for b in back {
            let t = self.context(&b, n);
            self.quote_row(ui, &b, &t, acts);
        }
    }

    /// Zeile, in der `to` in `from` verlinkt ist
    fn context(&self, from: &str, to: &str) -> String {
        let Some(n) = self.v.notes.get(from) else { return String::new() };
        let l = n.meta.links.iter().find(|l| self.v.resolve(&l.target, from).as_deref() == Some(to));
        l.map(|l| md::plain(n.text[editor::lines(&n.text, &l.r)].trim_start_matches(['-', '*', '>', ' ', '\t', '#']))).unwrap_or_default()
    }

    fn quote_row(&self, ui: &mut Ui, f: &str, t: &str, acts: &mut Vec<Act>) {
        let p = self.pal;
        let w = ui.available_width();
        let mut j = LayoutJob::simple(t.into(), theme::sans(12.5), p.muted, w - 32.0);
        j.wrap.max_rows = 2;
        let g = ui.painter().layout_job(j);
        let (r, s) = ui.allocate_exact_size(vec2(w, 32.0 + if t.is_empty() { 0.0 } else { g.size().y + 2.0 }), Sense::click());
        if s.hovered() {
            ui.painter().rect_filled(r, 8, p.raised);
        }
        ui.painter().circle_filled(r.min + vec2(12.0, 16.0), 3.5, dot(&self.v, f, &p));
        let h = clip(ui, vault::title(f), theme::semi(13.5), p.text, w - 34.0);
        ui.painter().galley(r.min + vec2(24.0, 16.0 - h.size().y / 2.0), h, p.text);
        ui.painter().galley(r.min + vec2(24.0, 28.0), g, p.muted);
        if s.clicked() || s.middle_clicked() {
            acts.push(Act::Open(f.into(), how(ui, &s)));
        }
        let (v, size) = (&self.v, self.cfg.size);
        s.on_hover_cursor(CursorIcon::PointingHand).on_hover_ui_at_pointer(|ui| reader::peek(ui, v, f, &p, size));
    }

    fn find_bar(&mut self, ui: &mut Ui, r: Rect, n: &str) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        let Some(mut f): Option<FindBar> = self.find.take() else { return };
        let marks = editor::find_all(&self.v.notes[n].text, &f.q);
        let (mut go, mut close, mut rep) = (0i32, false, 0u8);
        let (id, id2) = (Id::unique("suchfeld"), Id::unique("ersatzfeld"));
        if ctx.memory(|m| m.has_focus(id) || m.has_focus(id2)) {
            close |= hit(&ctx, Modifiers::NONE, Key::Escape);
            go += hit(&ctx, Modifiers::NONE, Key::Enter) as i32 - hit(&ctx, Modifiers::SHIFT, Key::Enter) as i32;
        }
        let mut c = at(ui, r, "suchleiste");
        let e = self.eds.entry(n.into()).or_insert_with(|| editor::Ed::new(Id::unique(("schreiben", n))));
        e.mark = e.mark.min(marks.len().saturating_sub(1));
        let w = (r.width() - 210.0).clamp(120.0, 340.0);
        c.horizontal(|ui| {
            ui.allocate_ui(vec2(w, 32.0), |ui| {
                let s = field(ui, &mut f.q, "Suchen", &p, id);
                if std::mem::take(&mut f.focus) {
                    s.request_focus();
                }
            });
            ui.label(RichText::new(if f.q.is_empty() { String::new() } else { format!("{} von {}", (e.mark + 1).min(marks.len()), marks.len()) }).size(12.5).color(p.muted));
            go += icon(ui, ico::CARET_DOWN, "Nächster Treffer (Enter)", false, &p).clicked() as i32;
            go -= icon(ui, ico::CARET_LEFT, "Voriger Treffer (Umschalt+Enter)", false, &p).clicked() as i32;
            close |= icon(ui, ico::X, "Schließen (Esc)", false, &p).clicked();
        });
        if f.replace {
            c.horizontal(|ui| {
                ui.allocate_ui(vec2(w, 32.0), |ui| field(ui, &mut f.r, "Ersetzen durch", &p, id2));
                rep = if ui.button("Ersetzen").clicked() { 1 } else if ui.button("Alle").clicked() { 2 } else { 0 };
            });
        }
        if go != 0 && !marks.is_empty() {
            e.mark = (e.mark as i32 + go).rem_euclid(marks.len() as i32) as usize;
            e.select = Some(marks[e.mark].clone());
            f.focus = true;
        }
        let which: Vec<Range<usize>> = match rep {
            1 => marks.get(e.mark).cloned().into_iter().collect(),
            2 => marks.clone(),
            _ => vec![],
        };
        e.marks = marks;
        if !which.is_empty() && !self.v.notes[n].locked {
            e.marks.clear();
            let t = &mut self.v.notes.get_mut(n).unwrap().text;
            for m in which.iter().rev() {
                t.replace_range(m.clone(), &f.r);
            }
            self.v.touch(n);
        }
        if !close {
            self.find = Some(f);
        }
    }

    // ------------------------------------------------------------ Graph

    fn graph_event(&self, e: Event, acts: &mut Vec<Act>) {
        let Event::Open(id, k, tab) = e;
        let w = if tab { Where::Tab } else { Where::Here };
        acts.push(match k {
            Kind::Tag => Act::Tag(id.trim_start_matches('#').into()),
            Kind::Missing => Act::Follow(id, String::new(), w),
            _ => Act::Open(id, if self.view() == &View::Graph && self.cfg.layout == 0 { Where::Tab } else { w }),
        });
    }

    fn big_graph(&mut self, ui: &mut Ui, r: Rect, free: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let active = self.note().or_else(|| self.recent.iter().find(|f| f.ends_with(".md")).cloned());
        let mut c = at(ui, r, "graph");
        if let Some(e) = self.g.ui(&mut c, r, free, &p, active.as_deref(), false) {
            self.graph_event(e, acts);
        }
        // Anordnungen des Graphen
        let n = ARRS.len() as f32;
        let w = 100.0f32.min((free.width() - 90.0) / n).max(38.0);
        let b = Rect::from_center_size(pos2(free.center().x, free.bottom() - 36.0), vec2(w * n + 86.0, 42.0));
        c.painter().add(p.shadow().as_shape(b, 13));
        c.painter().rect(b, 13, p.island, Stroke::new(1.0, p.line), StrokeKind::Inside);
        for (i, (a, ic, name, tip)) in ARRS.iter().enumerate() {
            let q = Rect::from_min_size(b.min + vec2(5.0 + i as f32 * w, 5.0), vec2(w - 2.0, 32.0));
            let s = c.interact(q, Id::unique(("graph-anordnung", i)), Sense::click());
            let on = self.g.arr == *a;
            if on || s.hovered() {
                c.painter().rect_filled(q, 9, if on { p.accent.gamma_multiply(0.2) } else { p.raised });
            }
            let t = if w > 90.0 { format!("{ic} {name}") } else { ic.to_string() };
            c.painter().text(q.center(), Align2::CENTER_CENTER, t, theme::semi(13.0), if on { p.accent } else { p.muted });
            if s.on_hover_text(format!("{name}: {tip}")).clicked() {
                self.g.set_arr(*a);
            }
        }
        for (i, (ic, tip, on)) in [(ico::PLAY, "Wachstum abspielen", self.g.play.is_some()), (ico::SLIDERS_HORIZONTAL, "Filter, Darstellung und Kräfte", self.g.panel)].into_iter().enumerate() {
            let q = Rect::from_min_size(pos2(b.right() - 78.0 + i as f32 * 37.0, b.top() + 5.0), vec2(34.0, 32.0));
            let s = c.interact(q, Id::unique(("graph-extra", i)), Sense::click());
            paint_icon(&c, q, ic, &s, on, &p);
            if s.on_hover_text(tip).clicked() {
                if i == 0 {
                    self.g.play = Some(0.0);
                } else {
                    self.g.panel ^= true;
                }
            }
        }
        if self.g.panel {
            let h = (free.height() - 150.0).min(520.0);
            let q = Rect::from_min_size(pos2(b.right() - 276.0, b.top() - h - 10.0), vec2(276.0, h));
            graph_panel(ui.ctx(), &mut self.g, q, &p);
        }
    }

    // ------------------------------------------------------------ Anordnung 2: Orbit

    fn orbit(&mut self, ui: &mut Ui, full: Rect, body: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let note = !matches!(self.view(), View::Graph | View::Empty);
        let k = ui.ctx().animate_bool_with_time(Id::unique("orbit-karte"), self.card && note, 0.22);
        let w = (body.width() * 0.44).clamp(380.0, 660.0);
        let lw = self.cfg.left_w.clamp(200.0, 340.0);
        let lk = ui.ctx().animate_bool_with_time(Id::unique("orbit-links"), self.show_left[1], 0.2);
        let free = Rect::from_min_max(pos2(body.left() + (lw + GAP) * lk, body.top()), pos2(body.right() - (w + GAP) * k, body.bottom()));
        self.big_graph(ui, full, free, acts);
        if lk > 0.01 {
            let l = Rect::from_min_size(pos2(body.left() - (lw + 20.0) * (1.0 - lk), body.top()), vec2(lw, body.height()));
            ui.painter().add(p.shadow().as_shape(l, 14));
            self.left_panel(ui, l, acts);
        }
        if k > 0.01 && note {
            self.card_sheet(ui, Rect::from_min_size(pos2(body.right() - w + (w + 20.0) * (1.0 - k), body.top()), vec2(w, body.height())), acts);
        }
        if note && !self.card {
            let b = Rect::from_min_size(pos2(body.right() - 190.0, body.top() + 6.0), vec2(184.0, 34.0));
            let t = clip(ui, &format!("{}  {}", ico::FILE_TEXT, self.view().title()), theme::semi(13.0), p.text, 164.0);
            let s = ui.interact(b, Id::unique("orbit-auf"), Sense::click());
            ui.painter().rect(b, 10, if s.hovered() { p.raised } else { p.island }, Stroke::new(1.0, p.line), StrokeKind::Inside);
            ui.painter().galley(pos2(b.left() + 10.0, b.center().y - t.size().y / 2.0), t, p.text);
            if s.clicked() {
                self.card = true;
            }
        }
    }

    /// Schwebende Karte mit der offenen Ansicht
    pub(crate) fn card_sheet(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        // fängt Klicks ab, die sonst auf den Graphen darunter fielen
        ui.interact(r, Id::unique("karte-grund"), Sense::click_and_drag());
        ui.painter().add(p.shadow().as_shape(r, 14));
        island(ui, r, &p);
        let mut h = at(ui, Rect::from_min_size(r.min, vec2(r.width(), 42.0)).shrink2(vec2(10.0, 6.0)), "karte-kopf");
        h.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            // die letzten Notizen als Punkte zum schnellen Wechsel
            for f in self.recent.iter().take(7) {
                let on = self.view().path() == Some(f);
                let (q, s) = ui.allocate_exact_size(vec2(24.0, 30.0), Sense::click());
                let c = dot(&self.v, f, &p);
                ui.painter().circle(q.center(), if s.hovered() || on { 6.5 } else { 4.5 }, if on { c } else { c.gamma_multiply(0.45) }, Stroke::NONE);
                if s.on_hover_text(vault::title(f)).clicked() {
                    acts.push(Act::Open(f.clone(), Where::Here));
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if icon(ui, ico::X, "Karte einklappen", false, &p).clicked() {
                    self.card = false;
                }
                self.note_menu(ui, acts);
                self.read_switch(ui, self.cur);
            });
        });
        self.content(ui, r.with_min_y(r.top() + 42.0), self.cur, acts);
    }

    // ------------------------------------------------------------ Anordnung 3: Stapel

    fn stack(&mut self, ui: &mut Ui, mut r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        if self.show_left[2] {
            let w = self.cfg.left_w.clamp(200.0, 360.0);
            self.left_panel(ui, r.with_max_x(r.left() + w), acts);
            r.min.x += w + GAP;
        }
        const SPINE: f32 = 46.0;
        let n = self.tabs.len();
        let g = 6.0;
        // So viele Spalten wie passen, rund um die aktive; der Rest wird zum Buchrücken
        let width = |k: usize| (r.width() - (n - k) as f32 * (SPINE + g) - (k as f32 - 1.0) * g) / k as f32;
        let fit = (1..=n).rev().find(|k| width(*k) >= 440.0).unwrap_or(1);
        let first = self.cur.saturating_sub(fit - 1).min(n - fit);
        let wide = width(fit).min(if n == 1 { 860.0 } else { r.width() });
        let mut x = if n == 1 { r.center().x - wide / 2.0 } else { r.left() };
        for i in 0..n {
            let open = (first..first + fit).contains(&i);
            let id = self.tabs[i].id;
            let w = ui.ctx().animate_value_with_time(Id::unique(("spalte", id)), if open { wide } else { SPINE }, 0.2);
            let q = Rect::from_min_size(pos2(x, r.top()), vec2(w, r.height()));
            x += w + g;
            let on = i == self.cur;
            island(ui, q, &p);
            let v = self.tabs[i].view.clone();
            let c = v.path().map(|f| dot(&self.v, f, &p)).unwrap_or(p.muted);
            if !open || w < 200.0 {
                let s = ui.interact(q, Id::unique(("ruecken", id)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
                if s.hovered() {
                    ui.painter().rect_filled(q, 14, p.raised);
                }
                ui.painter().circle_filled(pos2(q.center().x, q.top() + 22.0), 5.0, c);
                let t = clip(ui, v.title(), theme::disp(15.0), p.text, q.height() - 90.0);
                let pos = pos2(q.center().x + t.size().y / 2.0, q.top() + 42.0);
                ui.painter().add(egui::epaint::TextShape::new(pos, t, p.text).with_angle(std::f32::consts::FRAC_PI_2));
                if s.middle_clicked() {
                    acts.push(Act::Close(i));
                } else if s.clicked() {
                    acts.push(Act::Focus(i));
                }
                continue;
            }
            if on && n > 1 {
                ui.painter().rect_stroke(q, 14, Stroke::new(1.5, p.accent.gamma_multiply(0.7)), StrokeKind::Inside);
            }
            let press = ui.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|m| q.contains(m)));
            if !on && press && !egui::Popup::is_any_open(ui.ctx()) && self.pick.is_none() && self.dialog.is_none() {
                self.cur = i;
            }
            let mut h = at(ui, Rect::from_min_size(q.min, vec2(w, 40.0)).shrink2(vec2(10.0, 5.0)), ("spaltenkopf", id));
            h.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if icon(ui, ico::X, "Spalte schließen", false, &p).clicked() {
                    acts.push(Act::Close(i));
                }
                if on {
                    self.note_menu(ui, acts);
                }
                self.read_switch(ui, i);
            });
            self.content(ui, q.with_min_y(q.top() + 40.0), i, acts);
        }
    }

    // ------------------------------------------------------------ Anordnung 4: Kartenwand

    fn wall(&mut self, ui: &mut Ui, mut r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        if self.show_left[3] {
            let w = self.cfg.left_w.clamp(200.0, 360.0);
            self.left_panel(ui, r.with_max_x(r.left() + w), acts);
            r.min.x += w + GAP;
        }
        let note = !matches!(self.view(), View::Empty | View::Graph);
        let k = ui.ctx().animate_bool_with_time(Id::unique("wand-karte"), self.card && note, 0.2);
        let w = (r.width() * 0.46).clamp(380.0, 640.0);
        let mut c = at(ui, r.with_max_x(r.right() - (w + GAP) * k), "wand");
        c.add_space(4.0);
        let tops: Vec<String> = self.v.folders.iter().filter(|f| !f.contains('/')).cloned().collect();
        c.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.allocate_ui(vec2(230.0, 32.0), |ui| field(ui, &mut self.wall.q, "Karten filtern", &p, Id::unique("wandfilter")));
            let chip = |ui: &mut Ui, t: &str, c: Color32, on: bool| {
                let b = egui::Button::new(RichText::new(t).size(13.0).color(if on { p.on_accent() } else { p.text })).fill(if on { c } else { p.island }).stroke(Stroke::new(1.0, if on { c } else { p.line })).corner_radius(10).min_size(vec2(0.0, 31.0));
                ui.add(b).clicked()
            };
            if chip(ui, "Alle", p.accent, self.wall.dir.is_none()) {
                self.wall.dir = None;
            }
            for f in &tops {
                let on = self.wall.dir.as_ref() == Some(f);
                if chip(ui, f, dot(&self.v, f, &p), on) {
                    self.wall.dir = if on { None } else { Some(f.clone()) };
                }
            }
            self.sort_menu(ui);
        });
        c.add_space(6.0);
        let q = search::parse(&self.wall.q);
        if let Err(e) = &q {
            c.label(RichText::new(e).color(p.red()));
        }
        let q = q.ok().flatten();
        let in_dir = |f: &str| self.wall.dir.as_ref().is_none_or(|d| f.starts_with(&format!("{d}/")));
        let mut list: Vec<String> = self.v.notes.iter().filter(|(f, n)| in_dir(f) && q.as_ref().is_none_or(|q| search::matches(q, f, n).is_some())).map(|x| x.0.clone()).collect();
        self.sort(&mut list);
        if list.is_empty() {
            c.add_space(40.0);
            c.vertical_centered(|ui| ui.label(RichText::new("Keine Karte passt zu diesem Filter.").color(p.muted)));
        }
        let active = self.view().path().map(String::from);
        ScrollArea::vertical().id_salt("wand").auto_shrink([false; 2]).show_viewport(&mut c, |ui, view| {
            let full = ui.available_width();
            let cols = ((full + 12.0) / 262.0).floor().max(1.0) as usize;
            let cw = (full - 12.0 * (cols as f32 - 1.0)) / cols as f32;
            let mut ys = vec![2.0f32; cols];
            let o = ui.max_rect().min;
            for f in &list {
                let n = &self.v.notes[f];
                let body: String = n.text[n.meta.body..].trim_start().chars().take(420).collect();
                // ponytail: Höhe aus der Zeichenzahl geschätzt; exakt bräuchte ein Layout je Karte
                let rows: f32 = body.lines().map(|l| (l.chars().count() as f32 * 6.4 / (cw - 28.0)).ceil().max(0.7)).sum();
                let tagged = !n.meta.tags.is_empty();
                let h = (62.0 + rows * 19.5).clamp(96.0, 270.0) + if tagged { 26.0 } else { 0.0 };
                let k = (0..cols).min_by(|a, b| ys[*a].total_cmp(&ys[*b])).unwrap();
                let y = ys[k];
                ys[k] += h + 12.0;
                if y > view.bottom() + 50.0 || y + h < view.top() - 50.0 {
                    continue;
                }
                let b = Rect::from_min_size(o + vec2(k as f32 * (cw + 12.0), y), vec2(cw, h));
                let s = ui.interact(b, Id::unique(("karte", f)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
                let lift = ui.ctx().animate_bool_with_time(s.id, s.hovered(), 0.12);
                let col = dot(&self.v, f, &p);
                let b = b.translate(vec2(0.0, -2.0 * lift));
                let on = active.as_ref() == Some(f);
                let q = ui.painter();
                q.rect(b, 12, p.tint(col, 0.05 + 0.05 * lift), Stroke::new(if on { 2.0 } else { 1.0 }, if on { p.accent } else { p.line.lerp_to_gamma(col, 0.25 + 0.4 * lift) }), StrokeKind::Inside);
                q.circle_filled(b.min + vec2(18.0, 22.0), 4.5, col);
                let t = clip(ui, vault::title(f), theme::disp(15.5), p.text, cw - 46.0);
                q.galley(b.min + vec2(30.0, 22.0 - t.size().y / 2.0), t, p.text);
                let mut u = ui.new_child(UiBuilder::new().max_rect(b));
                u.set_clip_rect(Rect::from_min_max(b.min + vec2(8.0, 38.0), b.max - vec2(8.0, if tagged { 34.0 } else { 10.0 })).intersect(ui.clip_rect()));
                editor::paint_text(&u, b.min + vec2(14.0, 40.0), cw - 28.0, &body, &Env { pal: &p, size: 12.5, vault: &self.v, path: f });
                if tagged {
                    let mut seen: Vec<&str> = vec![];
                    for (t, _) in &n.meta.tags {
                        if !seen.contains(&t.as_str()) {
                            seen.push(t);
                        }
                    }
                    let t = seen.iter().map(|t| format!("#{t}")).collect::<Vec<_>>().join("  ");
                    let t = clip(ui, &t, theme::sans(12.0), col, cw - 28.0);
                    ui.painter().galley(pos2(b.left() + 14.0, b.bottom() - 26.0), t, col);
                }
                if s.clicked() || s.middle_clicked() {
                    acts.push(Act::Open(f.clone(), how(ui, &s)));
                }
                if s.drag_started() {
                    s.dnd_set_drag_payload(f.clone());
                }
                s.context_menu(|ui| self.file_menu(ui, f, false, acts));
            }
            ui.allocate_space(vec2(full, ys.iter().copied().fold(0.0, f32::max) + 20.0));
        });
        if k > 0.01 && note {
            self.card_sheet(ui, Rect::from_min_size(pos2(r.right() - w + (w + 20.0) * (1.0 - k), r.top()), vec2(w, r.height())), acts);
        }
    }

    // ------------------------------------------------------------ Anordnung 5: Fokus

    fn focus(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        self.content(ui, r, self.cur, acts);
        // Gliederung im linken Rand, nur wenn Platz ist
        let gutter = (r.width() - 700.0) / 2.0 - 40.0;
        let Some(n) = self.note().filter(|_| gutter > 150.0) else { return };
        let heads = self.v.notes.get(&n).map(|n| n.meta.heads.clone()).unwrap_or_default();
        let w = gutter.min(240.0);
        let a = Rect::from_min_size(pos2(r.left() + 24.0, r.top() + 110.0), vec2(w, r.height() - 180.0));
        let near = ui.rect_contains_pointer(a);
        let k = ui.ctx().animate_bool_with_time(Id::unique("fokus-rand"), near, 0.2);
        let mut c = at(ui, a, "rand");
        c.spacing_mut().item_spacing.y = 0.0;
        for (l, t, o) in heads.iter().take(30) {
            let (q, s) = c.allocate_exact_size(vec2(w, 27.0), Sense::click());
            let col = if s.hovered() { p.accent } else { p.faint.lerp_to_gamma(p.text, k * 0.7) };
            let g = clip(&c, t, theme::sans(13.0), col, w - 14.0 * *l as f32);
            c.painter().galley(q.left_center() + vec2(14.0 * (*l as f32 - 1.0), -g.size().y / 2.0), g, col);
            if s.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                acts.push(Act::Jump(n.clone(), *o..*o));
            }
        }
    }

    // ------------------------------------------------------------ Linke Leiste

    pub(crate) fn left_panel(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        ui.interact(r, Id::unique("leiste-grund"), Sense::click_and_drag());
        island(ui, r, &p);
        let mut c = at(ui, r.shrink(8.0), "leiste");
        c.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (t, i, n) in [(LeftTab::Files, ico::FOLDER_SIMPLE, "Ordner"), (LeftTab::Search, ico::MAGNIFYING_GLASS, "Suche (Strg+Umschalt+F)"), (LeftTab::Marks, ico::BOOKMARK_SIMPLE, "Lesezeichen"), (LeftTab::Tags, ico::HASH, "Schlagwörter")] {
                if icon(ui, i, n, self.left == t, &p).clicked() {
                    self.left = t;
                    self.query_focus = t == LeftTab::Search;
                }
            }
            if self.left == LeftTab::Files {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if icon(ui, ico::FOLDER_PLUS, "Neuer Ordner", false, &p).clicked() {
                        acts.push(Act::New(String::new(), true));
                    }
                    if icon(ui, ico::NOTE_PENCIL, "Neue Notiz (Strg+N)", false, &p).clicked() {
                        acts.push(Act::Run(C::NewNote));
                    }
                    self.sort_menu(ui);
                });
            }
        });
        c.add_space(6.0);
        match self.left {
            LeftTab::Files => {
                let cal = r.height() > 560.0;
                let h = c.available_height() - if cal { 236.0 } else { 0.0 };
                let a = Rect::from_min_size(c.cursor().min, vec2(c.available_width(), h));
                self.tree(&mut c, a, acts);
                if cal {
                    let q = Rect::from_min_max(pos2(a.left(), a.bottom()), r.shrink(8.0).max);
                    c.painter().hline(q.x_range(), q.top() + 2.0, Stroke::new(1.0, p.line));
                    self.calendar(&mut c, q.with_min_y(q.top() + 10.0));
                }
            }
            LeftTab::Search => self.search_panel(&mut c, acts),
            LeftTab::Marks => {
                if self.marks.is_empty() {
                    c.label(RichText::new("Noch keine Lesezeichen. Rechtsklick auf eine Notiz setzt eins.").color(p.muted));
                }
                let on = self.view().path().map(String::from);
                c.spacing_mut().item_spacing.y = 1.0;
                ScrollArea::vertical().auto_shrink([false; 2]).show(&mut c, |ui| {
                    for f in &self.marks {
                        self.file_row(ui, f, vault::parent(f), on.as_ref() == Some(f), acts).context_menu(|ui| self.file_menu(ui, f, false, acts));
                    }
                });
            }
            LeftTab::Tags => {
                let tags = self.v.tags();
                if tags.is_empty() {
                    c.label(RichText::new("Schreib #wort in eine Notiz, dann taucht es hier auf.").color(p.muted));
                }
                c.spacing_mut().item_spacing.y = 1.0;
                ScrollArea::vertical().auto_shrink([false; 2]).show(&mut c, |ui| {
                    for (t, n) in tags {
                        let d = t.matches('/').count() as f32;
                        let (b, s) = row(ui, 28.0, self.query == format!("tag:#{t}"), &p);
                        let g = clip(ui, &format!("#{}", t.rsplit('/').next().unwrap_or(&t)), theme::sans(13.5), p.text, b.width() - 60.0);
                        ui.painter().galley(pos2(b.left() + 10.0 + d * 16.0, b.center().y - g.size().y / 2.0), g, p.text);
                        ui.painter().text(b.right_center() - vec2(10.0, 0.0), Align2::RIGHT_CENTER, n, theme::sans(12.0), p.faint);
                        if s.clicked() {
                            acts.push(Act::Tag(t));
                        }
                    }
                });
            }
        }
    }

    fn sort_menu(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let s = icon(ui, ico::SORT_ASCENDING, "Sortieren", false, &p);
        egui::Popup::menu(&s).show(|ui| {
            for (i, n) in SORTS.iter().enumerate() {
                if ui.selectable_label(self.cfg.sort == i, *n).clicked() {
                    self.cfg.sort = i;
                    self.cfg_dirty = true;
                    ui.close();
                }
            }
        });
    }

    pub(crate) fn sort(&self, v: &mut [String]) {
        let zero = std::time::UNIX_EPOCH;
        let t = |f: &String| self.v.notes.get(f).map(|n| (n.mtime, n.ctime)).or_else(|| self.v.files.get(f).map(|t| (*t, *t))).unwrap_or((zero, zero));
        match self.cfg.sort {
            2 | 3 => v.sort_by_key(|f| std::cmp::Reverse(t(f).0)),
            4 | 5 => v.sort_by_key(|f| std::cmp::Reverse(t(f).1)),
            _ => v.sort_by_cached_key(|f| natural(vault::title(f))),
        }
        if self.cfg.sort % 2 == 1 {
            v.reverse();
        }
    }

    fn tree(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        // sichtbare Zeilen sammeln: (Pfad, Tiefe, Ordner)
        let mut kids: std::collections::HashMap<&str, (Vec<String>, Vec<String>)> = Default::default();
        for f in &self.v.folders {
            kids.entry(vault::parent(f)).or_default().0.push(f.clone());
        }
        for f in self.v.notes.keys().chain(self.v.files.keys()) {
            kids.entry(vault::parent(f)).or_default().1.push(f.clone());
        }
        let mut rows: Vec<(String, usize, bool)> = vec![];
        let mut st = vec![(String::new(), 0usize, true)];
        while let Some((f, d, dir)) = st.pop() {
            let root = f.is_empty();
            if dir && (root || self.open_dirs.contains(&f)) {
                if let Some((mut a, mut b)) = kids.get(f.as_str()).cloned() {
                    a.sort_by_cached_key(|x| natural(vault::name(x)));
                    self.sort(&mut b);
                    let d = if root { 0 } else { d + 1 };
                    st.extend(b.into_iter().rev().map(|x| (x, d, false)));
                    st.extend(a.into_iter().rev().map(|x| (x, d, true)));
                }
            }
            if !root {
                rows.push((f, d, dir));
            }
        }
        let on = self.view().path().map(String::from);
        let mut c = at(ui, r, "baum");
        c.spacing_mut().item_spacing.y = 1.0;
        ScrollArea::vertical().id_salt("baum").auto_shrink([false; 2]).show_rows(&mut c, 28.0, rows.len(), |ui, rg| {
            for (f, d, dir) in &rows[rg] {
                let (b, s) = row(ui, 28.0, on.as_ref() == Some(f), &p);
                let x = b.left() + 8.0 + *d as f32 * 15.0;
                let col = dot(&self.v, f, &p);
                for k in 0..*d {
                    ui.painter().vline(b.left() + 14.0 + k as f32 * 15.0, b.y_range(), Stroke::new(1.0, p.line.gamma_multiply(0.7)));
                }
                let q = ui.painter();
                if *dir {
                    let open = self.open_dirs.contains(f);
                    q.text(pos2(x + 6.0, b.center().y), Align2::CENTER_CENTER, if open { ico::FOLDER_OPEN } else { ico::FOLDER }, theme::sans(15.0), col);
                } else {
                    q.circle_filled(pos2(x + 6.0, b.center().y), 3.0, if on.as_ref() == Some(f) { p.accent } else { col.gamma_multiply(0.8) });
                }
                let kind = if *dir || vault::ext(f) == "md" { String::new() } else { vault::ext(f).to_uppercase() };
                let t = clip(ui, if *dir { vault::name(f) } else { vault::title(f) }, if *dir { theme::semi(13.5) } else { theme::sans(13.5) }, p.text, b.right() - x - 26.0 - kind.len() as f32 * 7.0);
                q.galley(pos2(x + 19.0, b.center().y - t.size().y / 2.0), t, p.text);
                q.text(b.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, kind, theme::sans(10.5), p.faint);
                if s.clicked() || s.middle_clicked() {
                    if *dir {
                        if !self.open_dirs.remove(f) {
                            self.open_dirs.insert(f.clone());
                        }
                        self.cfg_dirty = true;
                    } else {
                        acts.push(Act::Open(f.clone(), how(ui, &s)));
                    }
                }
                if s.drag_started() {
                    s.dnd_set_drag_payload(f.clone());
                }
                let goal = if *dir { f.as_str() } else { vault::parent(f) };
                if s.dnd_hover_payload::<String>().is_some() {
                    ui.painter().rect_stroke(b, 7, Stroke::new(1.5, p.accent), StrokeKind::Inside);
                }
                if let Some(x) = s.dnd_release_payload::<String>() {
                    acts.push(Act::Move(x.to_string(), goal.into()));
                }
                s.context_menu(|ui| self.file_menu(ui, f, *dir, acts));
            }
        });
    }

    fn file_menu(&self, ui: &mut Ui, f: &str, dir: bool, acts: &mut Vec<Act>) {
        ui.set_min_width(200.0);
        let f = f.to_string();
        let mark = if self.marks.contains(&f) { "Lesezeichen entfernen" } else { "Lesezeichen setzen" };
        let items: Vec<(&str, Act)> = if dir {
            vec![("Neue Notiz hier …", Act::New(f.clone(), false)), ("Neuer Ordner hier …", Act::New(f.clone(), true)), ("Umbenennen …", Act::Rename(f.clone())), ("Löschen …", Act::Delete(f))]
        } else {
            let mut v = vec![("In neuem Tab öffnen", Act::Open(f.clone(), Where::Tab)), ("Daneben öffnen", Act::Open(f.clone(), Where::Side)), (mark, Act::Mark(f.clone())), ("Umbenennen …", Act::Rename(f.clone()))];
            if !vault::parent(&f).is_empty() {
                v.push(("In den Hauptordner schieben", Act::Move(f.clone(), String::new())));
            }
            if vault::ext(&f) == "md" {
                v.push(("Frühere Stände", Act::Versions(f.clone())));
            }
            v.push(("Löschen …", Act::Delete(f)));
            v
        };
        for (t, a) in items {
            if ui.button(t).clicked() {
                acts.push(a);
                ui.close();
            }
        }
    }

    fn calendar(&mut self, ui: &mut Ui, r: Rect) {
        let p = self.pal;
        let (y, m) = self.month;
        let mut c = at(ui, r, "kalender");
        c.horizontal(|ui| {
            ui.label(RichText::new(format!("{} {y}", MONTHS[m as usize - 1])).font(theme::disp(14.0)));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                if icon(ui, ico::CARET_RIGHT, "Nächster Monat", false, &p).clicked() {
                    self.month = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
                }
                if icon(ui, ico::CARET_LEFT, "Voriger Monat", false, &p).clicked() {
                    self.month = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
                }
            });
        });
        let o = c.cursor().min;
        let w = r.width() / 7.0;
        for (i, d) in DAYS.iter().enumerate() {
            c.painter().text(o + vec2((i as f32 + 0.5) * w, 8.0), Align2::CENTER_CENTER, &d[..2], theme::sans(11.0), p.faint);
        }
        let first = chrono::NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_default();
        let off = first.weekday().num_days_from_monday() as i64;
        let now = chrono::Local::now().naive_local();
        let today = now.date();
        let mut pick = None;
        for i in 0..42i64 {
            let Some(d) = first.checked_add_signed(chrono::Duration::days(i - off)) else { continue };
            if d.month() != m {
                continue;
            }
            let q = Rect::from_center_size(o + vec2(((i % 7) as f32 + 0.5) * w, 30.0 + (i / 7) as f32 * 26.0), vec2(26.0, 24.0));
            let s = c.interact(q, Id::unique(("tag", i)), Sense::click());
            let f = vault::join(self.cfg.daily_dir.trim_matches('/'), &format!("{}.md", crate::moment(&self.cfg.daily_fmt, d.and_time(now.time()))));
            let has = self.v.notes.contains_key(&f);
            let on = self.view().path() == Some(&f);
            if on || d == today || s.hovered() {
                c.painter().rect_filled(q, 7, if on { p.accent } else if s.hovered() { p.raised } else { p.accent.gamma_multiply(0.18) });
            }
            c.painter().text(q.center(), Align2::CENTER_CENTER, d.day(), if has { theme::bold(12.5) } else { theme::sans(12.5) }, if on { p.on_accent() } else if has { p.accent } else if d == today { p.text } else { p.muted });
            if s.on_hover_text(if has { "Tagesnotiz öffnen" } else { "Tagesnotiz anlegen" }).clicked() {
                pick = Some(d);
            }
        }
        if let Some(d) = pick {
            let ctx = ui.ctx().clone();
            self.daily(&ctx, d);
        }
    }

    fn search_panel(&mut self, ui: &mut Ui, acts: &mut Vec<Act>) {
        let p = self.pal;
        let s = field(ui, &mut self.query, "Alle Notizen durchsuchen", &p, Id::unique("grosse-suche"));
        if std::mem::take(&mut self.query_focus) {
            s.request_focus();
        }
        ui.add_space(4.0);
        if self.query.trim().is_empty() {
            head(ui, "Genauer suchen", &p);
            for (k, t) in [("path:", "im Pfad"), ("file:", "im Dateinamen"), ("tag:", "nach Schlagwort"), ("line:(a b)", "beides in einer Zeile"), ("section:(a b)", "in einem Abschnitt"), ("task-todo:", "in offenen Aufgaben"), ("[status:offen]", "nach Eigenschaft"), ("/muster/", "regulärer Ausdruck"), ("a OR b, -c", "oder, ohne")] {
                let (b, s) = row(ui, 27.0, false, &p);
                ui.painter().text(b.left_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, k, theme::mono(12.0), p.accent);
                ui.painter().text(b.right_center() - vec2(8.0, 0.0), Align2::RIGHT_CENTER, t, theme::sans(12.5), p.muted);
                if s.clicked() {
                    self.query = k.replace("(a b)", "(");
                    self.query_focus = true;
                }
            }
            return;
        }
        if self.results.as_ref().is_none_or(|r| r.0 != self.v.rev || r.1 != self.query) {
            let r = search::parse(&self.query).map(|q| {
                let Some(q) = q else { return vec![] };
                let mut hits: std::collections::HashMap<String, Vec<Range<usize>>> = self.v.notes.iter().filter_map(|(f, n)| Some((f.clone(), search::matches(&q, f, n)?))).collect();
                let mut names: Vec<String> = hits.keys().cloned().collect();
                self.sort(&mut names);
                names.into_iter().filter_map(|n| hits.remove(&n).map(|h| (n, h))).collect()
            });
            self.results = Some((self.v.rev, self.query.clone(), r));
        }
        match self.results.as_ref().map(|r| &r.2) {
            Some(Err(e)) => {
                ui.label(RichText::new(e).color(p.red()));
            }
            Some(Ok(v)) if !v.is_empty() => {
                let total: usize = v.iter().map(|x| x.1.len()).sum();
                ui.label(RichText::new(format!("{total} Treffer in {} {}", v.len(), if v.len() == 1 { "Notiz" } else { "Notizen" })).size(12.0).color(p.muted));
                ui.spacing_mut().item_spacing.y = 1.0;
                ScrollArea::vertical().id_salt("treffer").auto_shrink([false; 2]).show(ui, |ui| {
                    for (f, hits) in v.iter().take(100) {
                        let Some(t) = self.v.notes.get(f).map(|n| &n.text) else { continue };
                        self.file_row(ui, f, &hits.len().to_string(), false, acts);
                        let (mut last, mut shown) = (usize::MAX, 0);
                        for h in hits.iter().filter(|h| h.end <= t.len() && t.is_char_boundary(h.start) && t.is_char_boundary(h.end)) {
                            let l = editor::lines(t, h);
                            if l.start == last {
                                continue;
                            }
                            last = l.start;
                            shown += 1;
                            if shown > 4 {
                                break;
                            }
                            self.snippet(ui, f, t, l, hits, acts);
                        }
                        ui.add_space(5.0);
                    }
                    if v.len() > 100 {
                        ui.label(RichText::new(format!("{} weitere Notizen. Such etwas genauer.", v.len() - 100)).color(p.muted));
                    }
                });
            }
            _ => {
                ui.label(RichText::new("Nichts gefunden.").color(p.muted));
            }
        }
    }

    fn snippet(&self, ui: &mut Ui, f: &str, t: &str, l: Range<usize>, hits: &[Range<usize>], acts: &mut Vec<Act>) {
        let p = self.pal;
        let first = hits.iter().find(|h| h.start >= l.start).cloned().unwrap_or(l.start..l.start);
        // etwas Text vor dem Treffer zeigen
        let from = t[l.start..first.start.clamp(l.start, l.end)].char_indices().rev().nth(28).map_or(l.start, |x| l.start + x.0);
        let mut j = LayoutJob::default();
        j.wrap.max_width = ui.available_width() - 34.0;
        j.wrap.max_rows = 2;
        let f0 = |c: Color32, bg: Color32| TextFormat { font_id: theme::sans(12.5), color: c, background: bg, ..Default::default() };
        if from > l.start {
            j.append("…", 0.0, f0(p.muted, Color32::TRANSPARENT));
        }
        let mut a = from;
        for h in hits.iter().filter(|h| h.start >= from && h.end <= l.end) {
            if h.start < a {
                continue;
            }
            j.append(&t[a..h.start], 0.0, f0(p.muted, Color32::TRANSPARENT));
            j.append(&t[h.clone()], 0.0, f0(p.text, p.accent.gamma_multiply(0.3)));
            a = h.end;
        }
        j.append(&t[a..l.end], 0.0, f0(p.muted, Color32::TRANSPARENT));
        let g = ui.painter().layout_job(j);
        let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y + 8.0), Sense::click());
        if s.hovered() {
            ui.painter().rect_filled(r, 6, p.raised);
        }
        ui.painter().galley(r.min + vec2(25.0, 4.0), g, p.muted);
        if s.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            acts.push(Act::Jump(f.into(), first));
        }
    }

    // ------------------------------------------------------------ Rechte Leiste

    fn info(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        island(ui, r, &p);
        let mut c = at(ui, r.shrink(10.0), "infos");
        let w = c.available_width() / 3.0;
        c.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for (t, n) in [(RightTab::Back, "Verweise"), (RightTab::Outline, "Gliederung"), (RightTab::Out, "Links")] {
                let (b, s) = ui.allocate_exact_size(vec2(w, 30.0), Sense::click());
                let on = self.right == t;
                ui.painter().text(b.center(), Align2::CENTER_CENTER, n, theme::semi(13.0), if on || s.hovered() { p.text } else { p.faint });
                if on {
                    ui.painter().rect_filled(Rect::from_center_size(b.center_bottom() - vec2(0.0, 1.0), vec2(w - 24.0, 2.0)), 1, p.accent);
                }
                if s.clicked() {
                    self.right = t;
                }
            }
        });
        c.add_space(4.0);
        let Some(n) = self.note() else {
            c.label(RichText::new("Keine Notiz offen.").color(p.muted));
            return;
        };
        c.spacing_mut().item_spacing.y = 2.0;
        ScrollArea::vertical().id_salt("infos").auto_shrink([false; 2]).show(&mut c, |ui| match self.right {
            RightTab::Back => self.backlinks(ui, &n, acts),
            RightTab::Outline => {
                let h = self.v.notes.get(&n).map(|n| n.meta.heads.clone()).unwrap_or_default();
                if h.is_empty() {
                    ui.label(RichText::new("Diese Notiz hat keine Überschriften.").color(p.muted));
                }
                let min = h.iter().map(|x| x.0).min().unwrap_or(1);
                for (l, t, o) in h {
                    let (b, s) = row(ui, 28.0, false, &p);
                    let x = 8.0 + (l - min) as f32 * 14.0;
                    let g = clip(ui, &t, if l == min { theme::semi(13.5) } else { theme::sans(13.5) }, p.text, b.width() - x - 6.0);
                    ui.painter().galley(pos2(b.left() + x, b.center().y - g.size().y / 2.0), g, p.text);
                    if s.clicked() {
                        acts.push(Act::Jump(n.clone(), o..o));
                    }
                }
            }
            RightTab::Out => {
                let out = self.v.out.get(&n).cloned().unwrap_or_default();
                let miss = self.v.missing.get(&n).cloned().unwrap_or_default();
                if out.is_empty() && miss.is_empty() {
                    ui.label(RichText::new("Noch keine Links. Tippe [[ in der Notiz.").color(p.muted));
                }
                for f in out {
                    self.file_row(ui, &f, vault::parent(&f), false, acts);
                }
                if !miss.is_empty() {
                    head(ui, "Noch nicht angelegt", &p);
                }
                for m in miss {
                    let (b, s) = row(ui, 29.0, false, &p);
                    ui.painter().circle_stroke(b.left_center() + vec2(13.0, 0.0), 3.5, Stroke::new(1.3, p.faint));
                    let g = clip(ui, &m, theme::sans(13.5), p.muted, b.width() - 34.0);
                    ui.painter().galley(pos2(b.left() + 25.0, b.center().y - g.size().y / 2.0), g, p.muted);
                    if s.on_hover_text("Klick legt die Notiz an").clicked() {
                        acts.push(Act::Follow(m, n.clone(), Where::Here));
                    }
                }
            }
        });
    }

    fn backlinks(&mut self, ui: &mut Ui, n: &str, acts: &mut Vec<Act>) {
        let p = self.pal;
        let back = self.v.back.get(n).cloned().unwrap_or_default();
        if back.is_empty() {
            ui.label(RichText::new("Keine andere Notiz verweist hierher.").color(p.muted));
        }
        for b in back {
            let t = self.context(&b, n);
            self.quote_row(ui, &b, &t, acts);
        }
        // Erwähnungen ohne Link
        let (b, s) = row(ui, 30.0, false, &p);
        ui.painter().text(b.left_center() + vec2(6.0, 0.0), Align2::LEFT_CENTER, format!("{}  Erwähnungen ohne Link", if self.mentions_open { ico::CARET_DOWN } else { ico::CARET_RIGHT }), theme::semi(12.5), p.muted);
        if s.clicked() {
            self.mentions_open ^= true;
        }
        if !self.mentions_open {
            return;
        }
        if self.mentions.as_ref().is_none_or(|m| m.0 != self.v.rev || m.1 != n) {
            let mut names: Vec<&str> = vec![vault::title(n)];
            if let Some(x) = self.v.notes.get(n) {
                names.extend(x.meta.prop("aliases").iter().map(String::as_str));
            }
            let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
            let mut v = vec![];
            for (f, x) in self.v.notes.iter().filter(|x| x.0 != n) {
                for r in names.iter().flat_map(|q| editor::find_all(&x.text, q)) {
                    let word = edge(x.text[..r.start].chars().next_back()) && edge(x.text[r.end..].chars().next());
                    if word && r.start >= x.meta.body && !x.meta.links.iter().any(|l| l.r.start < r.end && r.start < l.r.end) {
                        v.push((f.clone(), r));
                    }
                }
            }
            self.mentions = Some((self.v.rev, n.into(), v));
        }
        let Some((_, _, v)) = &self.mentions else { return };
        if v.is_empty() {
            ui.label(RichText::new("Keine gefunden.").color(p.muted));
        }
        for (f, r) in v.iter().take(60) {
            let Some(x) = self.v.notes.get(f).filter(|x| x.text.get(r.clone()).is_some()) else { continue };
            self.file_row(ui, f, "", false, acts);
            self.snippet(ui, f, &x.text, editor::lines(&x.text, r), std::slice::from_ref(r), acts);
            ui.horizontal(|ui| {
                ui.add_space(24.0);
                if ui.small_button(format!("{} Verknüpfen", ico::LINK)).clicked() {
                    acts.push(Act::LinkMention(f.clone(), r.clone()));
                }
            });
        }
    }
}

/// Sortierschlüssel: Zahlen nach Wert, ohne Groß/Klein
fn natural(s: &str) -> Vec<(u64, String)> {
    let l = s.to_lowercase().replace('ä', "a").replace('ö', "o").replace('ü', "u");
    let mut v = vec![];
    let mut r = l.as_str();
    while !r.is_empty() {
        let t = r.find(|c: char| c.is_ascii_digit()).unwrap_or(r.len());
        let e = t + r[t..].bytes().take_while(u8::is_ascii_digit).count();
        // erst Text, dann Zahl
        v.push((0, r[..t].to_string()));
        v.push((r[t..e].parse().unwrap_or(0), String::new()));
        r = &r[e..];
    }
    v
}

fn graph_panel(ctx: &egui::Context, g: &mut Graph, r: Rect, p: &Pal) {
    egui::Area::new(Id::unique("graph-regler")).order(egui::Order::Middle).fixed_pos(r.min).show(ctx, |ui| {
        Frame::new().fill(p.island).stroke(Stroke::new(1.0, p.line)).corner_radius(12).shadow(p.shadow()).inner_margin(14).show(ui, |ui| {
            ui.set_width(r.width() - 28.0);
            ui.set_height(r.height() - 28.0);
            ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                head(ui, "Filter", p);
                field(ui, &mut g.o.filter, "Nur Notizen, die passen", p, Id::unique("graphfilter"));
                ui.checkbox(&mut g.o.tags, "Schlagwörter");
                ui.checkbox(&mut g.o.files, "Bilder und andere Dateien");
                ui.checkbox(&mut g.o.missing, "Noch nicht angelegte Notizen");
                ui.checkbox(&mut g.o.orphans, "Notizen ohne Verbindung");
                head(ui, "Eigene Farben", p);
                let mut gone = None;
                for (i, (q, h)) in g.o.groups.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        let (b, s) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                        ui.painter().circle_filled(b.center(), 7.0, p.hue(*h));
                        if s.on_hover_text("Nächste Farbe").clicked() {
                            *h = (*h + 1) % 8;
                        }
                        ui.add(TextEdit::singleline(q).id(Id::unique(("gruppe", i))).hint_text("z. B. tag:#reise").desired_width(150.0));
                        if ui.small_button(ico::X).clicked() {
                            gone = Some(i);
                        }
                    });
                }
                if let Some(i) = gone {
                    g.o.groups.remove(i);
                }
                if ui.small_button(format!("{} Suche einfärben", ico::PLUS)).clicked() {
                    g.o.groups.push((String::new(), g.o.groups.len() % 8));
                }
                let sl = |ui: &mut Ui, t: &str, v: &mut f32, r: std::ops::RangeInclusive<f32>| {
                    ui.label(RichText::new(t).size(12.5).color(p.muted));
                    ui.spacing_mut().slider_width = 170.0;
                    ui.add(egui::Slider::new(v, r)).changed()
                };
                head(ui, "Darstellung", p);
                ui.checkbox(&mut g.o.arrows, "Pfeilspitzen");
                sl(ui, "Beschriftung erst bei Zoom", &mut g.o.text_fade, -3.0..=3.0);
                sl(ui, "Knotengröße", &mut g.o.node, 0.1..=5.0);
                sl(ui, "Linienstärke", &mut g.o.line, 0.1..=5.0);
                head(ui, "Kräfte (nur bei „Frei“)", p);
                let mut hot = sl(ui, "Zur Mitte", &mut g.o.center, 0.0..=1.0);
                hot |= sl(ui, "Abstoßung", &mut g.o.repel, 0.0..=20.0);
                hot |= sl(ui, "Zug der Links", &mut g.o.link, 0.0..=1.0);
                hot |= sl(ui, "Länge der Links", &mut g.o.dist, 30.0..=500.0);
                if hot {
                    g.heat();
                    if g.arr != Arr::Force {
                        g.set_arr(Arr::Force);
                    }
                }
                ui.add_space(6.0);
                if ui.button("Alles zurücksetzen").clicked() {
                    g.o = Default::default();
                    g.heat();
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::natural;
    #[test]
    fn natural_order() {
        let mut v = vec!["Teil 10", "teil 2", "Ähre", "Zebra", "Apfel"];
        v.sort_by_key(|s| natural(s));
        assert_eq!(v, ["Ähre", "Apfel", "teil 2", "Teil 10", "Zebra"]);
    }
}
