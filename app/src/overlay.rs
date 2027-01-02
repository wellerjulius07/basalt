//! Alles, was über dem Fenster liegt: Schnellwahl, Dialoge, Präsentation, Meldungen.
use crate::editor::Env;
use crate::theme::{self, ACCENTS, Pal};
use crate::ui::{at, dot, field, head, icon, row};
use crate::{sync, vault};
use crate::{Act, App, C, COMMANDS, Dialog, PickMode, View, Where, editor, hit, key_text, md, reader, search};
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Align, Align2, Color32, Frame, Id, Key, Layout, Margin, Modifiers, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;
use std::ops::Range;

struct Item {
    name: String,
    sub: String,
    dot: Option<Color32>,
    hits: Vec<Range<usize>>,
    act: Option<Act>,
    path: String,
}

impl App {
    fn pick_items(&self, mode: PickMode, q: &str) -> Vec<Item> {
        let p = self.pal;
        let mut v: Vec<(f32, Item)> = vec![];
        if mode == PickMode::Commands {
            for (c, n, key) in COMMANDS.iter().filter(|c| c.0 != C::Palette) {
                let label = crate::i18n::command_name(self.cfg.lang, *c, *n);
                if let Some((s, hits)) = search::fuzzy(q, label) {
                    v.push((s, Item { name: label.to_string(), sub: key.map(|(m, k)| key_text(m, k)).unwrap_or_default(), dot: None, hits, act: Some(Act::Run(*c)), path: String::new() }));
                }
            }
        } else {
            let tpl = mode == PickMode::Templates;
            let pre = format!("{}/", self.cfg.tpl_dir);
            let all: Vec<&String> = if q.is_empty() && !tpl {
                self.recent.iter().filter(|f| self.view().path() != Some(f)).collect()
            } else {
                let files = self.v.files.keys().filter(|f| !tpl && (vault::is_image(f) || f.ends_with(".canvas")));
                self.v.notes.keys().chain(files).filter(|f| !tpl || f.starts_with(&pre)).collect()
            };
            for f in all {
                let t = vault::title(f);
                let col = Some(dot(&self.v, f, &p));
                // Name zählt mehr als Pfad
                if let Some((s, hits)) = search::fuzzy(q, t).or_else(|| search::fuzzy(q, f).map(|(s, _)| (s - 1.0, vec![]))) {
                    v.push((s, Item { name: t.into(), sub: vault::parent(f).into(), dot: col, hits, act: None, path: f.clone() }));
                }
                for al in self.v.notes.get(f).map(|n| n.meta.prop("aliases")).unwrap_or_default().iter().filter(|_| !q.is_empty()) {
                    if let Some((s, hits)) = search::fuzzy(q, al) {
                        v.push((s, Item { name: al.clone(), sub: format!("→ {t}"), dot: col, hits, act: None, path: f.clone() }));
                    }
                }
            }
        }
        if !q.is_empty() {
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
        }
        v.truncate(60);
        v.into_iter().map(|x| x.1).collect()
    }

