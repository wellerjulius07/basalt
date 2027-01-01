//! Schreiben mit Live-Vorschau: Steuerzeichen sind nur in der Zeile sichtbar, in der man gerade schreibt.
use crate::md::{self, Link, Sty};
use crate::search;
use crate::theme::{self, Pal};
use crate::vault::{self, Vault};
use crate::{Act, Where};
use eframe::egui::text::{ByteIndex, CCursor, CCursorRange, CharIndex, LayoutJob, LayoutSection, TextFormat};
use eframe::egui::{self, Color32, CornerRadius, Galley, Id, Key, Modifiers, Pos2, Rect, Shape, Stroke, StrokeKind, TextEdit, Vec2, pos2, vec2};
use std::ops::Range;
use std::sync::Arc;

pub const HEAD: [f32; 6] = [1.618, 1.462, 1.318, 1.188, 1.076, 1.0];

pub fn callout_look(kind: &str, p: &Pal) -> (Color32, &'static str, &'static str) {
    use egui_phosphor::regular as i;
    match kind {
        "abstract" | "summary" | "tldr" => (p.hue(0), i::CLIPBOARD_TEXT, "Kurzfassung"),
        "info" => (p.hue(3), i::INFO, "Info"),
        "todo" => (p.hue(3), i::LIST_CHECKS, "Zu tun"),
        "tip" | "hint" | "important" => (p.hue(0), i::LIGHTBULB, "Tipp"),
        "success" | "check" | "done" => (p.hue(4), i::CHECK, "Erledigt"),
        "question" | "help" | "faq" => (p.hue(6), i::QUESTION, "Frage"),
        "warning" | "caution" | "attention" => (p.hue(2), i::WARNING, "Achtung"),
        "failure" | "fail" | "missing" | "danger" | "error" => (p.hue(1), i::X_CIRCLE, "Fehler"),
        "bug" => (p.hue(1), i::BUG, "Bug"),
        "example" => (p.hue(5), i::FLASK, "Beispiel"),
        "quote" | "cite" => (p.muted, i::QUOTES, "Zitat"),
        _ => (p.hue(3), i::PENCIL_SIMPLE, "Notiz"),
    }
}

/// Aussehen eines Textstücks; gemeinsam für Schreiben und Lesen
pub fn fmt(s: &Sty, size: f32, col: Color32, strong: bool, p: &Pal, missing: bool) -> TextFormat {
    let b = s.bold || strong;
    let font = if s.code || s.math {
        theme::mono(size * 0.875)
    } else {
        match (b, s.ital) {
            (true, true) => theme::boldital(size),
            (true, false) => theme::bold(size),
            (false, true) => theme::ital(size),
            _ => theme::sans(size),
        }
    };
    let mut f = TextFormat { font_id: font, color: col, valign: egui::Align::BOTTOM, line_height: Some(size * 1.5), ..Default::default() };
    if s.strike {
        f.strikethrough = Stroke::new(1.0, col);
    }
    if s.hl {
        f.background = p.hue(2).gamma_multiply(0.28);
        f.background_corner_radius = CornerRadius::same(3);
    }
    if s.code {
        f.background = p.raised;
        f.background_corner_radius = CornerRadius::same(4);
        f.color = if p.dark { p.hue(2) } else { p.hue(1) };
    }
    if s.math {
        f.color = p.hue(5);
    }
    if s.comment {
        f.color = p.faint;
    }
    match &s.link {
        Some(Link::Tag(_)) => {
            f.color = p.accent;
            f.background = p.accent.gamma_multiply(0.14);
            f.background_corner_radius = CornerRadius::same(8);
        }
        Some(Link::Note(..)) => {
            f.color = if missing { p.accent.gamma_multiply(0.62) } else { p.accent };
        }
        Some(Link::Url(_)) => {
            f.color = p.accent;
            f.underline = Stroke::new(1.0, p.accent.gamma_multiply(0.45));
        }
        None => {}
    }
    f
}

#[derive(Clone, Debug)]
pub enum Deco {
    Bullet,
    Task(bool, usize),
    Quote(Color32),
    Code,
    Rule,
    Image(String),
    /// Bereich der ganzen Tabelle und ihre Nummer
    Table(Range<usize>, usize),
}

pub struct Env<'a> {
    pub pal: &'a Pal,
    pub size: f32,
    pub vault: &'a Vault,
    pub path: &'a str,
}

