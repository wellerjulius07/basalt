//! Leseansicht: setzt die Blöcke einer Notiz.
use crate::editor::{self, Env, HEAD};
use crate::md::{self, Block, Link, Sty};
use crate::theme;
use crate::vault;
use crate::{Act, Where};
use eframe::egui::text::LayoutJob;
use eframe::egui::text_selection::LabelSelectionState;
use eframe::egui::{self, Color32, FontId, Frame, Margin, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;

pub struct R<'a> {
    pub e: Env<'a>,
    pub acts: &'a mut Vec<Act>,
    pub depth: u8,
    /// Vorschau: Links zeigen selbst keine weitere Vorschau
    pub peek: bool,
}

impl R<'_> {
    pub fn show(&mut self, ui: &mut egui::Ui, b: &[Block]) {
        ui.spacing_mut().item_spacing.y = 0.0;
        for (i, x) in b.iter().enumerate() {
            ui.push_id(i, |ui| self.block(ui, x));
        }
    }

    pub fn text(&mut self, ui: &mut egui::Ui, t: &str, size: f32, col: Color32, strong: bool, strike: bool) {
        let p = self.e.pal;
        let mut job = LayoutJob::default();
        job.wrap.max_width = ui.available_width();
        let mut spans: Vec<(usize, usize, Link)> = vec![];
        let mut n = 0;
        for s in md::inline(t).into_iter().filter(|s| !s.s.mark && !s.s.comment) {
            let missing = matches!(&s.s.link, Some(Link::Note(x, _)) if self.e.vault.resolve(x, self.e.path).is_none());
            let mut f = editor::fmt(&s.s, size, col, strong, p, missing);
            if strike {
                f.strikethrough = Stroke::new(1.0, p.muted);
            }
            let x = &t[s.r];
            let c = x.chars().count();
            if let Some(l) = s.s.link {
                spans.push((n, n + c, l));
            }
            n += c;
            job.append(x, 0.0, f);
        }
        if n == 0 {
            ui.add_space(size * 1.5);
            return;
        }
        let g = ui.painter().layout_job(job);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), g.size().y), Sense::click_and_drag());
        if !ui.is_rect_visible(rect) {
            return;
        }
        LabelSelectionState::label_text_selection(ui, &resp, rect.min, g.clone(), col, Stroke::NONE);
        let Some(pos) = resp.hover_pos() else { return };
        let c = g.cursor_from_pos(pos - rect.min).index.0;
        let near = (g.pos_from_cursor(g.cursor_from_pos(pos - rect.min)).left() - (pos.x - rect.left())).abs() < 20.0;
        let Some((_, _, l)) = spans.into_iter().find(|s| near && (s.0..s.1 + 1).contains(&c)) else { return };
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if resp.clicked() || resp.middle_clicked() {
            let w = if resp.middle_clicked() { Where::Tab } else { Where::from(ui.input(|i| i.modifiers)) };
            self.acts.push(Act::link(l, self.e.path, w));
        } else if !self.peek {
            if let Link::Note(x, _) = l {
                if let Some(f) = self.e.vault.resolve(&x, self.e.path).filter(|f| self.e.vault.notes.contains_key(f)) {
                    let (pal, size, v) = (self.e.pal, self.e.size, self.e.vault);
                    resp.on_hover_ui_at_pointer(|ui| peek(ui, v, &f, pal, size));
                } else {
                    resp.on_hover_text_at_pointer("Noch nicht angelegt – Klick legt die Notiz an");
                }
            }
        }
    }

    fn block(&mut self, ui: &mut egui::Ui, b: &Block) {
        let (p, size) = (self.e.pal, self.e.size);
        let w = ui.available_width();
        match b {
            Block::Space => ui.add_space(size * 0.75),
            Block::Head(n, t, line) => {
                ui.add_space(size * if *n < 3 { 0.9 } else { 0.5 });
                let r = ui.cursor().min;
                self.text(ui, t, size * HEAD[n - 1], p.text, true, false);
                ui.add_space(size * 0.2);
                let id = ui.ctx().data(|d| d.get_temp::<(String, usize)>(egui::Id::unique("springe")));
                if id.is_some_and(|x| x.0 == self.e.path && x.1 == *line) && self.depth == 0 {
                    ui.ctx().data_mut(|d| d.remove::<(String, usize)>(egui::Id::unique("springe")));
                    ui.scroll_to_rect(Rect::from_min_size(r - vec2(0.0, 20.0), vec2(10.0, 10.0)), Some(egui::Align::Min));
                }
            }
            Block::Para(t) => self.text(ui, t, size, p.text, false, false),
            Block::Item { depth, marker, task, text } => {
                let ind = size * (0.2 + 1.5 * *depth as f32);
                let head = size * 1.5;
                let y = ui.cursor().top();
                let x = ui.cursor().left();
                let q = ui.painter().clone();
                for d in 0..*depth {
                    let gx = x + size * (0.65 + 1.5 * d as f32);
                    q.vline(gx, y..=y + head, Stroke::new(1.0, p.line));
                }
                let c = pos2(x + ind + size * 0.45, y + head * 0.5 + size * 0.09);
                if let Some((line, ch)) = task {
                    let b = Rect::from_center_size(c, Vec2::splat(size * 0.95));
                    let r = ui.interact(b.expand(3.0), ui.scope_id().with("t"), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                    editor::checkbox(ui, b, *ch != ' ', r.hovered(), p);
                    if r.clicked() {
                        self.acts.push(Act::Task(self.e.path.into(), *line));
                    }
                } else if marker.is_empty() {
                    q.circle_filled(c + vec2(0.0, 1.0), size * 0.16, p.faint);
                } else {
                    q.text(pos2(x + ind + size * 1.15, y + head * 0.5), egui::Align2::RIGHT_CENTER, marker, theme::sans(size), p.muted);
                }
                let done = task.is_some_and(|t| t.1 != ' ');
                self.inset(ui, ind + size * 1.4, 0.0, |s, ui| s.text(ui, text, size, if done { p.muted } else { p.text }, false, done));
            }
            Block::Quote(v) => {
                let top = ui.cursor().min;
                self.inset(ui, 16.0, 4.0, |s, ui| s.show(ui, v));
                ui.painter().rect_filled(Rect::from_min_max(top, pos2(top.x + 3.0, ui.min_rect().bottom())), 2, p.accent);
            }
            Block::Callout { kind, fold, title, body, line } => {
                let (c, icon, name) = editor::callout_look(kind, p);
                let id = ui.scope_id().with(("callout", self.e.path, line));
                let mut open = ui.data(|d| d.get_temp(id)).unwrap_or(fold.unwrap_or(true));
                let bg = ui.painter().add(Shape::Noop);
                let top = ui.cursor().min;
                self.inset(ui, 14.0, 10.0, |s, ui| {
                    let r = ui.horizontal(|ui| {
                        ui.label(egui::RichText::new(icon).color(c).size(size * 1.15));
                        let t = if title.is_empty() { name } else { title };
                        s.text(ui, t, size, c, true, false);
                    });
                    if fold.is_some() {
                        let r = ui.interact(r.response.rect, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                        let i = if open { ico::CARET_DOWN } else { ico::CARET_RIGHT };
                        ui.painter().text(r.rect.right_center(), egui::Align2::RIGHT_CENTER, i, theme::sans(size * 0.9), c);
                        if r.clicked() {
                            open = !open;
                            ui.data_mut(|d| d.insert_temp(id, open));
                        }
                    }
                    if open && !body.is_empty() {
                        ui.add_space(4.0);
                        s.show(ui, body);
                    }
                });
                let r = Rect::from_min_max(top, pos2(top.x + w, ui.min_rect().bottom()));
                ui.painter().set(bg, Shape::rect_filled(r, 8, c.gamma_multiply(if p.dark { 0.11 } else { 0.1 })));
            }
            Block::Code(lang, t) => {
                ui.add_space(4.0);
                Frame::new().fill(p.raised).corner_radius(8).inner_margin(Margin::symmetric(14, 11)).show(ui, |ui| {
                    ui.set_width(w - 28.0);
                    egui::ScrollArea::horizontal().id_salt("code").show(ui, |ui| {
                        let g = ui.painter().layout_job(code(t, lang, size * 0.875, p));
                        let (r, resp) = ui.allocate_exact_size(g.size(), Sense::click_and_drag());
                        LabelSelectionState::label_text_selection(ui, &resp, r.min, g, p.text, Stroke::NONE);
                    });
                    let r = ui.max_rect();
                    let b = Rect::from_min_size(pos2(r.right() - 24.0, r.top() - 4.0), vec2(28.0, 24.0));
                    if ui.rect_contains_pointer(r.expand(12.0)) {
                        let c = ui.interact(b, ui.scope_id().with("kopieren"), Sense::click()).on_hover_text("Code kopieren");
                        ui.painter().text(b.center(), egui::Align2::CENTER_CENTER, ico::COPY, theme::sans(15.0), if c.hovered() { p.accent } else { p.muted });
                        if c.clicked() {
                            ui.ctx().copy_text(t.clone());
                        }
                    } else if !lang.is_empty() {
                        ui.painter().text(pos2(r.right(), r.top()), egui::Align2::RIGHT_TOP, lang, theme::sans(11.5), p.faint);
                    }
                });
                ui.add_space(4.0);
            }
            Block::Table(rows, align) => {
                ui.add_space(6.0);
                let n = rows[0].len().max(1);
                // Spaltenbreiten nach Inhalt, begrenzt auf die Zeile
                let want: Vec<f32> = (0..n).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|t| ui.painter().layout_no_wrap(md::plain(t), theme::bold(size), p.text).size().x).fold(30.0, f32::max) + 26.0).collect();
                // schmale Spalten behalten ihre Breite, die breiten teilen sich den Rest
                let mut order: Vec<f32> = want.clone();
                order.sort_by(f32::total_cmp);
                let (mut rest, mut cap) = (w, f32::INFINITY);
                for (i, x) in order.iter().enumerate() {
                    let fair = rest / (n - i) as f32;
                    if *x > fair {
                        cap = fair;
                        break;
                    }
                    rest -= x;
                }
                let ws: Vec<f32> = want.iter().map(|x| x.min(cap)).collect();
                let top = ui.cursor().min;
                let mut ys = vec![top.y];
                for (ri, row) in rows.iter().enumerate() {
                    let y = *ys.last().unwrap();
                    let (mut x, mut h) = (top.x, size * 1.5);
                    for c in 0..n {
                        let t = row.get(c).map(String::as_str).unwrap_or("");
                        let font = if ri == 0 { theme::bold(size) } else { theme::sans(size) };
                        let tw = ui.painter().layout_no_wrap(md::plain(t), font, p.text).size().x + 1.0;
                        let shift = match align.get(c) {
                            Some(0) => (ws[c] - 26.0 - tw).max(0.0) / 2.0,
                            Some(1) => (ws[c] - 26.0 - tw).max(0.0),
                            _ => 0.0,
                        };
                        let r = Rect::from_min_size(pos2(x + 13.0 + shift, y + 6.0), vec2(ws[c] - 26.0 - shift, 0.0));
                        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt((ri, c)));
                        self.text(&mut child, t, size, p.text, ri == 0, false);
                        h = h.max(child.min_rect().height());
                        x += ws[c];
                    }
                    ys.push(y + h + 12.0);
                }
                let total = Rect::from_min_max(top, pos2(top.x + ws.iter().sum::<f32>(), *ys.last().unwrap()));
                let q = ui.painter();
                for y in &ys[1..ys.len() - 1] {
                    q.hline(total.x_range(), *y, Stroke::new(1.0, p.line));
                }
                q.rect_stroke(total, 8, Stroke::new(1.0, p.line), StrokeKind::Inside);
                ui.allocate_rect(total, Sense::hover());
                ui.add_space(6.0);
            }
            Block::Rule => {
                let (r, _) = ui.allocate_exact_size(vec2(w, size * 1.8), Sense::hover());
                ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.5, p.line));
            }
            Block::Math(t) => {
                Frame::new().inner_margin(Margin::symmetric(14, 8)).show(ui, |ui| self.plain(ui, t, theme::mono(size), p.hue(5)));
            }
            Block::Embed(t, width) => self.embed(ui, t, *width),
        }
    }

    fn plain(&self, ui: &mut egui::Ui, t: &str, f: FontId, c: Color32) {
        ui.label(egui::RichText::new(t).font(f).color(c));
    }

    fn inset(&mut self, ui: &mut egui::Ui, left: f32, pad: f32, f: impl FnOnce(&mut Self, &mut egui::Ui)) {
        let r = ui.available_rect_before_wrap();
        let r = Rect::from_min_max(r.min + vec2(left, pad), pos2(r.right() - pad, r.bottom().max(r.top() + pad)));
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt("e"));
        f(self, &mut c);
        let b = c.min_rect().bottom() + pad;
        ui.allocate_rect(Rect::from_min_max(pos2(r.left() - left, r.top() - pad), pos2(r.right() + pad, b)), Sense::hover());
    }

    fn embed(&mut self, ui: &mut egui::Ui, t: &str, width: Option<f32>) {
        let (p, size, v) = (self.e.pal, self.e.size, self.e.vault);
        let Some(f) = v.resolve(t, self.e.path) else {
            self.plain(ui, &format!("„{t}“ gibt es noch nicht."), theme::ital(size), p.faint);
            return;
        };
        if vault::is_image(&f) {
            match editor::image_size(ui.ctx(), v, &f, width, ui.available_width()) {
                Some(s) => {
                    ui.add(editor::image(v, &f).fit_to_exact_size(s).corner_radius(8));
                }
                None => self.plain(ui, "Bild wird geladen …", theme::sans(size), p.faint),
            }
            return;
        }
        let Some(n) = v.notes.get(&f).filter(|_| self.depth < 3) else {
            let r = ui.button(format!("{} {}", ico::FILE_TEXT, vault::name(&f)));
            if r.clicked() {
                self.acts.push(Act::Open(f, Where::from(ui.input(|i| i.modifiers))));
            }
            return;
        };
        let body = section(&n.text, &n.meta, t.split_once('#').map(|x| x.1));
        let top = ui.cursor().min;
        self.inset(ui, 18.0, 6.0, |s, ui| {
            let r = ui.add(egui::Label::new(egui::RichText::new(format!("{}  {}", vault::title(&f), ico::ARROW_SQUARE_OUT)).font(theme::semi(size * 0.85)).color(p.muted)).sense(Sense::click()));
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                s.acts.push(Act::Open(f.clone(), Where::Here));
            }
            ui.add_space(4.0);
            let mut inner = R { e: Env { path: &f, ..Env { pal: p, size, vault: v, path: &f } }, acts: s.acts, depth: s.depth + 1, peek: s.peek };
            inner.show(ui, &md::blocks(body));
        });
        ui.painter().rect_filled(Rect::from_min_max(top, pos2(top.x + 2.0, ui.min_rect().bottom())), 1, p.accent);
    }
}