    pub fn picker(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some(mut k) = self.pick.take() else { return };
        let p = self.pal;
        let q = k.q.trim().to_string();
        let v = self.pick_items(k.mode, &q);
        let notes = k.mode == PickMode::Notes;
        let make = (notes && !q.is_empty()).then(|| vault::clean(&q)).flatten().filter(|n| self.v.resolve(n, "").is_none());
        let count = v.len() + make.is_some() as usize;
        let none = Modifiers::NONE;
        let (up, down, esc) = (hit(ctx, none, Key::ArrowUp), hit(ctx, none, Key::ArrowDown), hit(ctx, none, Key::Escape));
        let enter = ctx.input_mut(|i| {
            let m = i.modifiers;
            i.consume_key(m, Key::Enter).then_some(m)
        });
        if count > 0 {
            k.sel = (k.sel.min(count - 1) + count + down as usize - up as usize) % count;
        }
        let mut run: Option<(usize, Modifiers)> = enter.map(|m| (k.sel, m));
        let screen = ctx.content_rect();
        let area = egui::Modal::default_area(Id::unique("auswahl")).anchor(Align2::CENTER_TOP, vec2(0.0, 84.0));
        let frame = Frame::new().fill(p.island).stroke(Stroke::new(1.0, p.line)).corner_radius(14).shadow(p.shadow()).inner_margin(10);
        let shade = Color32::from_black_alpha(if p.dark { 110 } else { 50 });
        let m = egui::Modal::new(Id::unique("auswahl")).area(area).backdrop_color(shade).frame(frame).show(ctx, |ui| {
            ui.set_width(600.0f32.min(screen.width() - 40.0));
            let hint = match k.mode {
                PickMode::Notes => "Name einer Notiz, oder ein neuer",
                PickMode::Commands => "Befehl suchen",
                PickMode::Templates => "Vorlage wählen",
            };
            let s = ui.add(TextEdit::singleline(&mut k.q).id(Id::unique("auswahlfeld")).font(theme::sans(17.0)).hint_text(hint).frame(Frame::NONE).margin(Margin::symmetric(8, 8)).desired_width(f32::INFINITY));
            s.request_focus();
            if s.changed() {
                k.sel = 0;
            }
            ui.add_space(4.0);
            ui.spacing_mut().item_spacing.y = 1.0;
            ScrollArea::vertical().max_height((screen.height() - 260.0).clamp(120.0, 440.0)).show(ui, |ui| {
                for (i, it) in v.iter().enumerate() {
                    let (b, s) = row(ui, 34.0, i == k.sel, &p);
                    let mut x = b.left() + 12.0;
                    if let Some(c) = it.dot {
                        ui.painter().circle_filled(pos2(x + 3.0, b.center().y), 4.0, c);
                        x += 18.0;
                    }
                    let mut j = LayoutJob::default();
                    for (n, ch) in it.name.chars().enumerate() {
                        let on = it.hits.iter().any(|r| r.contains(&n));
                        j.append(ch.encode_utf8(&mut [0; 4]), 0.0, TextFormat::simple(if on { theme::bold(14.5) } else { theme::sans(14.5) }, if on { p.accent } else { p.text }));
                    }
                    j.wrap = egui::text::TextWrapping::truncate_at_width(b.width() * 0.66);
                    let g = ui.painter().layout_job(j);
                    ui.painter().galley(pos2(x, b.center().y - g.size().y / 2.0), g, p.text);
                    ui.painter().text(b.right_center() - vec2(12.0, 0.0), Align2::RIGHT_CENTER, &it.sub, theme::sans(12.5), p.faint);
                    if i == k.sel && (up || down) {
                        s.scroll_to_me(None);
                    }
                    if s.clicked() {
                        run = Some((i, ui.input(|i| i.modifiers)));
                    }
                }
                if let Some(n) = &make {
                    let (b, s) = row(ui, 34.0, k.sel == v.len(), &p);
                    ui.painter().text(b.left_center() + vec2(10.0, 0.0), Align2::LEFT_CENTER, format!("{}  „{n}“ anlegen", ico::PLUS), theme::sans(14.5), p.accent);
                    if s.clicked() {
                        run = Some((v.len(), none));
                    }
                }
                if count == 0 {
                    ui.add_space(6.0);
                    let t = if k.mode == PickMode::Templates { format!("Leg Vorlagen in den Ordner „{}“.", self.cfg.tpl_dir) } else { "Nichts gefunden.".into() };
                    ui.label(RichText::new(t).color(p.muted));
                }
            });
            if notes {
                ui.add_space(6.0);
                ui.label(RichText::new("  Enter öffnen    Strg+Enter neuer Tab    Strg+Alt+Enter daneben    Umschalt+Enter anlegen").size(12.0).color(p.faint));
            }
        });
        let Some((i, md)) = run else {
            if !esc && !m.should_close() {
                self.pick = Some(k);
            }
            return;
        };
        if md.shift || i >= v.len() {
            if let Some(n) = make.or_else(|| vault::clean(&q)).filter(|_| notes && !q.is_empty()) {
                self.create(ctx, &format!("{n}.md"), "", if md.command { Where::Tab } else { Where::Here });
            }
            return;
        }
        let Some(it) = v.into_iter().nth(i) else { return };
        match it.act {
            Some(a) => acts.push(a),
            None if notes => acts.push(Act::Open(it.path, Where::from(md))),
            None => {
                if let Some(n) = self.note() {
                    let t = self.template(&it.path, vault::title(&n), chrono::Local::now().naive_local()).unwrap_or_default();
                    let mut x = std::mem::take(&mut self.v.notes.get_mut(&n).unwrap().text);
                    self.ed(&n).cmd(ctx, &mut x, editor::Cmd::Insert(t));
                    self.v.notes.get_mut(&n).unwrap().text = x;
                    self.v.touch(&n);
                }
            }
        }
    }