/// Baut den gestalteten Text. `act`: Bytebereich der Zeilen, die roh gezeigt werden.
/// `tbl` gibt die Höhe der n-ten fertig gesetzten Tabelle; ohne ihn bleiben Tabellen Text.
pub fn live(t: &str, wrap: f32, act: Option<&Range<usize>>, e: &Env, img: &dyn Fn(&str, Option<f32>) -> Option<Vec2>, tbl: Option<&dyn Fn(usize) -> f32>) ->(LayoutJob, Vec<(Range<usize>, Deco)>) {
    let (p, size) = (e.pal, e.size);
    let mut job = LayoutJob { text: t.to_string(), ..Default::default() };
    job.wrap.max_width = wrap;
    let mut deco = vec![];
    let hidden = TextFormat { font_id: theme::sans(0.1), color: Color32::TRANSPARENT, line_height: Some(size * 1.5), ..Default::default() };
    let mut add = |r: Range<usize>, f: TextFormat, lead: f32, wrap: f32| {
        if !r.is_empty() {
            job.sections.push(LayoutSection { leading_space: lead, wrap_indent: wrap, ..LayoutSection::new(ByteIndex(r.start)..ByteIndex(r.end), f) });
        }
    };
    let flat = TextFormat { line_height: Some(0.01), ..hidden.clone() };
    let body = md::front_end(t);
    let raw_front = act.is_some_and(|a| a.start < body);
    let (mut table_end, mut tables) = (0, 0);
    let mut o = 0;
    let mut code = false;
    let mut quote_col: Option<Color32> = None;
    let none = Sty::default();
    for l in t.split_inclusive('\n') {
        let line = l.trim_end_matches('\n');
        let r = o..o + l.len();
        let end = o + line.len();
        let active = act.is_some_and(|a| a.start <= end && a.end >= o);
        let start = o;
        o += l.len();
        let mono = TextFormat { font_id: theme::mono(size * 0.875), color: p.text, line_height: Some(size * 1.5), ..Default::default() };
        if start < body {
            add(r, if raw_front { TextFormat { color: p.muted, ..mono } } else { flat.clone() }, 0.0, 0.0);
            continue;
        }
        if start < table_end {
            add(r, flat.clone(), 0.0, 0.0);
            continue;
        }
        let is_fence = md::fence(line).is_some();
        if is_fence || code {
            code ^= is_fence;
            deco.push((start..end, Deco::Code));
            add(r, TextFormat { color: if is_fence { p.faint } else { p.text }, ..mono }, 12.0, 12.0);
            continue;
        }
        let hide = |f: &TextFormat| if active { TextFormat { color: p.faint, background: Color32::TRANSPARENT, underline: Stroke::NONE, ..f.clone() } } else { TextFormat { line_height: f.line_height, ..hidden.clone() } };
        let mut at = start;
        let (mut sz, mut strong, mut col) = (size, false, p.text);
        let mut lead = 0.0;
        let mut wr = 0.0;

        // Zitat und Callout
        let ql = line.trim_start();
        if ql.starts_with('>') {
            let n = line.len() - ql.trim_start_matches(['>', ' ']).len();
            let inner = &line[n..];
            if let Some((k, _, title)) = md::callout(inner) {
                let (c, _, _) = callout_look(&k, p);
                quote_col = Some(c);
                col = c;
                strong = true;
                let cut = n + inner.len() - title.len();
                deco.push((start..end, Deco::Quote(c)));
                let f = fmt(&none, size, c, true, p, false);
                add(start..start + cut, if title.is_empty() && !active { TextFormat { color: c, ..f.clone() } } else { hide(&f) }, 14.0, 14.0);
                at = start + cut;
            } else {
                let c = *quote_col.get_or_insert(p.accent);
                deco.push((start..end, Deco::Quote(c)));
                add(start..start + n, hide(&fmt(&none, size, p.text, false, p, false)), 14.0, 14.0);
                at = start + n;
            }
            wr = 14.0;
        } else {
            quote_col = None;
        }
        let rest = &t[at..end];
        if at == start && !active && md::is_hr(rest) {
            deco.push((start..end, Deco::Rule));
            add(r, TextFormat { color: Color32::TRANSPARENT, ..fmt(&none, size, p.text, false, p, false) }, 0.0, 0.0);
            continue;
        }
        if at == start && rest.trim_start().starts_with('|') {
            if let Some(h) = tbl {
                let mut n = 0;
                let len: usize = t[start..].split_inclusive('\n').take_while(|x| x.trim_start().starts_with('|')).inspect(|_| n += 1).map(str::len).sum();
                let all = start..start + len;
                let rule = t[all.clone()].lines().nth(1).is_some_and(|x| x.contains('-') && x.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')));
                if n > 1 && rule {
                    tables += 1;
                    if !act.is_some_and(|a| a.start < all.end && a.end >= all.start) {
                        deco.push((start..end, Deco::Table(all.clone(), tables)));
                        add(r, TextFormat { line_height: Some(h(tables)), ..hidden.clone() }, 0.0, 0.0);
                        table_end = all.end;
                        continue;
                    }
                }
            }
            // Trennstriche treten zurück, die Zellen bleiben lesbar
            let quiet = !active && md::cells(rest).iter().all(|c| c.chars().all(|x| matches!(x, '-' | ':')));
            for (i, c) in rest.char_indices() {
                let dim = quiet || c == '|';
                add(at + i..at + i + c.len_utf8(), TextFormat { color: if dim { p.faint } else { p.text }, ..mono.clone() }, 0.0, 0.0);
            }
            add(end..r.end, mono, 0.0, 0.0);
            continue;
        }
        if at == start && !active {
            if let Some((target, w)) = md::lone_embed(rest) {
                if let Some(s) = e.vault.resolve(&target, e.path).filter(|x| vault::is_image(x)).and_then(|x| img(&x, w).map(|s| (x, s))) {
                    deco.push((start..end, Deco::Image(s.0)));
                    add(r, TextFormat { line_height: Some(s.1.y + 12.0), ..hidden.clone() }, 0.0, 0.0);
                    continue;
                }
            }
        }
        if let Some((n, s)) = md::heading(rest) {
            sz = size * HEAD[n - 1];
            strong = true;
            add(at..at + s, hide(&fmt(&none, sz, p.text, true, p, false)), lead, wr);
            at += s;
        } else if let Some(h) = md::list_head(rest) {
            let ind = rest[..h.indent].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>() as f32;
            lead = ind * size * 0.42;
            let base = fmt(&none, size, p.muted, false, p, false);
            let wide = if let Some(n) = h.number { (n.to_string().len() + 1) as f32 * size * 0.55 } else { size * 0.7 };
            wr += lead + if h.task.is_some() && !active { size * 1.69 } else if h.task.is_some() { size * 1.9 } else { wide };
            if h.indent > 0 {
                add(at..at + h.indent, hidden.clone(), lead, wr);
                lead = 0.0;
            }
            let bullet = h.number.is_none();
            let m = at + h.marker.start..at + h.marker.end;
            if bullet && h.task.is_none() {
                deco.push((m.start..m.start + 1, Deco::Bullet));
            }
            let mf = if bullet { TextFormat { color: Color32::TRANSPARENT, ..base.clone() } } else { base.clone() };
            if let Some((c, ch)) = h.task {
                add(m, if active { base.clone() } else { hidden.clone() }, lead, wr);
                let box_r = at + c - 1..at + h.text;
                if active {
                    add(box_r, TextFormat { color: p.faint, ..base }, 0.0, wr);
                } else {
                    deco.push((box_r.start..box_r.start + 3, Deco::Task(ch != ' ', at + c)));
                    let f = TextFormat { color: Color32::TRANSPARENT, font_id: theme::mono(size * 0.72), line_height: Some(size * 1.5), ..Default::default() };
                    add(box_r, f, 0.0, wr);
                }
                if ch != ' ' {
                    col = p.muted;
                }
            } else {
                add(m, mf, lead, wr);
            }
            lead = 0.0;
            at += h.text;
        }
        let done = col == p.muted;
        let rest = &t[at..end];
        for s in md::inline(rest) {
            let missing = matches!(&s.s.link, Some(Link::Note(x, _)) if e.vault.resolve(x, e.path).is_none());
            let mut f = fmt(&s.s, sz, col, strong, p, missing);
            if done {
                f.strikethrough = Stroke::new(1.0, p.muted);
            }
            let f = if s.s.mark { hide(&f) } else { f };
            add(at + s.r.start..at + s.r.end, f, lead, wr);
            lead = 0.0;
        }
        if l.len() > line.len() {
            add(end..end + 1, fmt(&none, sz, col, strong, p, false), 0.0, 0.0);
        }
    }
    if t.is_empty() || t.ends_with('\n') || job.sections.is_empty() {
        let n = t.len();
        job.sections.push(LayoutSection::new(ByteIndex(n)..ByteIndex(n), fmt(&none, size, p.text, false, p, false)));
    }
    (job, deco)
}

struct Cache {
    key: u64,
    galley: Arc<Galley>,
    deco: Vec<(Rect, Deco)>,
}

struct Suggest {
    from: usize,
    tag: bool,
    items: Vec<(String, String)>,
    sel: usize,
}

pub struct Ed {
    pub id: Id,
    active: Option<Range<usize>>,
    cache: Option<Cache>,
    suggest: Option<Suggest>,
    quiet: Option<usize>,
    /// Auswahl, die beim nächsten Bild gesetzt wird (Bytes)
    pub select: Option<Range<usize>>,
    pub marks: Vec<Range<usize>>,
    pub mark: usize,
    /// gemessene Höhe der gesetzten Tabellen
    tables: std::collections::HashMap<usize, f32>,
}

pub struct Out {
    pub changed: bool,
    pub acts: Vec<Act>,
    pub sel: String,
}

fn c2b(t: &str, c: usize) -> usize {
    t.char_indices().nth(c).map_or(t.len(), |x| x.0)
}
fn b2c(t: &str, b: usize) -> usize {
    t[..b.min(t.len())].chars().count()
}
fn floor(t: &str, mut b: usize) -> usize {
    b = b.min(t.len());
    while !t.is_char_boundary(b) {
        b -= 1;
    }
    b
}
/// ganze Zeilen um einen Bereich
pub fn lines(t: &str, r: &Range<usize>) -> Range<usize> {
    let s = t[..floor(t, r.start)].rfind('\n').map_or(0, |i| i + 1);
    let e0 = floor(t, r.end);
    let e = t[e0..].find('\n').map_or(t.len(), |i| e0 + i);
    s..e
}

impl Ed {
    pub fn new(id: Id) -> Self {
        Ed { id, active: None, cache: None, suggest: None, quiet: None, select: None, marks: vec![], mark: 0, tables: Default::default() }
    }

    /// Steht die Schreibmarke in den Kopfdaten?
    pub fn in_front(&self, ctx: &egui::Context, body: usize) -> bool {
        ctx.memory(|m| m.has_focus(self.id)) && self.active.as_ref().is_some_and(|a| a.start < body)
    }

    fn sel(&self, ctx: &egui::Context, t: &str) -> Option<Range<usize>> {
        let r = TextEdit::load_state(ctx, self.id)?.cursor.char_range()?.as_sorted_char_range();
        Some(c2b(t, r.start.0)..c2b(t, r.end.0))
    }

    /// Führt einen Befehl auf Text und Auswahl aus.
    pub fn cmd(&mut self, ctx: &egui::Context, t: &mut String, c: Cmd) {
        let mut r = self.select.clone().or_else(|| self.sel(ctx, t)).unwrap_or(t.len()..t.len());
        apply(t, &mut r, &c);
        self.set(ctx, t, r);
    }

    fn set(&mut self, ctx: &egui::Context, t: &str, r: Range<usize>) {
        let mut st = TextEdit::load_state(ctx, self.id).unwrap_or_default();
        let cr = CCursorRange::two(CCursor::new(b2c(t, r.start)), CCursor::new(b2c(t, r.end)));
        st.cursor.set_char_range(Some(cr));
        st.store(ctx, self.id);
        self.active = Some(lines(t, &r));
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, t: &mut String, e: &Env, locked: bool, min_h: f32) -> Out {
        let ctx = ui.ctx().clone();
        let mut out = Out { changed: false, acts: vec![], sel: String::new() };
        let focus = ctx.memory(|m| m.has_focus(self.id));
        let mut jump = None;
        if let Some(r) = self.select.take() {
            let r = floor(t, r.start)..floor(t, r.end);
            self.set(&ctx, t, r.clone());
            ctx.memory_mut(|m| m.request_focus(self.id));
            jump = Some(r.start);
        }
        if focus && !locked {
            out.changed |= self.keys(ui, t);
        }
        if !focus && self.suggest.is_some() {
            self.suggest = None;
        }

        let bg = ui.painter().add(Shape::Noop);
        let wrap = ui.available_width();
        let act = if focus || jump.is_some() { self.active.clone() } else { None };
        let cache = std::cell::RefCell::new(self.cache.take());
        let img = |p: &str, w: Option<f32>| image_size(&ctx, e.vault, p, w, wrap);
        let mut heights = std::mem::take(&mut self.tables);
        let table_h = |n: usize| heights.get(&n).copied().unwrap_or(120.0);
        let mut lay = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, w: f32| -> Arc<Galley> {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let s = buf.as_str();
            let mut h = DefaultHasher::new();
            (s, act.as_ref().map(|a| (a.start, a.end)), w.to_bits(), e.size.to_bits(), e.pal.dark, e.pal.accent, e.vault.rev, e.path, ui.ctx().pixels_per_point().to_bits()).hash(&mut h);
            let mut key = h.finish();
            if let Some(c) = cache.borrow().as_ref().filter(|c| c.key == key) {
                return c.galley.clone();
            }
            let (job, d) = live(s, w, act.as_ref(), e, &img, Some(&table_h));
            let g = ui.painter().layout_job(job);
            let mut deco = vec![];
            let (mut b, mut c) = (0, 0);
            for (r, k) in d {
                c += s[b..r.start].chars().count();
                b = r.start;
                let a = g.pos_from_cursor(CCursor::new(c));
                let z = g.pos_from_cursor(CCursor::new(c + s[r.clone()].chars().count()));
                deco.push((a.union(z), k));
            }
            // Bilder laden nach: so lange nicht festhalten
            if deco.iter().any(|x| matches!(x.1, Deco::Image(_))) || s.contains("![") {
                key = 0;
            }
            *cache.borrow_mut() = Some(Cache { key, galley: g.clone(), deco });
            g
        };
        let o = TextEdit::multiline(t)
            .id(self.id)
            .layouter(&mut lay)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_width(wrap)
            .min_size(vec2(wrap, min_h))
            .lock_focus(true)
            .interactive(!locked)
            .hint_text("Schreib los … Mit [[ verknüpfst du Notizen.")
            .show(ui);
        self.cache = cache.into_inner();
        let resp = &o.response.response;
        out.changed |= resp.changed();
        let g0 = o.galley_pos;

        // Verzierungen hinter und über dem Text
        let p = e.pal;
        let mut back = vec![];
        let clip = ui.clip_rect();
        let mut redo = false;
        if let Some(c) = &self.cache {
            for (r, d) in &c.deco {
                let r = r.translate(g0.to_vec2());
                if r.bottom() < clip.top() - 900.0 || r.top() > clip.bottom() + 50.0 {
                    continue;
                }
                let mid = r.center();
                match d {
                    Deco::Bullet => {
                        ui.painter().circle_filled(pos2(r.left() + e.size * 0.22, mid.y + 1.0), e.size * 0.16, p.faint);
                    }
                    Deco::Task(on, byte) => {
                        let b = Rect::from_center_size(pos2(r.left() + e.size * 0.5, mid.y), Vec2::splat(e.size * 0.95));
                        let rs = ui.interact(b.expand(3.0), self.id.with(("task", *byte)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                        checkbox(ui, b, *on, rs.hovered(), p);
                        if rs.clicked() && !locked {
                            let ch = t[*byte..].chars().next().map_or(1, char::len_utf8);
                            t.replace_range(*byte..*byte + ch, if *on { " " } else { "x" });
                            out.changed = true;
                            break;
                        }
                    }
                    Deco::Quote(c) => {
                        let q = Rect::from_min_max(pos2(g0.x, r.top()), pos2(g0.x + wrap, r.bottom()));
                        back.push(Shape::rect_filled(q, 0, c.gamma_multiply(0.08)));
                        back.push(Shape::rect_filled(q.with_max_x(g0.x + 3.0), 0, *c));
                    }
                    Deco::Code => back.push(Shape::rect_filled(Rect::from_min_max(pos2(g0.x, r.top()), pos2(g0.x + wrap, r.bottom())), 0, p.raised)),
                    Deco::Rule => {
                        ui.painter().hline(g0.x..=g0.x + wrap, mid.y, Stroke::new(1.5, p.line));
                    }
                    Deco::Table(range, n) => {
                        let area = Rect::from_min_size(pos2(g0.x, r.top()), vec2(wrap, 1.0e5));
                        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(area).id_salt(("tabelle", *n)));
                        let before = out.acts.len();
                        let inner = Env { pal: p, size: e.size, vault: e.vault, path: e.path };
                        crate::reader::R { e: inner, acts: &mut out.acts, depth: 1, peek: false }.show(&mut c, &md::blocks(&t[range.clone()]));
                        let h = c.min_rect().height();
                        if heights.insert(*n, h).is_none_or(|x| (x - h).abs() > 0.5) {
                            redo = true;
                        }
                        // Klick in eine Zelle, der keinen Link trifft: Tabelle als Text bearbeiten
                        let there = Rect::from_min_size(area.min, vec2(wrap, h)).intersect(clip);
                        let at = ui.input(|i| i.pointer.interact_pos().filter(|_| i.pointer.primary_clicked()));
                        let mine = at.is_some_and(|x| there.contains(x) && ctx.layer_id_at(x).is_none_or(|l| l == ui.layer_id()));
                        if mine && out.acts.len() == before {
                            self.select = Some(range.start..range.start);
                        }
                    }
                    Deco::Image(f) => {
                        if let Some(s) = image_size(&ctx, e.vault, f, None, wrap) {
                            let h = r.height() - 12.0;
                            let b = Rect::from_min_size(pos2(g0.x, r.top() + 6.0), vec2(s.x * h / s.y.max(1.0), h));
                            image(e.vault, f).corner_radius(8).paint_at(ui, b);
                        }
                    }
                }
            }
        }
        self.tables = heights;
        if redo {
            self.cache = None;
            ctx.request_repaint();
        }
        let hit = |b: Range<usize>| -> Vec<Rect> {
            let a = o.galley.pos_from_cursor(CCursor::new(b2c(t, b.start)));
            let z = o.galley.pos_from_cursor(CCursor::new(b2c(t, b.end)));
            if (a.top() - z.top()).abs() < 2.0 { vec![a.union(z)] } else { vec![a.with_max_x(wrap), z.with_min_x(0.0)] }
        };
        for (i, m) in self.marks.iter().enumerate().filter(|m| m.1.end <= t.len() && t.is_char_boundary(m.1.start) && t.is_char_boundary(m.1.end)).take(500) {
            for r in hit(m.clone()) {
                back.push(Shape::rect_filled(r.translate(g0.to_vec2()).expand(1.0), 3, p.hue(2).gamma_multiply(if i == self.mark { 0.55 } else { 0.25 })));
            }
        }
        ui.painter().set(bg, Shape::Vec(back));
        if let Some(b) = jump {
            let r = o.galley.pos_from_cursor(CCursor::new(b2c(t, b))).translate(g0.to_vec2());
            ui.scroll_to_rect(r.expand2(vec2(0.0, 60.0)), Some(egui::Align::Center));
        }

        // Links: Klick öffnet, wenn die Zeile nicht gerade bearbeitet wird
        let mods = ui.input(|i| i.modifiers);
        if let Some(pos) = resp.hover_pos() {
            if let Some((link, r)) = link_at(t, &o.galley, pos - g0) {
                let editing = act.as_ref().is_some_and(|a| a.start <= r.start && r.end <= a.end);
                if !editing || mods.command {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                    if resp.clicked() {
                        out.acts.push(Act::link(link, e.path, Where::from(mods)));
                        resp.surrender_focus();
                    }
                }
            }
        }
        // Zeile merken, die als Nächstes roh gezeigt wird
        if let Some(cr) = o.cursor_range.filter(|_| resp.has_focus()) {
            let r = cr.as_sorted_char_range();
            let b = c2b(t, r.start.0)..c2b(t, r.end.0);
            out.sel = t[b.clone()].to_string();
            let l = Some(lines(t, &b));
            if l != self.active {
                self.active = l;
                ctx.request_repaint();
            }
            if out.changed || self.suggest.is_some() {
                self.find_suggest(t, b.end, e);
            }
            if self.suggest.is_some() && !locked {
                let r = o.galley.pos_from_cursor(CCursor::new(r.end)).translate(g0.to_vec2());
                if let Some(i) = self.popup(&ctx, r, p) {
                    self.accept(&ctx, t, i);
                    out.changed = true;
                    resp.request_focus();
                }
            }
        }
        out
    }

    fn find_suggest(&mut self, t: &str, at: usize, e: &Env) {
        let ls = t[..at].rfind('\n').map_or(0, |i| i + 1);
        let line = &t[ls..at];
        let old = self.suggest.take().map(|s| (s.from, s.sel));
        let (from, tag) = if let Some(i) = line.rfind("[[").filter(|i| !line[*i..].contains("]]") && !line[*i..].contains('|')) {
            (ls + i + 2, false)
        } else if let Some(i) = line.rfind('#').filter(|i| *i > 0 && line[..*i].ends_with([' ', '\t']) || *i == 0 && line.len() > 1).filter(|i| !line[*i + 1..].contains(|c: char| c.is_whitespace() || c == '#') && line.len() > i + 1) {
            (ls + i + 1, true)
        } else {
            self.quiet = None;
            return;
        };
        if self.quiet == Some(from) {
            return;
        }
        let q = &t[from..at];
        let mut v: Vec<(f32, (String, String))> = vec![];
        if tag {
            v.extend(e.vault.tags().into_iter().filter(|(k, _)| k != q).filter_map(|(k, n)| Some((search::fuzzy(q, &k)?.0, (k, format!("{n}×"))))));
        } else if let Some((n, h)) = q.split_once('#') {
            // Überschriften der gewählten Notiz
            if let Some(x) = e.vault.resolve(n, e.path).and_then(|p| e.vault.notes.get(&p)) {
                let me = n.is_empty().then(|| md::meta(t).heads);
                for (_, s, _) in me.as_ref().unwrap_or(&x.meta.heads) {
                    v.extend(search::fuzzy(h, s).map(|m| (m.0, (format!("{n}#{s}"), "Überschrift".into()))));
                }
            }
        } else {
            for p in e.vault.notes.keys().chain(e.vault.files.keys()) {
                if let Some(m) = search::fuzzy(q, vault::title(p)) {
                    v.push((m.0, (e.vault.link_text(p), vault::parent(p).into())));
                }
            }
            for (p, n) in &e.vault.notes {
                for a in n.meta.prop("aliases") {
                    v.extend(search::fuzzy(q, a).map(|m| (m.0, (format!("{}|{a}", e.vault.link_text(p)), vault::title(p).into()))));
                }
            }
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.truncate(8);
        if !v.is_empty() {
            let sel = old.filter(|o| o.0 == from).map_or(0, |o| o.1.min(v.len() - 1));
            self.suggest = Some(Suggest { from, tag, items: v.into_iter().map(|x| x.1).collect(), sel });
        }
    }

    fn popup(&self, ctx: &egui::Context, r: Rect, p: &Pal) -> Option<usize> {
        let s = self.suggest.as_ref()?;
        let mut hit = None;
        egui::Area::new(self.id.with("vorschlag")).order(egui::Order::Foreground).fixed_pos(r.left_bottom() + vec2(-6.0, 6.0)).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(300.0);
                ui.spacing_mut().item_spacing.y = 0.0;
                for (i, (a, b)) in s.items.iter().enumerate() {
                    let (rc, rs) = ui.allocate_exact_size(vec2(300.0, 30.0), egui::Sense::click());
                    if i == s.sel || rs.hovered() {
                        ui.painter().rect_filled(rc, 6, if i == s.sel { p.accent.gamma_multiply(0.2) } else { p.raised });
                    }
                    let name = a.rsplit('|').next().unwrap_or(a);
                    let name = if s.tag { format!("#{name}") } else { name.to_string() };
                    let pt = ui.painter_at(rc.shrink2(vec2(8.0, 0.0)));
                    let w = pt.text(rc.left_center() + vec2(8.0, 0.0), egui::Align2::LEFT_CENTER, name, theme::sans(13.5), p.text).width();
                    if w < 200.0 {
                        pt.text(rc.right_center() - vec2(8.0, 0.0), egui::Align2::RIGHT_CENTER, b, theme::sans(11.5), p.faint);
                    }
                    if rs.clicked() || rs.is_pointer_button_down_on() {
                        hit = Some(i);
                    }
                }
            });
        });
        hit
    }

    fn accept(&mut self, ctx: &egui::Context, t: &mut String, i: usize) {
        let Some(s) = self.suggest.take() else { return };
        let end = self.sel(ctx, t).map_or(t.len(), |r| r.end).max(s.from);
        let mut ins = s.items[i].0.clone();
        let mut tail = end;
        if s.tag {
            ins.push(' ');
        } else {
            if t[end..].starts_with("]]") {
                tail += 2;
            }
            ins += "]]";
        }
        t.replace_range(s.from..tail, &ins);
        let c = s.from + ins.len();
        self.set(ctx, t, c..c);
    }

    /// Tasten, die der Editor selbst behandelt
    fn keys(&mut self, ui: &egui::Ui, t: &mut String) -> bool {
        let ctx = ui.ctx().clone();
        let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if let Some(s) = &mut self.suggest {
            let n = s.items.len();
            if key(Key::ArrowDown) {
                s.sel = (s.sel + 1) % n;
            }
            if key(Key::ArrowUp) {
                s.sel = (s.sel + n - 1) % n;
            }
            if key(Key::Escape) {
                self.quiet = Some(s.from);
                self.suggest = None;
                return false;
            }
            if key(Key::Enter) || key(Key::Tab) {
                let i = s.sel;
                self.accept(&ctx, t, i);
                return true;
            }
        }
        let Some(r) = self.sel(&ctx, t) else { return false };
        let l = lines(t, &r);
        let head = md::list_head(&t[l.clone()]);
        let quote = t[l.clone()].starts_with('>');
        if r.start == r.end && (head.is_some() || quote) && r.start > l.start && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none()) {
            key(Key::Enter);
            let mut c = r.clone();
            enter(t, &mut c);
            self.set(&ctx, t, c);
            return true;
        }
        if head.is_some() {
            for (m, back) in [(Modifiers::SHIFT, true), (Modifiers::NONE, false)] {
                if ui.input_mut(|i| i.consume_key(m, Key::Tab)) {
                    self.cmd(&ctx, t, if back { Cmd::Outdent } else { Cmd::Indent });
                    return true;
                }
            }
        }
        false
    }
}