/// Der Abschnitt zu einer Überschrift oder die ganze Notiz
pub fn section<'a>(t: &'a str, m: &md::Meta, sub: Option<&str>) -> &'a str {
    let Some(s) = sub.filter(|s| !s.is_empty()) else { return t.get(m.body..).unwrap_or("") };
    if let Some(id) = s.strip_prefix('^') {
        let tail = format!("^{id}");
        return t.lines().find(|l| l.trim_end().ends_with(&tail)).map(|l| l.trim_end().trim_end_matches(&tail)).unwrap_or("");
    }
    let s = s.rsplit('#').next().unwrap_or(s).to_lowercase();
    let Some(i) = m.heads.iter().position(|h| h.1.to_lowercase() == s) else { return t.get(m.body..).unwrap_or("") };
    let end = m.heads[i + 1..].iter().find(|h| h.0 <= m.heads[i].0).map_or(t.len(), |h| h.2);
    t.get(m.heads[i].2..end).unwrap_or("")
}

pub fn peek(ui: &mut egui::Ui, v: &vault::Vault, f: &str, pal: &theme::Pal, size: f32) {
    let Some(n) = v.notes.get(f) else { return };
    ui.set_width(380.0);
    ui.set_max_height(300.0);
    ui.label(egui::RichText::new(vault::title(f)).font(theme::disp(size * 1.15)));
    ui.add_space(4.0);
    let t: String = n.text.get(n.meta.body..).unwrap_or("").chars().take(700).collect();
    let mut acts = vec![];
    ui.set_clip_rect(ui.clip_rect().intersect(Rect::from_min_size(ui.cursor().min - vec2(4.0, 4.0), vec2(400.0, 270.0))));
    R { e: Env { pal, size: size * 0.86, vault: v, path: f }, acts: &mut acts, depth: 3, peek: true }.show(ui, &md::blocks(&t));
}

