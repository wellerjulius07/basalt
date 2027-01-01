//! Drei weitere Anordnungen: Tafel, Zeitleiste und Kalender.
use crate::graph::note_day;
use crate::theme;
use crate::ui::{at, clip, dot, field, island};
use crate::vault;
use crate::{Act, App, MONTHS, View, md, search};
use chrono::{Datelike, Local, NaiveDate};
use eframe::egui::text::LayoutJob;
use eframe::egui::{self, Align2, CursorIcon, Id, Rect, Response, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};
use egui_phosphor::regular as ico;
use std::collections::BTreeMap;

const GAP: f32 = 8.0;
/// Spalten nach Hauptordner statt nach einer Eigenschaft
pub const FOLDER: &str = "Ordner";
/// Diese Eigenschaften bestimmen das Datum einer Notiz (wie im Graphen)
const DATE_KEYS: [&str; 4] = ["erstellt", "created", "date", "datum"];
const CARD_H: f32 = 112.0;
const COL_W: f32 = 272.0;

pub struct State {
    /// wonach die Tafel Spalten bildet
    pub key: String,
    /// von Hand angelegte, noch leere Spalten: (Eigenschaft, Wert)
    pub extra: Vec<(String, String)>,
    pub new_col: String,
    pub q: String,
    pub newest: bool,
}
impl Default for State {
    fn default() -> Self {
        State { key: "status".into(), extra: vec![], new_col: String::new(), q: String::new(), newest: true }
    }
}

/// Die ersten Zeilen einer Notiz ohne Zeichen und Überschriften
pub fn excerpt(t: &str) -> String {
    let mut out = vec![];
    let mut code = false;
    for l in t.lines() {
        if md::fence(l).is_some() {
            code = !code;
            continue;
        }
        let s = l.trim_start_matches(['>', ' ', '\t']);
        if code || s.is_empty() || md::heading(s).is_some() || md::is_hr(s) || s.starts_with(['|', '!']) || s.starts_with("[!") {
            continue;
        }
        out.push(match md::list_head(s) {
            Some(h) if h.task.is_some_and(|x| x.1 != ' ') => format!("{} {}", ico::CHECK_SQUARE, md::plain(&s[h.text..])),
            Some(h) if h.task.is_some() => format!("{} {}", ico::SQUARE, md::plain(&s[h.text..])),
            Some(h) => format!("• {}", md::plain(&s[h.text..])),
            None => md::plain(s),
        });
        if out.len() >= 5 {
            break;
        }
    }
    out.join("\n")
}

/// Datum einer Notiz als Tag im eigenen Kalender
fn day_of(v: &vault::Vault, f: &str) -> Option<NaiveDate> {
    let n = v.notes.get(f)?;
    Some(chrono::DateTime::from_timestamp(note_day(f, n), 0)?.with_timezone(&Local).date_naive())
}

/// Liegt etwas Gezogenes über `r`? Und wurde es hier losgelassen?
fn drop_zone(ui: &Ui, r: Rect) -> (bool, Option<String>) {
    let ctx = ui.ctx();
    let over = ctx.input(|i| i.pointer.latest_pos()).is_some_and(|q| r.contains(q) && ui.clip_rect().contains(q));
    if !over || !egui::DragAndDrop::has_payload_of_type::<String>(ctx) {
        return (false, None);
    }
    let done = ctx.input(|i| i.pointer.any_released());
    (true, done.then(|| egui::DragAndDrop::take_payload::<String>(ctx)).flatten().map(|s| s.to_string()))
}

impl App {
    /// Linke Leiste und schwebende Karte; gibt die freie Fläche und den Platz der Karte zurück.
    fn split(&mut self, ui: &mut Ui, mut r: Rect, slot: usize, salt: &str, acts: &mut Vec<Act>) -> (Rect, Option<Rect>) {
        if self.show_left[slot] {
            let w = self.cfg.left_w.clamp(200.0, 340.0);
            self.left_panel(ui, r.with_max_x(r.left() + w), acts);
            r.min.x += w + GAP;
        }
        let note = !matches!(self.view(), View::Empty | View::Graph);
        let k = ui.ctx().animate_bool_with_time(Id::unique((salt, "karte")), self.card && note, 0.2);
        let w = (r.width() * 0.44).clamp(380.0, 620.0);
        let card = (k > 0.01 && note).then(|| Rect::from_min_size(pos2(r.right() - w + (w + 20.0) * (1.0 - k), r.top()), vec2(w, r.height())));
        (r.with_max_x(r.right() - (w + GAP) * k), card)
    }