pub fn checkbox(ui: &egui::Ui, b: Rect, on: bool, hover: bool, p: &Pal) {
    let q = ui.painter();
    if on {
        q.rect_filled(b, 4, p.accent);
        let (c, s) = (b.center(), b.width());
        q.line(vec![c + vec2(-0.24, 0.02) * s, c + vec2(-0.06, 0.2) * s, c + vec2(0.26, -0.2) * s], Stroke::new(1.8, p.on_accent()));
    } else {
        q.rect(b, 4, if hover { p.accent.gamma_multiply(0.2) } else { Color32::TRANSPARENT }, Stroke::new(1.4, if hover { p.accent } else { p.faint }), StrokeKind::Inside);
    }
}

pub fn image(v: &Vault, p: &str) -> egui::Image<'static> {
    egui::Image::from_uri(format!("file://{}", v.abs(p).display())).show_loading_spinner(false)
}
pub fn image_size(ctx: &egui::Context, v: &Vault, p: &str, w: Option<f32>, max: f32) -> Option<Vec2> {
    let s = image(v, p).load_for_size(ctx, vec2(max, 2000.0)).ok()?.size()?;
    let w = w.unwrap_or(s.x).min(max);
    let k = (w / s.x).min(720.0 / s.y);
    Some(s * k)
}