    pub fn dialogs(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some(mut d) = self.dialog.take() else { return };
        let p = self.pal;
        let (mut close, mut ok) = (false, false);
        let wide = matches!(d, Dialog::Settings | Dialog::Versions(..));
        let frame = Frame::new().fill(p.island).stroke(Stroke::new(1.0, p.line)).corner_radius(14).shadow(p.shadow()).inner_margin(22);
        let m = egui::Modal::new(Id::unique("dialog")).backdrop_color(Color32::from_black_alpha(if p.dark { 130 } else { 60 })).frame(frame).show(ctx, |ui| {
            ui.set_width(if wide { 560.0 } else { 400.0 });
            let title = |ui: &mut Ui, t: &str| {
                ui.label(RichText::new(t).font(theme::disp(20.0)));
                ui.add_space(8.0);
            };
            let mut buttons = |ui: &mut Ui, yes: &str, red: bool| {
                ui.add_space(14.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let c = if red { p.red() } else { p.accent };
                    ok |= ui.add(egui::Button::new(RichText::new(yes).font(theme::semi(13.5)).color(p.on_accent())).fill(c)).clicked();
                    close |= ui.button("Abbrechen").clicked();
                });
            };
            match &mut d {
                Dialog::New { dir, text, folder } => {
                    title(ui, if *folder { "Neuer Ordner" } else { "Neue Notiz" });
                    if !dir.is_empty() {
                        ui.label(RichText::new(format!("In „{dir}“")).color(p.muted));
                    }
                    field(ui, text, "Name", &p, Id::unique("dialogfeld")).request_focus();
                    buttons(ui, "Anlegen", false);
                }
                Dialog::Rename { text, fix, links, .. } => {
                    title(ui, "Umbenennen");
                    field(ui, text, "Neuer Name", &p, Id::unique("dialogfeld")).request_focus();
                    if *links > 0 {
                        ui.add_space(6.0);
                        ui.checkbox(fix, format!("Links in {links} {} mit anpassen", if *links == 1 { "Notiz" } else { "Notizen" }));
                    }
                    buttons(ui, "Umbenennen", false);
                }
                Dialog::Delete(f) => {
                    title(ui, &format!("„{}“ löschen?", vault::title(f)));
                    let n = self.v.back.get(f).map_or(0, Vec::len);
                    let pre = format!("{f}/");
                    let inside = self.v.notes.keys().chain(self.v.files.keys()).filter(|k| k.starts_with(&pre)).count();
                    let mut t = "Kommt in den Papierkorb von Windows und lässt sich dort zurückholen.".to_string();
                    if inside > 0 {
                        t = format!("Der Ordner enthält {inside} {}. {t}", if inside == 1 { "Datei" } else { "Dateien" });
                    }
                    if n > 0 {
                        t += &format!(" {n} {} hierher.", if n == 1 { "Notiz verweist" } else { "Notizen verweisen" });
                    }
                    ui.label(RichText::new(t).color(p.muted));
                    buttons(ui, "Löschen", true);
                }
                Dialog::Versions(f, list, pick) => {
                    title(ui, &format!("Frühere Stände von „{}“", vault::title(f)));
                    if list.is_empty() {
                        ui.label(RichText::new("Noch keine. Beim Schreiben wird höchstens alle fünf Minuten der vorige Stand für sieben Tage aufgehoben.").color(p.muted));
                    }
                    ui.horizontal_top(|ui| {
                        ScrollArea::vertical().id_salt("stände").max_height(320.0).show(ui, |ui| {
                            ui.set_width(150.0);
                            for (t, file) in list.iter() {
                                let d = chrono::DateTime::from_timestamp(*t as i64, 0).unwrap_or_default().with_timezone(&chrono::Local).naive_local();
                                if ui.selectable_label(false, crate::moment("D. MMM, HH:mm", d)).clicked() {
                                    *pick = std::fs::read_to_string(file).ok().map(|s| s.replace("\r\n", "\n"));
                                }
                            }
                        });
                        if let Some(t) = pick {
                            ScrollArea::vertical().id_salt("stand").max_height(320.0).show(ui, |ui| ui.label(RichText::new(t.as_str()).font(theme::mono(12.5))));
                        }
                    });
                    if pick.is_some() {
                        buttons(ui, "Diesen Stand zurückholen", false);
                    }
                }
                Dialog::Settings => {
                    title(ui, crate::i18n::pick(self.cfg.lang, "Einstellungen", "Settings"));
                    let h = ctx.content_rect().height() - 130.0;
                    ScrollArea::vertical().max_height(h).min_scrolled_height(h).show(ui, |ui| self.settings(ui));
                }
            }
        });
        let typed = matches!(d, Dialog::New { .. } | Dialog::Rename { .. });
        ok |= typed && ctx.input(|i| i.key_pressed(Key::Enter));
        if !ok {
            if !close && !m.should_close() {
                self.dialog = Some(d);
            }
            return;
        }
        match d {
            Dialog::New { dir, text, folder } => match vault::clean(&text) {
                Some(n) if folder => {
                    let f = vault::join(&dir, &n);
                    match std::fs::create_dir_all(self.v.abs(&f)) {
                        Ok(()) => {
                            self.v.scan();
                            self.open_dirs.extend([dir, f]);
                        }
                        Err(e) => self.toast(format!("Ordner konnte nicht angelegt werden: {e}"), true),
                    }
                }
                Some(n) => {
                    self.open_dirs.insert(dir.clone());
                    self.create(ctx, &vault::join(&dir, &format!("{}.md", n.trim_end_matches(".md"))), "", Where::Here);
                }
                None => {
                    self.toast("Der Name darf nicht leer sein und keines dieser Zeichen enthalten: \\ : * ? \" < > |", true);
                    self.dialog = Some(Dialog::New { dir, text, folder });
                }
            },
            Dialog::Rename { path, text, fix, links } => match vault::clean(&text).filter(|t| !t.contains('/')) {
                Some(n) => {
                    let folder = self.v.folders.contains(&path);
                    let e = [".md", ".canvas"].into_iter().find(|e| !folder && path.ends_with(e)).unwrap_or("");
                    self.rename(&path, &vault::join(vault::parent(&path), &format!("{n}{e}")), fix);
                }
                None => {
                    self.toast("Dieser Name geht nicht. Nicht erlaubt sind \\ / : * ? \" < > |", true);
                    self.dialog = Some(Dialog::Rename { path, text, fix, links });
                }
            },
            Dialog::Delete(f) => self.delete(&f),
            Dialog::Versions(f, _, Some(t)) => {
                if let Some(n) = self.v.notes.get_mut(&f) {
                    n.text = t;
                    self.v.touch(&f);
                    acts.push(Act::Open(f, Where::Here));
                }
            }
            _ => {}
        }
    }

    fn settings(&mut self, ui: &mut Ui) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        let lang = self.cfg.lang;
        let tr = |de: &'static str, en: &'static str| crate::i18n::pick(lang, de, en);
        let (mut re, mut any) = (false, false);
        let mut share = None;
        let mut save_skip: Option<String> = None;
        let line = |ui: &mut Ui, t: &str, f: &mut dyn FnMut(&mut Ui)| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(220.0, 32.0), Sense::hover());
                ui.painter().text(r.left_center(), Align2::LEFT_CENTER, t, theme::sans(14.0), p.text);
                f(ui);
            });
        };
        let c = &mut self.cfg;
        line(ui, tr("Sprache", "Language"), &mut |ui| {
            any |= ui.selectable_value(&mut c.lang, crate::i18n::Lang::De, "Deutsch").clicked();
            any |= ui.selectable_value(&mut c.lang, crate::i18n::Lang::En, "English").clicked();
        });
        line(ui, tr("Farbwelt", "Theme"), &mut |ui| {
            re |= ui.selectable_value(&mut c.dark, true, tr("Dunkel", "Dark")).clicked();
            re |= ui.selectable_value(&mut c.dark, false, tr("Hell", "Light")).clicked();
        });
        line(ui, tr("Akzentfarbe", "Accent color"), &mut |ui| {
            for (i, (n, ..)) in ACCENTS.iter().enumerate() {
                let (r, s) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
                let col = Pal::new(c.dark, i).accent;
                ui.painter().circle_filled(r.center(), 9.0, col);
                if c.accent == i {
                    ui.painter().circle_stroke(r.center(), 12.5, Stroke::new(2.0, col));
                }
                if s.on_hover_text(*n).clicked() {
                    c.accent = i;
                    re = true;
                }
            }
        });
        line(ui, tr("Textgröße", "Font size"), &mut |ui| any |= ui.add(egui::Slider::new(&mut c.size, 10.0..=30.0).step_by(1.0)).changed());
        line(ui, tr("Lesbare Zeilenbreite", "Readable line width"), &mut |ui| any |= ui.checkbox(&mut c.narrow, tr("auf 700 Punkte begrenzen", "limit to 700 px")).changed());
        line(ui, tr("Notizen öffnen", "Open notes"), &mut |ui| {
            any |= ui.selectable_value(&mut c.read, false, tr("zum Schreiben", "for editing")).clicked();
            any |= ui.selectable_value(&mut c.read, true, tr("zum Lesen", "for reading")).clicked();
        });
        line(ui, tr("Vor dem Löschen", "Before deleting"), &mut |ui| any |= ui.checkbox(&mut c.ask, tr("nachfragen", "ask for confirmation")).changed());
        ui.add_space(8.0);
        head(ui, tr("Tagesnotizen und Vorlagen", "Daily notes and templates"), &p);
        for (i, (t, s, h)) in [
            (tr("Ordner der Tagesnotizen", "Daily notes folder"), &mut c.daily_dir, tr("Hauptordner", "Vault root")),
            (tr("Datumsformat", "Date format"), &mut c.daily_fmt, "YYYY-MM-DD"),
            (tr("Vorlage für Tagesnotizen", "Daily note template"), &mut c.daily_tpl, tr("keine", "none")),
            (tr("Ordner der Vorlagen", "Templates folder"), &mut c.tpl_dir, tr("Vorlagen", "Templates")),
        ]
        .into_iter()
        .enumerate()
        {
            line(ui, t, &mut |ui| any |= field(ui, s, h, &p, Id::unique(("einstellung", i))).changed());
        }
        ui.add_space(8.0);
        head(ui, tr("Handy", "Mobile"), &p);
        match sync::Link::load(&self.home) {
            None => {
                ui.label(RichText::new(tr("Noch nicht verbunden. Die Zwischenstation richtet einrichten.ps1 im Ordner relay ein.", "Not connected yet. Set up the relay with einrichten.ps1 in the relay folder.")).color(p.muted));
            }
            Some(l) => {
                let id = Id::unique("handy-code");
                let mut show = ui.data(|d| d.get_temp(id).unwrap_or(false));
                ui.horizontal(|ui| {
                    if ui.button(if show { tr("Code verbergen", "Hide code") } else { tr("Handy verbinden", "Connect phone") }).clicked() {
                        show = !show;
                        ui.data_mut(|d| d.insert_temp(id, show));
                    }
                    ui.label(RichText::new(sync::status(&self.home)).size(12.5).color(p.muted));
                });
                if show {
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        code(ui, &l.url());
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            ui.label(tr("Mit der Kamera vom Handy ansehen und dem Link folgen.", "Scan with your phone camera and follow the link."));
                            ui.label(RichText::new(tr("Der Code ist wie ein Passwort: Wer ihn hat, sieht deinen Tag und kann loggen.", "Treat this code like a password: anyone with it can view your day and add logs.")).color(p.muted));
                        });
                    });
                }
            }
        }
        if let Some(l) = sync::Link::load(&self.home) {
            ui.add_space(8.0);
            head(ui, tr("Notizen aufs Handy", "Notes on phone"), &p);
            let hint = if l.has_skip() {
                match lang {
                    crate::i18n::Lang::De => format!("Nur angehakte Bereiche gehen verschlüsselt hinaus. Notizen, Aufgaben und Fristen mit {} bleiben hier; Kalender und eigene Logs gehen mit.", l.words()),
                    crate::i18n::Lang::En => format!("Only checked areas are synced encrypted. Notes, tasks, and deadlines matching {} stay on this PC; calendar and logs still sync.", l.words()),
                }
            } else {
                tr(
                    "Nur angehakte Bereiche gehen verschlüsselt hinaus. Filterwörter halten passende Notizen, Aufgaben und Fristen am PC; Kalender und eigene Logs gehen mit.",
                    "Only checked areas are synced encrypted. Exclusion words keep matching notes, tasks, and deadlines on this PC; calendar and logs still sync.",
                )
                .into()
            };
            ui.label(RichText::new(hint).size(12.5).color(p.muted));
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for a in self.cos.areas.iter().filter(|a| !a.members.is_empty()) {
                    let mut on = l.areas.contains(&a.name);
                    if ui.checkbox(&mut on, format!("{} ({})", a.name, a.members.len())).changed() {
                        share = Some((a.name.clone(), on));
                    }
                }
            });
            ui.add_space(6.0);
            let skip_id = Id::unique("handy-ohne-text");
            let mut draft = ui.data(|d| d.get_temp::<String>(skip_id)).unwrap_or_else(|| l.skip_words().join(", "));
            let mut apply_skip = false;
            line(ui, tr("Filterwörter (ohne)", "Exclusion words"), &mut |ui| {
                let w = (ui.available_width() - 105.0).max(120.0);
                let resp = Frame::new()
                    .fill(p.raised)
                    .corner_radius(9)
                    .inner_margin(Margin::symmetric(10, 7))
                    .show(ui, |ui| ui.add(TextEdit::singleline(&mut draft).id(Id::unique("handy-ohne-feld")).hint_text(tr("z. B. privat, vertraulich", "e.g. private, confidential")).frame(Frame::NONE).margin(Margin::ZERO).desired_width(w)))
                    .inner;
                let dirty = sync::parse_skip(&draft).as_slice() != l.skip_words();
                if dirty && resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                    apply_skip = true;
                }
                if ui.add_enabled(dirty, egui::Button::new(tr("Speichern", "Save"))).clicked() {
                    apply_skip = true;
                }
            });
            if apply_skip {
                save_skip = Some(draft);
                ui.data_mut(|d| d.remove::<String>(skip_id));
            } else {
                ui.data_mut(|d| d.insert_temp(skip_id, draft));
            }
        }
        ui.add_space(8.0);
        ui.label(RichText::new(tr("Fenster insgesamt größer oder kleiner: Strg und + oder −", "Zoom window in or out: Ctrl + or −")).size(12.5).color(p.faint));
        if let Some((a, on)) = share {
            if let Err(e) = sync::share(&self.home, &a, on) {
                self.toast(e, true);
            }
        }
        if let Some(raw) = save_skip {
            let words = sync::parse_skip(&raw);
            match sync::set_skip(&self.home, &words) {
                Ok(()) => self.toast(if words.is_empty() { tr("Filterwörter geleert.", "Exclusion words cleared.") } else { tr("Filterwörter gespeichert.", "Exclusion words saved.") }, false),
                Err(e) => self.toast(e, true),
            }
        }
        self.cfg_dirty |= any || re;
        if re {
            self.restyle(&ctx);
        }
    }

    pub fn show_slides(&mut self, ctx: &egui::Context, acts: &mut Vec<Act>) {
        let Some((f, mut i)) = self.slides.take() else { return };
        let Some(n) = self.v.notes.get(&f) else { return };
        let p = self.pal;
        // Folien trennt eine Linie --- mit Leerzeile davor
        let mut slides = vec![String::new()];
        let (mut code, mut blank) = (false, true);
        for l in n.text[n.meta.body..].lines() {
            code ^= md::fence(l).is_some();
            if !code && blank && l.trim() == "---" {
                slides.push(String::new());
            } else if let Some(s) = slides.last_mut() {
                s.push_str(l);
                s.push('\n');
            }
            blank = l.trim().is_empty();
        }
        let any = |k: &[Key]| k.iter().any(|k| hit(ctx, Modifiers::NONE, *k));
        let mut step = any(&[Key::ArrowRight, Key::Space, Key::PageDown, Key::Enter]) as i32 - any(&[Key::ArrowLeft, Key::PageUp]) as i32;
        let mut esc = any(&[Key::Escape]);
        let r = ctx.content_rect();
        egui::Area::new(Id::unique("folien")).order(egui::Order::Foreground).fixed_pos(r.min).show(ctx, |ui| {
            let (b, s) = ui.allocate_exact_size(r.size(), Sense::click());
            ui.painter().rect_filled(b, 0, p.ground);
            if s.clicked() {
                step += if s.interact_pointer_pos().is_some_and(|q| q.x < b.left() + b.width() * 0.25) { -1 } else { 1 };
            }
            i = (i as i32 + step).clamp(0, slides.len() as i32 - 1) as usize;
            let w = (b.width() * 0.72).min(1100.0);
            let size = (b.width() / 46.0).clamp(18.0, 34.0);
            let hid = Id::unique(("folie", i));
            let h = ui.data(|d| d.get_temp::<f32>(hid)).unwrap_or(0.0);
            let y = b.top() + ((b.height() - h) / 2.0).max(40.0);
            let mut c = at(ui, Rect::from_min_max(pos2(b.center().x - w / 2.0, y), pos2(b.center().x + w / 2.0, b.bottom() - 30.0)), ("folie", i));
            if i == 0 && !slides[0].trim_start().starts_with("# ") {
                c.label(RichText::new(vault::title(&f)).font(theme::disp(size * 2.0)));
                c.add_space(size * 0.6);
            }
            reader::R { e: Env { pal: &p, size, vault: &self.v, path: &f }, acts, depth: 1, peek: true }.show(&mut c, &md::blocks(&slides[i]));
            let h = c.min_rect().height();
            ui.data_mut(|d| d.insert_temp(hid, h));
            let done = Rect::from_min_size(b.left_bottom() - vec2(0.0, 3.0), vec2(b.width() * (i + 1) as f32 / slides.len() as f32, 3.0));
            ui.painter().rect_filled(done, 0, p.accent);
            ui.painter().text(b.right_bottom() - vec2(20.0, 18.0), Align2::RIGHT_BOTTOM, format!("{} / {}", i + 1, slides.len()), theme::sans(13.0), p.faint);
            let mut x = at(ui, Rect::from_min_size(b.right_top() + vec2(-50.0, 14.0), Vec2::splat(34.0)), "folien-zu");
            esc |= icon(&mut x, ico::X, "Beenden (Esc)", false, &p).clicked();
        });
        if !esc {
            self.slides = Some((f, i));
        }
    }

    pub fn show_toasts(&mut self, ctx: &egui::Context, full: Rect) {
        let p = self.pal;
        if self.toasts.is_empty() {
            return;
        }
        egui::Area::new(Id::unique("meldungen")).order(egui::Order::Tooltip).pivot(Align2::CENTER_BOTTOM).fixed_pos(full.center_bottom() - vec2(0.0, 74.0)).interactable(false).show(ctx, |ui| {
            for (t, _, bad) in &self.toasts {
                Frame::new().fill(p.raised).stroke(Stroke::new(1.0, if *bad { p.red() } else { p.line })).corner_radius(10).shadow(p.shadow()).inner_margin(Margin::symmetric(14, 9)).show(ui, |ui| {
                    ui.set_max_width(460.0);
                    ui.label(RichText::new(t).size(13.5));
                });
                ui.add_space(4.0);
            }
        });
    }

    /// Name der Datei am Zeiger, während man sie zieht
    pub fn ghost(&self, ctx: &egui::Context) {
        let (Some(f), Some(q)) = (egui::DragAndDrop::payload::<String>(ctx), ctx.input(|i| i.pointer.latest_pos())) else { return };
        let p = self.pal;
        let l = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("zieh")));
        let g = l.layout_no_wrap(vault::title(&f).into(), theme::sans(13.0), p.text);
        let r = Rect::from_min_size(q + vec2(14.0, 10.0), g.size() + vec2(18.0, 10.0));
        l.rect(r, 8, p.raised, Stroke::new(1.0, p.accent), StrokeKind::Inside);
        l.galley(r.min + vec2(9.0, 5.0), g, p.text);
    }

    /// Nur eine leere Ansicht offen?
    pub fn blank(&self) -> bool {
        self.view() == &View::Empty
    }
}

/// QR-Code, immer dunkel auf weiß, sonst erkennen ihn manche Kameras nicht
fn code(ui: &mut Ui, text: &str) {
    let Some(q) = sync::qr(text) else {
        ui.label("Die Adresse ist zu lang für den Code.");
        return;
    };
    const PX: f32 = 5.0;
    let (r, _) = ui.allocate_exact_size(Vec2::splat((q.len() + 8) as f32 * PX), Sense::hover());
    ui.painter().rect_filled(r, 8, Color32::WHITE);
    for (y, line) in q.iter().enumerate() {
        for x in (0..line.len()).filter(|x| line[*x]) {
            ui.painter().rect_filled(Rect::from_min_size(r.min + vec2(x as f32 + 4.0, y as f32 + 4.0) * PX, Vec2::splat(PX)), 0, Color32::BLACK);
        }
    }
}