/// Einfache Farben für Code: Kommentare, Texte, Zahlen, Schlüsselwörter
pub fn code(t: &str, lang: &str, size: f32, p: &theme::Pal) -> LayoutJob {
    const KEYS: &[&str] = &["fn", "let", "mut", "pub", "struct", "enum", "impl", "use", "mod", "match", "if", "else", "for", "while", "loop", "return", "break", "continue", "const", "static", "var", "function", "class", "import", "from", "export", "default", "new", "def", "async", "await", "try", "catch", "except", "finally", "in", "of", "not", "and", "or", "true", "false", "null", "None", "True", "False", "this", "self", "public", "private", "void", "int", "string", "bool", "SELECT", "FROM", "WHERE", "end", "then", "local"];
    let mut job = LayoutJob::default();
    let f = |c: Color32| egui::TextFormat { font_id: theme::mono(size), color: c, line_height: Some(size * 1.5), ..Default::default() };
    let hash = !matches!(lang, "rust" | "rs" | "js" | "ts" | "javascript" | "typescript" | "css" | "c" | "cpp" | "java" | "json");
    let ch: Vec<char> = t.chars().collect();
    let mut i = 0;
    let none = Sty::default();
    let _ = none;
    while i < ch.len() {
        let c = ch[i];
        let s = i;
        let col = if (c == '/' && ch.get(i + 1) == Some(&'/')) || (c == '#' && hash) {
            while i < ch.len() && ch[i] != '\n' {
                i += 1;
            }
            p.faint
        } else if matches!(c, '"' | '\'' | '`') && ch[i + 1..].iter().take_while(|x| **x != '\n').any(|x| *x == c) {
            i += 1;
            while i < ch.len() && ch[i] != c {
                i += if ch[i] == '\\' { 2 } else { 1 };
            }
            i = (i + 1).min(ch.len());
            p.hue(4)
        } else if c.is_alphanumeric() || c == '_' {
            while i < ch.len() && (ch[i].is_alphanumeric() || ch[i] == '_') {
                i += 1;
            }
            let w: String = ch[s..i].iter().collect();
            if c.is_ascii_digit() { p.hue(5) } else if KEYS.contains(&w.as_str()) { p.hue(7) } else if ch.get(i) == Some(&'(') { p.hue(2) } else { p.text }
        } else {
            i += 1;
            p.muted
        };
        job.append(&ch[s..i].iter().collect::<String>(), 0.0, f(col));
    }
    job
}