/// Link unter einer Stelle im gesetzten Text
fn link_at(t: &str, g: &Galley, at: Vec2) -> Option<(Link, Range<usize>)> {
    let c = g.cursor_from_pos(at);
    let r = g.pos_from_cursor(c);
    if (r.center().y - at.y).abs() > r.height() || (r.left() - at.x).abs() > 24.0 {
        return None;
    }
    let b = c2b(t, c.index.0);
    let l = lines(t, &(b..b));
    if l.start < md::front_end(t) {
        return None;
    }
    let s = md::inline(&t[l.clone()]).into_iter().find(|s| s.s.link.is_some() && s.r.contains(&(b - l.start)))?;
    Some((s.s.link?, l.start + s.r.start..l.start + s.r.end))
}

// ---------------------------------------------------------------- Befehle auf Text

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Wrap(&'static str),
    Head(usize),
    Bullet,
    Number,
    Quote,
    Check,
    Indent,
    Outdent,
    DeleteLine,
    Up,
    Down,
    Link,
    Callout,
    Insert(String),
}

/// Zeilenanfang mit Zitatzeichen, Einzug und Listenzeichen → (Vorspann, Liste, Aufgabe, Rest)
fn split_line(l: &str) -> (&str, &str, Option<char>, &str) {
    let q = l.len() - l.trim_start_matches(['>', ' ', '\t']).len();
    match md::list_head(&l[q..]) {
        Some(h) => (&l[..q], &l[q..q + h.marker.end], h.task.map(|t| t.1), &l[q + h.text..]),
        None => (&l[..q], "", None, &l[q..]),
    }
}

