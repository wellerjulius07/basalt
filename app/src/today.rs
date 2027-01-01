//! Heute-Seite: loggen, der Tag nach Uhrzeit, Fristen, Gewicht, Woche. Kurz und ohne Drumherum.
use crate::cosmos::{Cosmos, EMBER, count, mono};
use crate::logs::{self, Entry, From, Item, KINDS, Today, WEIGHT};
use crate::pages::{card, note, num, title};
use crate::theme::{self};
use crate::ui::clip;
use crate::{Act, App, DAYS, Where, editor, moment};
use chrono::{Datelike, Duration, Local, NaiveDate};
use eframe::egui::{self, Align, Align2, Color32, CursorIcon, Frame, Id, Key, Layout, Margin, Rect, RichText, Sense, Shape, Stroke, TextEdit, Ui, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;
use serde_json::{Value, json};

#[derive(Default)]
pub struct State {
    pub data: Today,
    key: Option<(u64, NaiveDate, Option<std::time::SystemTime>)>,
    pub text: String,
    /// von Hand gewählte Art, sonst wird sie erkannt
    pick: Option<usize>,
    pub focus: bool,
    /// Logzeile, die gerade geändert wird, und ihr neuer Text
    edit: Option<(Entry, String)>,
}

const RED: Color32 = Color32::from_rgb(0xe5, 0x8a, 0xa5);
/// Farben der Arten aus der gedämpften Palette
const TONE: [u32; 8] = [0xb79be8, 0x7fb4e6, 0x7fd0b6, 0xe8a35c, 0xd9cf7a, 0xffe0a8, 0xe58aa5, 0x9aa3b8];
fn tone(k: usize) -> Color32 {
    let h = TONE[k];
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}
fn until(d: i64) -> String {
    match d {
        0 => "heute".into(),
        1 => "morgen".into(),
        d => format!("{d} Tage"),
    }
}

impl App {
    /// Rechnet die Seite neu, wenn sich Notizen, Datum oder Termine geändert haben
    pub fn fresh_today(&mut self, dates: Option<&std::path::Path>) {
        let day = Local::now().date_naive();
        let key = Some((self.v.rev, day, dates.and_then(|f| std::fs::metadata(f).ok()?.modified().ok())));
        if self.today.key != key {
            self.today.data = Today::build(&self.v, &self.cfg, dates, day);
            self.today.key = key;
        }
    }

    /// Änderung aus der Oberfläche, vom Schnellfeld oder von Claude
    pub fn change(&mut self, op: &Value) -> Result<String, String> {
        if op["ordner"].as_str().is_some_and(|o| std::path::Path::new(o) != self.v.root) {
            return Err("anderer Ordner".into());
        }
        let r = logs::apply(&mut self.v, &self.cfg, op, Local::now().naive_local());
        self.v.relink();
        r
    }

    pub(crate) fn today_page(&mut self, ui: &mut Ui, c: &mut Cosmos, acts: &mut Vec<Act>) {
        let p = self.pal;
        let dates = c.data.dates().map(|d| d.to_path_buf());
        self.fresh_today(dates.as_deref());
        let t = std::mem::take(&mut self.today.data);
        let now = Local::now().naive_local();

        ui.horizontal(|ui| {
            ui.label(RichText::new(moment("dddd, D. MMMM", now)).font(theme::disp(27.0)).color(p.text));
            ui.add_space(8.0);
            if !t.rhythm.is_empty() {
                ui.label(mono(&t.rhythm.join("  ·  "), &p).color(EMBER));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let s = match t.synced.as_deref().and_then(|s| chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok()) {
                    Some(d) if d.date() == now.date() => format!("Kalender von {}", d.format("%H:%M")),
                    Some(d) => format!("Kalender vom {}", d.format("%d.%m.")),
                    None => "Kalender noch nicht abgeglichen".into(),
                };
                ui.label(mono(&s, &p));
            });
        });
        ui.add_space(4.0);
        self.log_bar(ui, c.typing);
        ui.add_space(6.0);

        let wide = ui.available_width() > 840.0;
        ui.columns(if wide { 2 } else { 1 }, |u| {
            let left = &mut u[0];
            left.spacing_mut().item_spacing.y = 5.0;
            self.day_card(left, &t, acts);
            self.log_card(left, &t, acts);
            let right = &mut u[wide as usize];
            right.spacing_mut().item_spacing.y = 5.0;
            card(right, &p, false, |ui| {
                title(ui, "Fristen", &p);
                ui.add_space(2.0);
                if t.limits.is_empty() {
                    note(ui, "Keine Fristen in den nächsten vier Monaten.", p.muted);
                }
                for (d, text, path) in t.limits.iter().take(5) {
                    let n = (*d - t.day).num_days();
                    let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                    let col = if n <= 7 { RED } else if n <= 30 { EMBER } else { p.muted };
                    ui.painter().text(r.left_center() + vec2(0.0, 2.0), Align2::LEFT_CENTER, until(n), theme::disp(16.0), col);
                    let w = ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, d.format("%d.%m.").to_string(), theme::mono(11.5), p.muted).width();
                    let g = clip(ui, text, theme::sans(13.5), if s.hovered() { EMBER } else { p.text }, r.width() - 92.0 - w);
                    ui.painter().galley(pos2(r.left() + 78.0, r.center().y - g.size().y / 2.0), g, p.text);
                    if s.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(text).clicked() {
                        acts.push(Act::Open(path.clone(), Where::Here));
                    }
                }
            });
            self.week_card(right, &t);
            self.weight_card(right, &t);
        });
        self.today.data = t;
    }

    /// Eine Zeile zum Tippen; die Art erkennt Basalt selbst
    fn log_bar(&mut self, ui: &mut Ui, typing: Option<Id>) {
        let p = self.pal;
        let id = Id::unique("heute-log");
        let ctx = ui.ctx().clone();
        let has = ctx.memory(|m| m.has_focus(id));
        if typing == Some(id) && crate::hit(&ctx, egui::Modifiers::NONE, Key::Escape) {
            self.today.text.clear();
            self.today.pick = None;
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        let enter = has && ctx.input(|i| i.key_pressed(Key::Enter));
        let empty = self.today.text.trim().is_empty();
        let k = self.today.pick.unwrap_or_else(|| logs::detect_with(&self.today.text, &self.cfg.log_keywords));
        Frame::new().fill(p.island.gamma_multiply(0.94)).stroke(Stroke::new(1.0, if has { p.accent } else { p.line })).corner_radius(16).inner_margin(Margin::symmetric(18, 13)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                ui.painter().text(r.center(), Align2::CENTER_CENTER, if empty { ico::PENCIL_SIMPLE } else { KINDS[k].icon }, theme::sans(19.0), if empty { p.faint } else { tone(k) });
                let s = ui.add(TextEdit::singleline(&mut self.today.text).id(id).font(theme::sans(18.0)).hint_text("Was war gerade?  72,8 kg  ·  Legday 60 min  ·  Idee: …  ·  todo …").frame(Frame::NONE).margin(Margin::ZERO).desired_width(f32::INFINITY));
                if std::mem::take(&mut self.today.focus) {
                    s.request_focus();
                }
            });
            ui.add_space(5.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 5.0);
                for (i, x) in KINDS.iter().enumerate() {
                    let on = self.today.pick == Some(i) || (!empty && i == k);
                    let b = egui::Button::new(RichText::new(format!("{}  {}", x.icon, x.name)).font(theme::sans(12.5)).color(if on { p.on_accent() } else { p.muted })).fill(if on { tone(i) } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, if on { tone(i) } else { p.line })).corner_radius(13);
                    if ui.add(b).clicked() {
                        self.today.pick = if self.today.pick == Some(i) { None } else { Some(i) };
                        self.today.focus = true;
                    }
                }
            });
        });
        if enter && !empty {
            match self.change(&json!({"op": "log", "text": self.today.text, "art": self.today.pick.map_or("", |k| KINDS[k].id)})) {
                Ok(_) => {
                    self.today.text.clear();
                    self.today.pick = None;
                }
                // der Text bleibt stehen
                Err(e) => self.toast(e, true),
            }
            self.today.focus = true;
        }
    }

    fn row(&mut self, ui: &mut Ui, t: &Today, it: &Item, acts: &mut Vec<Act>) {
        let p = self.pal;
        let old = it.day < t.day;
        let r = Rect::from_min_size(ui.cursor().min, vec2(ui.available_width(), 29.0));
        ui.allocate_rect(r, Sense::hover());
        let past = it.day == t.day && it.time.is_some_and(|z| z < Local::now().time());
        // Training, Kajak, Content und Lernen im Kalender lassen sich abhaken, Feiertage nicht
        let tick = match it.from {
            From::Calendar(_) => it.kind < logs::IDEA && it.day == t.day,
            From::Due(_) => false,
            From::Routine(_) => it.day == t.day,
            From::Task(..) => true,
        };
        let b = Rect::from_center_size(pos2(r.left() + 9.0, r.center().y), Vec2::splat(15.0));
        if tick {
            let s = ui.interact(b.expand(6.0), Id::unique(("heute-haken", it.day, it.time, &it.text)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            editor::checkbox(ui, b, it.done, s.hovered(), &p);
            if s.clicked() {
                match &it.from {
                    From::Routine(_) | From::Calendar(_) => {
                        let now = Local::now().naive_local();
                        let x = if let From::Routine(i) = &it.from { logs::toggle(&mut self.v, &self.cfg, &t.routines[*i], now) } else { logs::attend(&mut self.v, &self.cfg, it, now) };
                        self.v.relink();
                        if let Err(e) = x {
                            self.toast(e, true);
                        }
                    }
                    From::Task(n, line) => acts.push(Act::Task(n.clone(), *line)),
                    _ => {}
                }
            }
        } else {
            ui.painter().circle_filled(b.center(), 3.5, if matches!(it.from, From::Calendar(_)) { EMBER } else { RED });
        }
        let when = match it.time {
            Some(z) => z.format("%H:%M").to_string(),
            None if old => it.day.format("%d.%m.").to_string(),
            None => String::new(),
        };
        ui.painter().text(pos2(r.left() + 30.0, r.center().y), Align2::LEFT_CENTER, &when, theme::mono(12.0), if old { RED } else { p.muted });
        let s = ui.interact(r.with_min_x(r.left() + 78.0), Id::unique(("heute-zeile", it.day, it.time, &it.text)), Sense::click());
        ui.painter().text(pos2(r.left() + 86.0, r.center().y), Align2::CENTER_CENTER, KINDS[it.kind].icon, theme::sans(14.0), tone(it.kind).gamma_multiply(if it.done || it.skip { 0.4 } else { 1.0 }));
        let col = if it.done || it.skip { p.faint } else if s.hovered() { EMBER } else if past && !tick { p.muted } else { p.text };
        // woher die Aufgabe kommt, sonst sagt „Ferrari 360“ zu wenig
        let mut room = r.width() - 104.0;
        if let From::Task(n, _) = &it.from {
            let g = clip(ui, crate::vault::title(n), theme::sans(12.0), p.faint, 130.0);
            room -= g.size().x + 12.0;
            ui.painter().galley(pos2(r.right() - g.size().x, r.center().y - g.size().y / 2.0), g, p.faint);
        }
        let g = clip(ui, &it.text, theme::sans(14.0), col, room);
        let at = pos2(r.left() + 102.0, r.center().y - g.size().y / 2.0);
        if it.done {
            ui.painter().hline(at.x..=at.x + g.size().x, r.center().y + 1.0, Stroke::new(1.0, p.faint));
        }
        ui.painter().galley(at, g, p.text);
        let open = match &it.from {
            From::Task(n, _) | From::Due(n) => Some(n.clone()),
            From::Routine(_) => logs::find(&self.v, "Routinen").ok(),
            From::Calendar(_) => None,
        };
        let s = match &it.from {
            From::Calendar(q) => s.on_hover_text(format!("{} · aus {q}", it.text)),
            _ => s.on_hover_text(&it.text),
        };
        let mut op = None;
        if tick || matches!(it.from, From::Task(..)) {
            s.context_menu(|ui| op = self.item_menu(ui, t.day, it));
        }
        if let Some(op) = op {
            self.do_op(&op);
        }
        if let Some(n) = open.filter(|_| s.on_hover_cursor(CursorIcon::PointingHand).clicked()) {
            acts.push(Act::Open(n, Where::Here));
        }
    }

    fn do_op(&mut self, op: &Value) {
        match self.change(op) {
            Ok(t) => self.toast(t, false),
            Err(e) => self.toast(e, true),
        }
    }

    /// Rechtsklick auf einen Eintrag: dieselben Griffe wie am Handy
    fn item_menu(&self, ui: &mut Ui, today: NaiveDate, it: &Item) -> Option<Value> {
        let now = Local::now().to_rfc3339();
        if let From::Task(n, line) = &it.from {
            let l = self.v.notes.get(n)?.text.lines().nth(*line)?.trim_start_matches(['>', ' ', '\t']).to_string();
            let full = crate::md::plain(crate::md::list_head(&l).map_or(&*l, |h| &l[h.text..])).trim().to_string();
            if it.done {
                ui.label("Schon erledigt");
                return None;
            }
            let mon = today + Duration::days(7 - today.weekday().num_days_from_monday() as i64);
            for (t, d) in [("Auf heute", Some(today)), ("Auf morgen", Some(today + Duration::days(1))), ("Auf nächste Woche", Some(mon)), ("Ohne Datum", None)] {
                if d != Some(it.day) && ui.button(t).clicked() {
                    return Some(json!({"op": "verschieben", "notiz": n, "aufgabe": full, "auf": d.map(|d| d.to_string()).unwrap_or_default()}));
                }
            }
            return None;
        }
        let set = |on: bool, skip: bool| Some(json!({"op": "haken", "tag": it.day.to_string(), "zeit": it.time.map(|z| z.format("%H:%M").to_string()), "text": it.text, "art": KINDS[it.kind].id, "an": on, "aus": skip, "erstellt": now}));
        if it.skip || it.done {
            return if ui.button("Wieder offen").clicked() { set(false, it.skip) } else { None };
        }
        if ui.button("Erledigt").clicked() {
            return set(true, false);
        }
        if ui.button("Heute auslassen").clicked() { set(true, true) } else { None }
    }

    fn day_card(&mut self, ui: &mut Ui, t: &Today, acts: &mut Vec<Act>) {
        let p = self.pal;
        card(ui, &p, false, |ui| {
            let open = t.now.iter().filter(|i| !i.done && !(matches!(i.from, From::Calendar(_)) && i.kind >= logs::IDEA)).count();
            ui.horizontal(|ui| {
                title(ui, "Heute", &p);
                ui.add_space(4.0);
                if !t.now.is_empty() {
                    ui.label(mono(&if open == 0 { "alles erledigt".to_string() } else { format!("{open} offen") }, &p));
                }
            });
            ui.add_space(2.0);
            if t.now.is_empty() {
                note(ui, if t.routines.is_empty() { "Nichts geplant. Eine Notiz „Routinen“ mit Zeilen wie „- Mo Do 17:00 Gym #training“ füllt diese Liste." } else { "Heute steht nichts an." }, p.muted);
            }
            for i in &t.now {
                self.row(ui, t, i, acts);
            }
            if !t.next.is_empty() {
                ui.add_space(8.0);
                let mut day = t.day;
                for i in t.next.iter().take(9) {
                    if i.day != day {
                        day = i.day;
                        ui.add_space(4.0);
                        let n = (day - t.day).num_days();
                        ui.label(mono(&if n == 1 { "Morgen".to_string() } else { format!("{} {}", DAYS[day.weekday().num_days_from_monday() as usize], day.format("%d.%m.")) }, &p));
                    }
                    self.row(ui, t, i, acts);
                }
            }
        });
    }

    fn log_card(&mut self, ui: &mut Ui, t: &Today, acts: &mut Vec<Act>) {
        let p = self.pal;
        card(ui, &p, false, |ui| {
            title(ui, "Log", &p);
            ui.add_space(2.0);
            let from = t.day - Duration::days(6);
            let mut day = None;
            let list: Vec<_> = t.entries.iter().rev().filter(|e| e.day >= from).take(14).collect();
            if list.is_empty() {
                note(ui, "Noch nichts geloggt. Alles, was du oben eintippst, steht auch in deiner Tagesnotiz.", p.muted);
            }
            for e in list {
                if day != Some(e.day) {
                    day = Some(e.day);
                    let n = (t.day - e.day).num_days();
                    ui.add_space(3.0);
                    ui.label(mono(&match n { 0 => "Heute".to_string(), 1 => "Gestern".into(), _ => format!("{} {}", DAYS[e.day.weekday().num_days_from_monday() as usize], e.day.format("%d.%m.")) }, &p));
                }
                if self.today.edit.as_ref().is_some_and(|x| x.0 == *e) {
                    let (old, mut text) = self.today.edit.take().unwrap();
                    let s = ui.add(TextEdit::singleline(&mut text).id(Id::unique("log-aendern")).desired_width(f32::INFINITY));
                    let (enter, esc) = ui.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
                    if enter && !text.trim().is_empty() {
                        self.do_op(&json!({"op": "bessern", "tag": old.day.to_string(), "zeit": old.time, "text": old.text, "art": KINDS[old.kind].id, "neu": {"text": text}}));
                    } else if !esc && !s.lost_focus() {
                        s.request_focus();
                        self.today.edit = Some((old, text));
                    }
                    continue;
                }
                let mut j = egui::text::LayoutJob::simple(e.text.clone(), theme::sans(13.5), p.text, ui.available_width() - 80.0);
                j.wrap.max_rows = 3;
                let g = ui.painter().layout_job(j);
                let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y.max(18.0) + 6.0), Sense::click());
                if s.hovered() {
                    ui.painter().rect_filled(r.expand2(vec2(6.0, 0.0)), 7, p.raised);
                }
                ui.painter().text(r.min + vec2(0.0, 12.0), Align2::LEFT_CENTER, &e.time, theme::mono(12.0), p.muted);
                ui.painter().text(r.min + vec2(58.0, 12.0), Align2::CENTER_CENTER, KINDS[e.kind].icon, theme::sans(14.5), tone(e.kind));
                ui.painter().galley(r.min + vec2(74.0, 3.0), g, p.text);
                let mut op = None;
                s.context_menu(|ui| {
                    if ui.button("Ändern").clicked() {
                        self.today.edit = Some((e.clone(), e.text.clone()));
                    }
                    if ui.button("Löschen").clicked() {
                        op = Some(json!({"op": "streichen", "tag": e.day.to_string(), "zeit": e.time, "text": e.text, "art": KINDS[e.kind].id}));
                    }
                });
                if let Some(op) = op {
                    self.do_op(&op);
                }
                if s.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Tagesnotiz öffnen, Rechtsklick zum Ändern").clicked() {
                    if let Ok((_, path)) = crate::daily_path(&self.cfg, e.day.and_hms_opt(12, 0, 0).unwrap()) {
                        acts.push(Act::Open(path, Where::Here));
                    }
                }
            }
        });
    }

    /// Mo bis So: Punkt = gemacht, Ring = geplant
    fn week_card(&mut self, ui: &mut Ui, t: &Today) {
        let p = self.pal;
        card(ui, &p, false, |ui| {
            title(ui, "Diese Woche", &p);
            ui.add_space(2.0);
            let mo = t.day - Duration::days(t.day.weekday().num_days_from_monday() as i64);
            let kinds = [logs::TRAINING, 1, 3, 4];
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0 + 29.0 * kinds.len() as f32), Sense::hover());
            let q = ui.painter();
            let x = |i: usize| r.left() + 112.0 + (r.width() - 172.0) * i as f32 / 6.0;
            for i in 0..7 {
                let on = mo + Duration::days(i as i64) == t.day;
                if on {
                    q.rect_filled(Rect::from_min_max(pos2(x(i) - 13.0, r.top()), pos2(x(i) + 13.0, r.bottom())), 8, p.raised);
                }
                q.text(pos2(x(i), r.top() + 10.0), Align2::CENTER_CENTER, &DAYS[i][..2], theme::mono(11.0), if on { p.text } else { p.muted });
            }
            for (n, k) in kinds.into_iter().enumerate() {
                let y = r.top() + 36.0 + 29.0 * n as f32;
                q.text(pos2(r.left() + 8.0, y), Align2::CENTER_CENTER, KINDS[k].icon, theme::sans(15.0), tone(k));
                q.text(pos2(r.left() + 24.0, y), Align2::LEFT_CENTER, KINDS[k].name, theme::sans(13.0), p.text);
                let (mut done, mut plan) = (0, 0);
                for i in 0..7 {
                    let d = mo + Duration::days(i as i64);
                    let have = t.entries.iter().filter(|e| e.day == d && e.kind == k).count();
                    let want = t.plan.contains(&(d, k)) as usize;
                    plan += (want > 0) as usize;
                    done += (have > 0) as usize;
                    let c = pos2(x(i), y);
                    if have > 0 {
                        q.circle_filled(c, if have >= want { 6.0 } else { 4.0 }, tone(k));
                    }
                    if want > have {
                        q.circle_stroke(c, 6.0, Stroke::new(1.3, tone(k).gamma_multiply(if d < t.day { 0.25 } else { 0.6 })));
                    } else if have == 0 {
                        q.circle_filled(c, 1.5, p.line);
                    }
                }
                q.text(pos2(r.right(), y), Align2::RIGHT_CENTER, if plan > 0 { format!("{done}/{plan}") } else { done.to_string() }, theme::mono(12.0), p.muted);
            }
        });
    }

    fn weight_card(&mut self, ui: &mut Ui, t: &Today) {
        let p = self.pal;
        card(ui, &p, false, |ui| {
            title(ui, "Gewicht", &p);
            let Some((d, kg)) = t.weight.last().copied() else {
                note(ui, &format!("Tipp morgens einfach „72,8 kg“ ein, dann entsteht hier dein Verlauf{}.", t.goal.map_or(String::new(), |g| format!(" bis {} kg", num(g, 0)))), p.muted);
                return;
            };
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} kg", num(kg, 1))).font(theme::disp(25.0)).color(tone(WEIGHT)));
                let mut s = if d == t.day { "heute".to_string() } else { format!("am {}", d.format("%d.%m.")) };
                if let Some(g) = t.goal {
                    s += &if kg >= g { format!("  ·  Ziel {} kg erreicht", num(g, 0)) } else { format!("  ·  noch {} kg bis {}", num(g - kg, 1), num(g, 0)) };
                }
                note(ui, &s, p.muted);
            });
            if t.weight.len() < 2 {
                return;
            }
            let v = &t.weight[t.weight.len().saturating_sub(60)..];
            let (lo, hi) = v.iter().map(|x| x.1).chain(t.goal).fold((f64::MAX, f64::MIN), |a, x| (a.0.min(x), a.1.max(x)));
            let (lo, hi) = (lo - 0.6, hi + 0.6);
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
            let days = (v.last().unwrap().0 - v[0].0).num_days().max(1) as f32;
            let at = |x: &(NaiveDate, f64)| pos2(r.left() + 4.0 + (r.width() - 8.0) * (x.0 - v[0].0).num_days() as f32 / days, r.bottom() - r.height() * ((x.1 - lo) / (hi - lo)) as f32);
            let q = ui.painter();
            if let Some(g) = t.goal {
                let y = at(&(v[0].0, g)).y;
                q.extend(Shape::dashed_line(&[pos2(r.left(), y), pos2(r.right(), y)], Stroke::new(1.0, EMBER.gamma_multiply(0.7)), 5.0, 4.0));
                q.text(pos2(r.right(), y + 3.0), Align2::RIGHT_TOP, format!("Ziel {} kg", num(g, 0)), theme::mono(10.5), EMBER);
            }
            q.add(Shape::line(v.iter().map(at).collect(), Stroke::new(2.0, tone(WEIGHT))));
            v.iter().for_each(|x| {
                q.circle_filled(at(x), 3.0, tone(WEIGHT));
            });
            note(ui, &format!("{} seit {}", count(v.len(), "Eintrag", "Einträge"), v[0].0.format("%d.%m.%Y")), p.faint);
        });
    }
}