    /// Filter oben, gemeinsam für Tafel und Zeitleiste
    fn view_filter(&mut self, ui: &mut Ui) -> Option<search::Q> {
        let p = self.pal;
        ui.allocate_ui(vec2(230.0, 32.0), |ui| field(ui, &mut self.vs.q, "Filtern, z. B. tag:#garten", &p, Id::unique("ansichtsfilter")));
        search::parse(&self.vs.q).ok().flatten()
    }

    fn passes(&self, q: &Option<search::Q>, f: &str) -> bool {
        q.as_ref().is_none_or(|q| self.v.notes.get(f).is_some_and(|n| search::matches(q, f, n).is_some()))
    }

    fn note_card(&self, ui: &Ui, b: Rect, f: &str) -> Response {
        let p = self.pal;
        let s = ui.interact(b, Id::unique(("ansichtskarte", f)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let lift = ui.ctx().animate_bool_with_time(s.id, s.hovered(), 0.12);
        let col = dot(&self.v, f, &p);
        let b = b.translate(vec2(0.0, -2.0 * lift));
        let on = self.view().path() == Some(f);
        let edge = if on { p.accent } else { p.line.lerp_to_gamma(col, 0.25 + 0.4 * lift) };
        let q = ui.painter();
        q.rect(b, 10, p.tint(col, 0.05 + 0.05 * lift), Stroke::new(if on { 2.0 } else { 1.0 }, edge), StrokeKind::Inside);
        q.circle_filled(b.min + vec2(16.0, 19.0), 4.0, col);
        let t = clip(ui, vault::title(f), theme::disp(14.5), p.text, b.width() - 40.0);
        q.galley(b.min + vec2(27.0, 19.0 - t.size().y / 2.0), t, p.text);
        let rows = ((b.height() - 44.0) / 18.0).floor().max(0.0) as usize;
        if let (Some(n), true) = (self.v.notes.get(f), rows > 0) {
            let mut j = LayoutJob::simple(excerpt(n.text.get(n.meta.body..).unwrap_or("")), theme::sans(12.5), p.muted, b.width() - 28.0);
            j.wrap.max_rows = rows;
            q.galley(b.min + vec2(14.0, 34.0), ui.painter().layout_job(j), p.muted);
        }
        if s.drag_started() {
            s.dnd_set_drag_payload(f.to_string());
        }
        s
    }

    // ------------------------------------------------------------ Anordnung 6: Tafel

    /// Mögliche Spalten: Ordner und jede Eigenschaft mit einfachem Wert
    fn board_keys(&self) -> Vec<String> {
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for n in self.v.notes.values() {
            for (k, v) in &n.meta.props {
                let k = k.to_lowercase();
                if v.len() == 1 && !matches!(k.as_str(), "tags" | "tag" | "aliases" | "cssclasses") && !DATE_KEYS.contains(&k.as_str()) {
                    *seen.entry(k).or_default() += 1;
                }
            }
        }
        let mut v: Vec<(String, usize)> = seen.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        std::iter::once(FOLDER.to_string()).chain(v.into_iter().map(|x| x.0)).chain((self.vs.key != FOLDER && !self.vs.key.is_empty()).then(|| self.vs.key.clone())).fold(vec![], |mut a, k| {
            if !a.contains(&k) {
                a.push(k);
            }
            a
        })
    }

    /// (Wert, Beschriftung, Notizen) je Spalte
    fn board_columns(&self, q: &Option<search::Q>) -> Vec<(String, String, Vec<String>)> {
        let key = &self.vs.key;
        let folder = key == FOLDER;
        let mut cols: BTreeMap<String, Vec<String>> = BTreeMap::new();
        cols.insert(String::new(), vec![]);
        if folder {
            for f in self.v.folders.iter().filter(|f| !f.contains('/')) {
                cols.insert(f.clone(), vec![]);
            }
        }
        for (k, v) in &self.vs.extra {
            if k == key {
                cols.entry(v.clone()).or_default();
            }
        }
        for f in self.v.notes.keys().filter(|f| self.passes(q, f)) {
            let val = if folder { f.split_once('/').map(|x| x.0.to_string()).unwrap_or_default() } else { self.v.notes[f].meta.prop(key).first().map(|x| md::plain(x)).unwrap_or_default() };
            cols.entry(val).or_default().push(f.clone());
        }
        cols.into_iter()
            .map(|(v, mut list)| {
                self.sort(&mut list);
                let label = match (v.is_empty(), folder) {
                    (true, true) => "Hauptordner".to_string(),
                    (true, false) => format!("Ohne „{key}“"),
                    _ => v.clone(),
                };
                (v, label, list)
            })
            .filter(|c| !(c.0.is_empty() && c.2.is_empty() && !folder))
            .collect()
    }

    pub fn board(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let (r, card) = self.split(ui, r, 5, "tafel", acts);
        let mut c = at(ui, r, "tafel");
        c.add_space(4.0);
        let keys = self.board_keys();
        let mut q = None;
        c.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            q = self.view_filter(ui);
            ui.label(RichText::new("Spalten nach").size(13.0).color(p.muted));
            for k in &keys {
                let on = *k == self.vs.key;
                let b = egui::Button::new(RichText::new(k).size(13.0).color(if on { p.on_accent() } else { p.text })).fill(if on { p.accent } else { p.island }).stroke(Stroke::new(1.0, if on { p.accent } else { p.line })).corner_radius(10).min_size(vec2(0.0, 31.0));
                if ui.add(b).on_hover_text(if k == FOLDER { "Ziehen verschiebt die Notiz in den Ordner" } else { "Ziehen setzt die Eigenschaft in der Notiz" }).clicked() {
                    self.vs.key = k.clone();
                }
            }
        });
        c.add_space(8.0);
        let cols = self.board_columns(&q);
        let h = c.available_height();
        let key = self.vs.key.clone();
        let mut add_col = None;
        ScrollArea::horizontal().id_salt("tafel-spalten").auto_shrink([false; 2]).show(&mut c, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (i, (val, label, list)) in cols.iter().enumerate() {
                    let (rect, _) = ui.allocate_exact_size(vec2(COL_W, h - 4.0), Sense::hover());
                    let (over, dropped) = drop_zone(ui, rect);
                    let hue = if key == FOLDER { dot(&self.v, &format!("{val}/x"), &p) } else { p.hue(i) };
                    ui.painter().rect(rect, 12, if over { p.tint(p.accent, 0.12) } else { p.island }, Stroke::new(if over { 2.0 } else { 1.0 }, if over { p.accent } else { p.line.gamma_multiply(0.6) }), StrokeKind::Inside);
                    ui.painter().circle_filled(rect.min + vec2(18.0, 20.0), 5.0, hue);
                    let t = clip(ui, label, theme::semi(14.0), p.text, COL_W - 80.0);
                    ui.painter().galley(rect.min + vec2(30.0, 20.0 - t.size().y / 2.0), t, p.text);
                    ui.painter().text(rect.right_top() + vec2(-14.0, 20.0), Align2::RIGHT_CENTER, list.len(), theme::sans(12.5), p.faint);
                    if let Some(f) = dropped {
                        acts.push(if key == FOLDER { Act::Move(f, val.clone()) } else { Act::SetProp(f, key.clone(), (!val.is_empty()).then(|| val.clone())) });
                    }
                    let inner = Rect::from_min_max(rect.min + vec2(8.0, 40.0), rect.max - vec2(8.0, 8.0));
                    let mut cu = ui.new_child(UiBuilder::new().max_rect(inner).id_salt(("tafelspalte", val)));
                    cu.set_clip_rect(inner.intersect(ui.clip_rect()));
                    ScrollArea::vertical().id_salt(("tafel", val)).auto_shrink([false; 2]).show_viewport(&mut cu, |ui, view| {
                        let o = ui.max_rect().min;
                        for (k, f) in list.iter().enumerate() {
                            let y = k as f32 * (CARD_H + 8.0);
                            if y + CARD_H < view.top() - 20.0 || y > view.bottom() + 20.0 {
                                continue;
                            }
                            let s = self.note_card(ui, Rect::from_min_size(o + vec2(0.0, y), vec2(inner.width(), CARD_H)), f);
                            if s.clicked() || s.middle_clicked() {
                                acts.push(Act::Open(f.clone(), if s.middle_clicked() { crate::Where::Tab } else { crate::Where::from(ui.input(|i| i.modifiers)) }));
                            }
                        }
                        ui.allocate_space(vec2(inner.width(), list.len() as f32 * (CARD_H + 8.0)));
                    });
                    if list.is_empty() {
                        ui.painter().text(rect.center(), Align2::CENTER_CENTER, "Karte hierher ziehen", theme::sans(12.5), p.faint);
                    }
                }
                // neue Spalte
                if key != FOLDER {
                    let (rect, _) = ui.allocate_exact_size(vec2(COL_W, 90.0), Sense::hover());
                    ui.painter().rect_stroke(rect, 12, Stroke::new(1.0, p.line), StrokeKind::Inside);
                    let mut cu = ui.new_child(UiBuilder::new().max_rect(rect.shrink(12.0)).id_salt("neue-spalte"));
                    cu.label(RichText::new(format!("{} Neue Spalte", ico::PLUS)).size(13.0).color(p.muted));
                    let s = field(&mut cu, &mut self.vs.new_col, "Wert, dann Enter", &p, Id::unique("neue-spalte-feld"));
                    if s.lost_focus() && cu.input(|i| i.key_pressed(egui::Key::Enter)) && !self.vs.new_col.trim().is_empty() {
                        add_col = Some(std::mem::take(&mut self.vs.new_col).trim().to_string());
                    }
                }
            });
        });
        if let Some(v) = add_col {
            self.vs.extra.push((key, v));
        }
        if let Some(cr) = card {
            self.card_sheet(ui, cr, acts);
        }
    }

    // ------------------------------------------------------------ Anordnung 7: Zeitleiste

    pub fn timeline(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let (r, card) = self.split(ui, r, 6, "zeit", acts);
        let mut c = at(ui, r, "zeitleiste");
        c.add_space(4.0);
        let mut q = None;
        c.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            q = self.view_filter(ui);
            let t = if self.vs.newest { format!("{} Neueste zuerst", ico::SORT_DESCENDING) } else { format!("{} Älteste zuerst", ico::SORT_ASCENDING) };
            if ui.add(egui::Button::new(RichText::new(t).size(13.0)).min_size(vec2(0.0, 31.0))).clicked() {
                self.vs.newest ^= true;
            }
        });
        c.add_space(8.0);
        let mut list: Vec<(NaiveDate, String)> = self.v.notes.keys().filter(|f| self.passes(&q, f)).filter_map(|f| Some((day_of(&self.v, f)?, f.clone()))).collect();
        list.sort();
        if self.vs.newest {
            list.reverse();
        }
        enum Row {
            Month(String, usize),
            Note(NaiveDate, String),
        }
        let mut rows = vec![];
        for (d, f) in list {
            let m = format!("{} {}", MONTHS[d.month0() as usize], d.year());
            match rows.iter_mut().rev().find_map(|r| if let Row::Month(x, n) = r { Some((x, n)) } else { None }) {
                Some((x, n)) if *x == m => *n += 1,
                _ => rows.push(Row::Month(m, 1)),
            }
            rows.push(Row::Note(d, f));
        }
        if rows.is_empty() {
            c.label(RichText::new("Keine Notiz passt zu diesem Filter.").color(p.muted));
        }
        ScrollArea::vertical().id_salt("zeitleiste").auto_shrink([false; 2]).show_viewport(&mut c, |ui, view| {
            let o = ui.max_rect().min;
            let w = ui.available_width().min(900.0);
            let line = o.x + 104.0;
            let mut y = 0.0;
            for row in &rows {
                let h = if matches!(row, Row::Month(..)) { 50.0 } else { 104.0 };
                if y + h >= view.top() - 40.0 && y <= view.bottom() + 40.0 {
                    let top = o.y + y;
                    match row {
                        Row::Month(m, n) => {
                            let r = ui.painter().text(pos2(o.x + 6.0, top + 32.0), Align2::LEFT_BOTTOM, m, theme::disp(19.0), p.text);
                            ui.painter().text(pos2(r.right() + 12.0, top + 30.0), Align2::LEFT_BOTTOM, format!("{n} {}", if *n == 1 { "Notiz" } else { "Notizen" }), theme::sans(12.5), p.faint);
                            ui.painter().vline(line, top + 38.0..=top + h, Stroke::new(2.0, p.line));
                        }
                        Row::Note(d, f) => {
                            ui.painter().vline(line, top..=top + h, Stroke::new(2.0, p.line));
                            let col = dot(&self.v, f, &p);
                            ui.painter().circle(pos2(line, top + 28.0), 6.5, col, Stroke::new(3.0, p.ground));
                            ui.painter().text(pos2(line - 18.0, top + 22.0), Align2::RIGHT_CENTER, format!("{}. {}", d.day(), &MONTHS[d.month0() as usize][..3]), theme::semi(13.5), p.text);
                            ui.painter().text(pos2(line - 18.0, top + 40.0), Align2::RIGHT_CENTER, &crate::DAYS[d.weekday().num_days_from_monday() as usize][..2], theme::sans(12.0), p.faint);
                            let s = self.note_card(ui, Rect::from_min_max(pos2(line + 20.0, top + 6.0), pos2(o.x + w, top + h - 6.0)), f);
                            if s.clicked() || s.middle_clicked() {
                                acts.push(Act::Open(f.clone(), if s.middle_clicked() { crate::Where::Tab } else { crate::Where::from(ui.input(|i| i.modifiers)) }));
                            }
                        }
                    }
                }
                y += h;
            }
            ui.allocate_space(vec2(w, y + 40.0));
        });
        if let Some(cr) = card {
            self.card_sheet(ui, cr, acts);
        }
    }

    // ------------------------------------------------------------ Anordnung 8: Kalender

    pub fn month_view(&mut self, ui: &mut Ui, r: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let (r, card) = self.split(ui, r, 7, "monat", acts);
        let (y, m) = self.month;
        let mut c = at(ui, r, "monatsansicht");
        c.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(RichText::new(format!("{} {y}", MONTHS[m as usize - 1])).font(theme::disp(24.0)));
            ui.add_space(12.0);
            if ui.button(ico::CARET_LEFT).on_hover_text("Voriger Monat").clicked() {
                self.month = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
            }
            if ui.button("Heute").clicked() {
                let t = Local::now().date_naive();
                self.month = (t.year(), t.month());
            }
            if ui.button(ico::CARET_RIGHT).on_hover_text("Nächster Monat").clicked() {
                self.month = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
            }
            ui.add_space(12.0);
            ui.label(RichText::new("Notizen auf einen anderen Tag ziehen ändert ihr Datum. Klick auf die Zahl öffnet die Tagesnotiz.").size(12.5).color(p.faint));
        });
        c.add_space(8.0);
        let first = NaiveDate::from_ymd_opt(y, m, 1).unwrap_or_default();
        let off = first.weekday().num_days_from_monday() as i64;
        let days = (first.with_month(m % 12 + 1).map(|x| if m == 12 { x.with_year(y + 1).unwrap_or(x) } else { x }).unwrap_or(first) - first).num_days();
        let weeks = ((off + days + 6) / 7).max(5);
        let mut by_day: BTreeMap<NaiveDate, Vec<String>> = BTreeMap::new();
        for f in self.v.notes.keys() {
            if let Some(d) = day_of(&self.v, f).filter(|d| d.year() == y && d.month() == m) {
                by_day.entry(d).or_default().push(f.clone());
            }
        }
        let grid = c.available_rect_before_wrap();
        let cw = grid.width() / 7.0;
        let ch = (grid.height() - 26.0) / weeks as f32;
        for (i, d) in crate::DAYS.iter().enumerate() {
            c.painter().text(grid.min + vec2((i as f32 + 0.5) * cw, 10.0), Align2::CENTER_CENTER, &d[..2], theme::semi(12.5), p.faint);
        }
        let today = Local::now().date_naive();
        let now = Local::now().time();
        let mut pick = None;
        for k in 0..weeks * 7 {
            let cell = Rect::from_min_size(grid.min + vec2((k % 7) as f32 * cw, 26.0 + (k / 7) as f32 * ch), vec2(cw, ch)).shrink(3.0);
            let Some(d) = first.checked_add_signed(chrono::Duration::days(k - off)).filter(|d| d.month() == m) else {
                c.painter().rect_filled(cell, 10, p.island.gamma_multiply(0.35));
                continue;
            };
            let (over, dropped) = drop_zone(&c, cell);
            let weekend = d.weekday().num_days_from_monday() >= 5;
            island(&c, cell, &p);
            if weekend {
                c.painter().rect_filled(cell, 12, p.raised.gamma_multiply(0.4));
            }
            if over {
                c.painter().rect_stroke(cell, 12, Stroke::new(2.0, p.accent), StrokeKind::Inside);
            } else if d == today {
                c.painter().rect_stroke(cell, 12, Stroke::new(1.5, p.accent.gamma_multiply(0.8)), StrokeKind::Inside);
            }
            let daily = vault::join(self.cfg.daily_dir.trim_matches('/'), &format!("{}.md", crate::moment(&self.cfg.daily_fmt, d.and_time(now))));
            let has = self.v.notes.contains_key(&daily);
            let num = Rect::from_min_size(cell.min + vec2(4.0, 4.0), vec2(28.0, 22.0));
            let ns = c.interact(num, Id::unique(("monatstag", d)), Sense::click()).on_hover_text(if has { "Tagesnotiz öffnen" } else { "Tagesnotiz anlegen" }).on_hover_cursor(CursorIcon::PointingHand);
            if d == today {
                c.painter().rect_filled(num, 7, p.accent);
            } else if ns.hovered() {
                c.painter().rect_filled(num, 7, p.raised);
            }
            c.painter().text(num.center(), Align2::CENTER_CENTER, d.day(), if has { theme::bold(13.0) } else { theme::sans(13.0) }, if d == today { p.on_accent() } else if has { p.accent } else { p.text });
            if ns.clicked() {
                pick = Some(d);
            }
            if let Some(f) = dropped {
                let key = self.v.notes.get(&f).and_then(|n| DATE_KEYS.iter().find(|k| !n.meta.prop(k).is_empty())).unwrap_or(&"erstellt");
                acts.push(Act::SetProp(f, key.to_string(), Some(d.format("%Y-%m-%d").to_string())));
            }
            let list = by_day.get(&d).cloned().unwrap_or_default();
            let room = ((cell.height() - 32.0) / 22.0).floor().max(0.0) as usize;
            let shown = if list.len() > room { room.saturating_sub(1) } else { list.len() };
            for (j, f) in list.iter().take(shown).enumerate() {
                let b = Rect::from_min_size(cell.min + vec2(4.0, 30.0 + j as f32 * 22.0), vec2(cell.width() - 8.0, 20.0));
                let s = c.interact(b, Id::unique(("monatsnotiz", f)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
                let col = dot(&self.v, f, &p);
                let on = self.view().path() == Some(f);
                c.painter().rect_filled(b, 6, if on { p.accent.gamma_multiply(0.25) } else if s.hovered() { p.raised } else { p.tint(col, 0.1) });
                c.painter().circle_filled(b.left_center() + vec2(8.0, 0.0), 3.0, col);
                let t = clip(&c, vault::title(f), theme::sans(12.5), p.text, b.width() - 20.0);
                c.painter().galley(pos2(b.left() + 16.0, b.center().y - t.size().y / 2.0), t, p.text);
                if s.drag_started() {
                    s.dnd_set_drag_payload(f.clone());
                }
                if s.clicked() || s.middle_clicked() {
                    acts.push(Act::Open(f.clone(), if s.middle_clicked() { crate::Where::Tab } else { crate::Where::from(c.input(|i| i.modifiers)) }));
                }
            }
            if list.len() > shown {
                let rest: Vec<&str> = list[shown..].iter().map(|f| vault::title(f)).collect();
                let b = Rect::from_min_size(cell.min + vec2(8.0, 30.0 + shown as f32 * 22.0), vec2(cell.width() - 16.0, 20.0));
                let s = c.interact(b, Id::unique(("monatmehr", d)), Sense::click()).on_hover_text(rest.join("\n"));
                c.painter().text(b.left_center(), Align2::LEFT_CENTER, format!("+ {} weitere", rest.len()), theme::sans(12.0), if s.hovered() { p.accent } else { p.muted });
                if s.clicked() {
                    acts.push(Act::Open(list[shown].clone(), crate::Where::Here));
                }
            }
        }
        if let Some(d) = pick {
            let ctx = ui.ctx().clone();
            self.daily(&ctx, d);
        }
        if let Some(cr) = card {
            self.card_sheet(ui, cr, acts);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::excerpt;
    #[test]
    fn excerpt_skips_marks() {
        assert_eq!(excerpt("# Kopf\n\n- [x] **fertig**\n```\ncode\n```\n> Zitat [[A|b]]"), format!("{} fertig\nZitat b", super::ico::CHECK_SQUARE));
    }
}