fn each_line(t: &mut String, r: &mut Range<usize>, f: impl Fn(&str) -> String) {
    let l = lines(t, r);
    let old = t[l.clone()].to_string();
    let new: Vec<String> = old.split('\n').map(f).collect();
    let new = new.join("\n");
    // Schreibmarke am Zeilenende festhalten, damit sie mit dem Text wandert
    let (a, b) = (r.start - l.start, l.end - r.end);
    let first = old.split('\n').next().unwrap_or("").len();
    let nfirst = new.split('\n').next().unwrap_or("").len();
    t.replace_range(l.clone(), &new);
    let e = l.start + new.len();
    let end = floor(t, e.saturating_sub(b).max(l.start));
    let start = if r.start == r.end { end } else { floor(t, l.start + (a + nfirst).saturating_sub(first).min(new.len())) };
    *r = start.min(end)..end;
}

pub fn enter(t: &mut String, r: &mut Range<usize>) {
    let l = lines(t, r);
    let line = t[l.clone()].to_string();
    let (pre, mark, task, rest) = split_line(&line);
    if rest.trim().is_empty() && task.is_none_or(|c| c == ' ') {
        // leerer Punkt: eine Ebene zurück oder Liste beenden
        let back = if !mark.is_empty() && pre.ends_with('\t') { format!("{}{mark}", &pre[..pre.len() - 1]) } else { String::new() };
        t.replace_range(l.clone(), &back);
        let c = l.start + back.len();
        *r = c..c;
        return;
    }
    let mark = match md::list_head(mark).and_then(|h| h.number) {
        Some(n) => mark.replacen(&n.to_string(), &(n + 1).to_string(), 1),
        None => mark.into(),
    };
    let ins = format!("\n{pre}{mark}{}", if task.is_some() { "[ ] " } else { "" });
    t.insert_str(r.start, &ins);
    let c = r.start + ins.len();
    *r = c..c;
}

pub fn apply(t: &mut String, r: &mut Range<usize>, c: &Cmd) {
    match c {
        Cmd::Wrap(m) => {
            if r.start == r.end {
                // Wort unter der Schreibmarke nehmen
                let s = t[..r.start].char_indices().rev().take_while(|x| x.1.is_alphanumeric()).last().map_or(r.start, |x| x.0);
                let e = r.end + t[r.end..].chars().take_while(|x| x.is_alphanumeric()).map(char::len_utf8).sum::<usize>();
                *r = s..e;
            }
            let n = m.len();
            let lone = |t: &str, a: usize, b: usize| *m != "*" || !(t[..a].ends_with("**") && t[b..].starts_with("**")) || t[..a].ends_with("***");
            if t[..r.start].ends_with(m) && t[r.end..].starts_with(m) && lone(t, r.start, r.end) {
                t.replace_range(r.end..r.end + n, "");
                t.replace_range(r.start - n..r.start, "");
                *r = r.start - n..r.end - n;
            } else if r.len() >= 2 * n && t[r.clone()].starts_with(m) && t[r.clone()].ends_with(m) {
                let s = t[r.start + n..r.end - n].to_string();
                t.replace_range(r.clone(), &s);
                r.end -= 2 * n;
            } else {
                t.insert_str(r.end, m);
                t.insert_str(r.start, m);
                *r = r.start + n..r.end + n;
            }
        }
        Cmd::Head(n) => {
            let l = lines(t, r);
            let on = t[l].split('\n').all(|x| md::heading(x).map_or(0, |h| h.0) == *n);
            each_line(t, r, |x| {
                let body = md::heading(x).map_or(x, |h| &x[h.1..]);
                if on || *n == 0 { body.into() } else { format!("{} {body}", "#".repeat(*n)) }
            });
        }
        Cmd::Bullet | Cmd::Number => {
            let num = *c == Cmd::Number;
            let ok = |x: &str| {
                let (_, m, task, _) = split_line(x);
                !m.is_empty() && task.is_none() && m.starts_with(|c: char| c.is_ascii_digit()) == num
            };
            let on = t[lines(t, r)].split('\n').all(ok);
            each_line(t, r, |x| {
                let (p, _, _, b) = split_line(x);
                format!("{p}{}{b}", if on { "" } else if num { "1. " } else { "- " })
            });
        }
        Cmd::Quote => {
            let on = t[lines(t, r)].split('\n').all(|x| x.starts_with('>'));
            each_line(t, r, |x| if on { x[1..].strip_prefix(' ').unwrap_or(&x[1..]).into() } else { format!("> {x}") });
        }
        Cmd::Check => {
            // offen vor erledigt vor neu, wie im Original
            let st: Vec<_> = t[lines(t, r)].split('\n').map(|x| split_line(x).2).collect();
            let to = if st.iter().any(Option::is_none) { ' ' } else if st.contains(&Some(' ')) { 'x' } else { ' ' };
            each_line(t, r, |x| {
                let (p, m, old, b) = split_line(x);
                let ch = if st.iter().any(Option::is_none) { old.unwrap_or(' ') } else { to };
                format!("{p}{}[{ch}] {b}", if m.is_empty() { "- " } else { m })
            });
        }
        Cmd::Indent => each_line(t, r, |x| format!("\t{x}")),
        Cmd::Outdent => each_line(t, r, |x| x.strip_prefix('\t').map(String::from).unwrap_or_else(|| x[x.len().min(x.bytes().take(4).take_while(|b| *b == b' ').count())..].into())),
        Cmd::DeleteLine => {
            let l = lines(t, r);
            let e = (l.end + 1).min(t.len());
            let s = if e == l.end && l.start > 0 { l.start - 1 } else { l.start };
            t.replace_range(s..e, "");
            let c = floor(t, s);
            *r = c..c;
        }
        Cmd::Up | Cmd::Down => {
            let l = lines(t, r);
            let s = t[l.clone()].to_string();
            if *c == Cmd::Up && l.start > 0 {
                let p = lines(t, &(l.start - 1..l.start - 1));
                let o = t[p.clone()].to_string();
                t.replace_range(p.start..l.end, &format!("{s}\n{o}"));
                let d = o.len() + 1;
                *r = r.start - d..r.end - d;
            } else if *c == Cmd::Down && l.end < t.len() {
                let n = lines(t, &(l.end + 1..l.end + 1));
                let o = t[n.clone()].to_string();
                t.replace_range(l.start..n.end, &format!("{o}\n{s}"));
                let d = o.len() + 1;
                *r = r.start + d..r.end + d;
            }
        }
        Cmd::Link => {
            let s = t[r.clone()].to_string();
            let url = s.starts_with("http");
            t.replace_range(r.clone(), &if url { format!("[]({s})") } else { format!("[{s}]()") });
            let c = r.start + if url { 1 } else { s.len() + 3 };
            *r = c..c;
        }
        Cmd::Callout => {
            let l = lines(t, r);
            let body = t[l.clone()].replace('\n', "\n> ");
            t.replace_range(l.clone(), &format!("> [!NOTE]\n> {body}"));
            *r = l.start + 4..l.start + 8;
        }
        Cmd::Insert(s) => {
            t.replace_range(r.clone(), s);
            let c = r.start + s.len();
            *r = c..c;
        }
    }
}

/// Alle Fundstellen eines Textes (ohne Groß/Klein)
pub fn find_all(t: &str, q: &str) -> Vec<Range<usize>> {
    if q.is_empty() {
        return vec![];
    }
    search::lower(t).match_indices(&search::lower(q)).map(|(i, m)| i..i + m.len()).collect()
}

/// Position in einem Galley → Pos2, für Tests und Karten
pub fn paint_text(ui: &egui::Ui, at: Pos2, wrap: f32, t: &str, e: &Env) -> f32 {
    let (job, deco) = live(t, wrap, None, e, &|_, _| None, None);
    let g = ui.painter().layout_job(job);
    for (r, d) in deco {
        let a = g.pos_from_cursor(CCursor::new(CharIndex(b2c(t, r.start)))).translate(at.to_vec2());
        let row = Rect::from_min_max(pos2(at.x, a.top()), pos2(at.x + wrap, a.bottom()));
        match d {
            Deco::Bullet => {
                ui.painter().circle_filled(pos2(a.left() + e.size * 0.22, a.center().y + 1.0), e.size * 0.16, e.pal.faint);
            }
            Deco::Task(on, _) => checkbox(ui, Rect::from_center_size(pos2(a.left() + e.size * 0.5, a.center().y), Vec2::splat(e.size * 0.9)), on, false, e.pal),
            Deco::Quote(c) => {
                ui.painter().rect_filled(row.with_max_x(at.x + 3.0), 0, c);
            }
            Deco::Rule => {
                ui.painter().hline(row.x_range(), row.center().y, Stroke::new(1.0, e.pal.line));
            }
            _ => {}
        }
    }
    let h = g.size().y;
    ui.painter().galley(at, g, e.pal.text);
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(t: &str, c: Cmd) -> String {
        // | markiert die Schreibmarke, zwei | eine Auswahl
        let a = t.find('|').unwrap();
        let s = t.replacen('|', "", 1);
        let b = s.find('|').unwrap_or(a);
        let mut s = s.replacen('|', "", 1);
        let mut r = a..b;
        apply(&mut s, &mut r, &c);
        s.insert(r.end, '|');
        if !r.is_empty() {
            s.insert(r.start, '|');
        }
        s
    }
    #[test]
    fn commands() {
        assert_eq!(run("ein wo|rt da", Cmd::Wrap("**")), "ein **|wort|** da");
        assert_eq!(run("ein **|wort|** da", Cmd::Wrap("**")), "ein |wort| da");
        assert_eq!(run("a |b| c", Cmd::Wrap("*")), "a *|b|* c");
        assert_eq!(run("Titel|", Cmd::Head(2)), "## Titel|");
        assert_eq!(run("## Titel|", Cmd::Head(2)), "Titel|");
        assert_eq!(run("Milch|", Cmd::Check), "- [ ] Milch|");
        assert_eq!(run("- [ ] Milch|", Cmd::Check), "- [x] Milch|");
        assert_eq!(run("- [x] Milch|", Cmd::Check), "- [ ] Milch|");
        assert_eq!(run("|a\nb|", Cmd::Bullet), "|- a\n- b|".replace("|- a", "- |a"));
        assert_eq!(run("a\nb|\nc", Cmd::DeleteLine), "a\n|c");
        assert_eq!(run("a\nb|", Cmd::Up), "b|\na");
        assert_eq!(run("a|\nb", Cmd::Down), "b\na|");
        assert_eq!(run("ü|\n", Cmd::Quote), "> ü|\n");
        assert_eq!(run("|x|", Cmd::Link), "[x](|)");
    }
    #[test]
    fn enter_continues_lists() {
        let e = |t: &str| {
            let mut s = t.to_string();
            let mut r = t.len()..t.len();
            enter(&mut s, &mut r);
            assert_eq!(r.end, s.len());
            s
        };
        assert_eq!(e("- a"), "- a\n- ");
        assert_eq!(e("9. a"), "9. a\n10. ");
        assert_eq!(e("- [x] a"), "- [x] a\n- [ ] ");
        assert_eq!(e("- a\n- "), "- a\n");
        assert_eq!(e("\t- "), "- ");
        assert_eq!(e("> zitat"), "> zitat\n> ");
    }
    #[test]
    fn live_text_is_unchanged() {
        let d = std::env::temp_dir().join("basalt-test-leer");
        std::fs::create_dir_all(&d).unwrap();
        let v = Vault::open(d, None);
        let p = Pal::new(true, 0);
        let e = Env { pal: &p, size: 16.0, vault: &v, path: "x.md" };
        for t in ["", "\n", "---\na: b\n---\n# H **x**\n\t- [ ] a [[b|c]]\n1. z\n> [!tip] T\n> q\n```rs\nlet x;\n```\n---\n| a |\n|---|\n| ü |\nende ü", "a\n\n"] {
            let (j, _) = live(t, 500.0, None, &e, &|_, _| None, Some(&|_| 50.0));
            assert_eq!(j.text, t);
            let mut at = 0;
            for s in &j.sections {
                assert_eq!(s.byte_range.start.0, at, "Lücke in {t:?}");
                at = s.byte_range.end.0;
            }
            assert_eq!(at, t.len());
        }
    }
}
