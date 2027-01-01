//! Die übrigen Seiten des Cortex: offene Aufgaben, Token, Markt, Content-Plan.
//! Aufgaben kommen aus den Notizen, der Rest aus Dateien, die unter `cortex` in den Einstellungen stehen.
use crate::cosmos::{Cosmos, EMBER, Page, count, mono, pill};
use crate::theme::{self, Pal};
use crate::ui::{at, clip};
use crate::{Act, App, Where, editor, md, moment};
use chrono::{Datelike, Duration, Local, NaiveDate};
use eframe::egui::{self, Align2, Color32, CursorIcon, Frame, Id, Margin, Rect, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Farben der Reihen, wie im Cortex
const ROWS: [u32; 11] = [0xe8a35c, 0x7fb4e6, 0xb79be8, 0x7fd0b6, 0xe58aa5, 0xd9cf7a, 0x9aa3b8, 0xc77f5a, 0x5f9ea8, 0xa8c97f, 0x8f7fc4];
const WARN: Color32 = Color32::from_rgb(0xe9, 0xb8, 0x72);
const RED: Color32 = Color32::from_rgb(0xe5, 0x8a, 0xa5);
fn row(i: usize) -> Color32 {
    let h = ROWS[i % ROWS.len()];
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

#[derive(Clone, Debug, Default)]
struct Use {
    model: String,
    calls: f64,
    /// Eingabe, Ausgabe, Cache gelesen, Cache geschrieben
    n: [f64; 4],
}
#[derive(Default)]
struct Token {
    days: BTreeMap<NaiveDate, Vec<Use>>,
    /// nach Kosten sortiert; die Farbe bleibt über alle Zeiträume gleich
    models: Vec<String>,
    /// Dollar je Million Tokens
    prices: HashMap<String, [f64; 4]>,
}
#[derive(Default)]
struct Series {
    short: String,
    name: String,
    v: Vec<f64>,
}
#[derive(Default)]
struct Market {
    title: String,
    day: Option<NaiveDate>,
    blocks: Vec<(String, Vec<String>)>,
    sources: Vec<(String, String)>,
    from: String,
    days: Vec<NaiveDate>,
    series: Vec<Series>,
}
struct Plan {
    title: String,
    day: Option<NaiveDate>,
    parts: Vec<(String, String)>,
}

#[derive(Default)]
pub struct Data {
    src: BTreeMap<&'static str, PathBuf>,
    seen: BTreeMap<&'static str, SystemTime>,
    token: Option<Token>,
    market: Option<Market>,
    plan: Option<Plan>,
    range: usize,
    tokens: bool,
    months: bool,
    /// Limit je Woche und je Monat in Dollar, 0 = keins
    pub limit: [f64; 2],
    span: usize,
    hide: HashSet<String>,
    done: bool,
}

fn date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}
fn show_day(d: NaiveDate) -> String {
    d.format("%d.%m.%Y").to_string()
}
/// 1234567.8 → 1.234.567,80
pub fn num(x: f64, dec: usize) -> String {
    let s = format!("{:.dec$}", x.abs());
    let (a, b) = s.split_once('.').unwrap_or((&s, ""));
    let mut o = String::new();
    for (i, c) in a.chars().enumerate() {
        if i > 0 && (a.len() - i) % 3 == 0 {
            o.push('.');
        }
        o.push(c);
    }
    if dec > 0 {
        o = format!("{o},{b}");
    }
    if x < 0.0 && o.chars().any(|c| c.is_ascii_digit() && c != '0') { format!("−{o}") } else { o }
}
fn usd(x: f64) -> String {
    format!("{} $", num(x, 2))
}
fn short(x: f64) -> String {
    match x {
        x if x >= 1e9 => format!("{} Mrd.", num(x / 1e9, 1)),
        x if x >= 1e6 => format!("{} Mio.", num(x / 1e6, 1)),
        x if x >= 1e4 => format!("{} Tsd.", num(x / 1e3, 0)),
        x => num(x, 0),
    }
}
fn eur(x: f64) -> String {
    format!("{} €", num(x, if x >= 1000.0 { 0 } else if x >= 1.0 { 2 } else { 5 }))
}
fn pct(x: f64) -> String {
    format!("{}{} %", if x > 0.0 { "+" } else { "" }, num(x, 1))
}

impl Use {
    fn tokens(&self) -> f64 {
        self.n.iter().sum()
    }
}
impl Token {
    fn read(v: &Value, prices: Option<&Value>) -> Option<Token> {
        // Datei ist entweder die Liste selbst oder {updated, rows}
        let rows = v.as_array().or_else(|| v["rows"].as_array())?;
        let mut t = Token::default();
        for p in prices.and_then(Value::as_array).into_iter().flatten() {
            let f = |k: &str| p[k].as_f64().unwrap_or(0.0);
            t.prices.insert(p["model"].as_str()?.into(), [f("input"), f("output"), f("cache_read"), f("cache_write")]);
        }
        for r in rows {
            let (Some(d), Some(m)) = (r["day"].as_str().and_then(date), r["model"].as_str()) else { continue };
            let f = |k: &str| r[k].as_f64().filter(|x| x.is_finite()).unwrap_or(0.0);
            t.days.entry(d).or_default().push(Use { model: m.into(), calls: f("calls"), n: [f("input"), f("output"), f("cache_read"), f("cache_write")] });
        }
        let mut c: BTreeMap<&str, (f64, f64)> = BTreeMap::new();
        for u in t.days.values().flatten() {
            let e = c.entry(&u.model).or_default();
            e.0 += t.cost(u).unwrap_or(0.0);
            e.1 += u.tokens();
        }
        let mut m: Vec<(&str, (f64, f64))> = c.into_iter().collect();
        m.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        t.models = m.into_iter().map(|x| x.0.to_string()).collect();
        (!t.days.is_empty()).then_some(t)
    }
    fn cost(&self, u: &Use) -> Option<f64> {
        let p = self.prices.get(&u.model)?;
        Some(u.n.iter().zip(p).map(|(n, p)| n * p).sum::<f64>() / 1e6)
    }
    fn day_cost(&self, d: NaiveDate) -> f64 {
        self.days.get(&d).into_iter().flatten().filter_map(|u| self.cost(u)).sum()
    }
}
impl Market {
    fn read(v: &Value) -> Option<Market> {
        let list = |v: &Value| v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
        let mut blocks: Vec<(String, Vec<String>)> = vec![("Das Wichtigste".into(), list(&v["kern"]))];
        blocks.extend(v["bloecke"].as_array()?.iter().map(|b| (b["titel"].as_str().unwrap_or("").into(), list(&b["punkte"]))));
        blocks.push(("Nicht gesichert".into(), list(&v["offen"])));
        blocks.retain(|b| !b.1.is_empty());
        let k = &v["kurse"];
        let days: Vec<NaiveDate> = list(&k["tage"]).iter().filter_map(|d| date(d)).collect();
        let series = k["serien"].as_array().into_iter().flatten().map(|s| Series { short: s["kurz"].as_str().unwrap_or("").into(), name: s["name"].as_str().unwrap_or("").into(), v: s["w"].as_array().into_iter().flatten().filter_map(Value::as_f64).filter(|x| *x > 0.0).collect() }).filter(|s| s.v.len() == days.len() && days.len() > 2).collect();
        let sources = v["quellen"].as_array().into_iter().flatten().filter_map(|q| Some((q["titel"].as_str().unwrap_or("").to_string(), q["url"].as_str().filter(|u| u.starts_with("https://"))?.to_string()))).collect();
        Some(Market { title: v["titel"].as_str().unwrap_or("Marktlage").into(), day: v["stand"].as_str().and_then(date), blocks, sources, from: k["quelle"].as_str().unwrap_or("").into(), days, series })
    }
}
impl Plan {
    fn read(v: &Value) -> Option<Plan> {
        let mut parts: Vec<(String, String)> = vec![];
        for l in v["text"].as_str()?.lines() {
            match l.strip_prefix("## ") {
                Some(h) => parts.push((h.trim().into(), String::new())),
                None => {
                    if parts.is_empty() {
                        parts.push((String::new(), String::new()));
                    }
                    let t = &mut parts.last_mut().unwrap().1;
                    *t += l;
                    t.push('\n');
                }
            }
        }
        parts.retain(|p| !p.0.is_empty() || !p.1.trim().is_empty());
        for p in &mut parts {
            p.1 = p.1.trim().into();
        }
        Some(Plan { title: v["titel"].as_str().unwrap_or("Content-Plan").into(), day: v["stand"].as_str().and_then(date), parts })
    }
}

/// „Woche 2 · 11.–17.1.“ → erster und letzter Tag; das Jahr richtet sich nach dem Stand des Plans
fn week(h: &str, stand: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let re = regex::Regex::new(r"(\d{1,2})\.(?:(\d{1,2})\.)?\s*[–-]\s*(\d{1,2})\.(\d{1,2})\.").unwrap();
    let c = re.captures(h)?;
    let n = |i: usize| c.get(i).and_then(|x| x.as_str().parse::<u32>().ok());
    let (m2, m1) = (n(4)?, n(2).or(n(4))?);
    let year = |m: u32| stand.year() + (m + 6 < stand.month()) as i32;
    Some((NaiveDate::from_ymd_opt(year(m1), m1, n(1)?)?, NaiveDate::from_ymd_opt(year(m2), m2, n(3)?)?))
}

impl Data {
    /// Quellen aus den Einstellungen; gelten nur für den Ordner, zu dem sie gehören
    pub fn connect(&mut self, cfg: &Value, root: &Path) {
        let same = |a: &Path, b: &Path| a.to_string_lossy().replace('/', "\\").eq_ignore_ascii_case(&b.to_string_lossy().replace('/', "\\"));
        let on = cfg["ordner"].as_str().is_some_and(|o| same(Path::new(o), root));
        let limit = [cfg["limit_woche"].as_f64().unwrap_or(0.0), cfg["limit_monat"].as_f64().unwrap_or(0.0)];
        let src = ["token", "preise", "markt", "content", "termine"].into_iter().filter(|_| on).filter_map(|k| Some((k, PathBuf::from(cfg[k].as_str()?)))).collect();
        *self = Data { src, limit, range: 2, span: 2, ..Default::default() };
        self.refresh();
    }
    /// Liest geänderte Dateien neu. Eine halb geschriebene Datei lässt den alten Stand stehen.
    pub fn refresh(&mut self) {
        let mut fresh = HashSet::new();
        for (k, p) in &self.src {
            let t = std::fs::metadata(p).and_then(|m| m.modified()).ok();
            if t.is_some() && t.as_ref() != self.seen.get(k) {
                fresh.insert(*k);
                self.seen.insert(k, t.unwrap());
            }
        }
        if fresh.is_empty() {
            return;
        }
        let get = |k: &str| -> Option<Value> { serde_json::from_slice(&std::fs::read(self.src.get(k)?).ok()?).ok() };
        if fresh.contains("token") || fresh.contains("preise") {
            self.token = get("token").and_then(|v| Token::read(&v, get("preise").as_ref())).or(self.token.take());
        }
        if fresh.contains("markt") {
            self.market = get("markt").and_then(|v| Market::read(&v)).or(self.market.take());
        }
        if fresh.contains("content") {
            self.plan = get("content").and_then(|v| Plan::read(&v)).or(self.plan.take());
        }
    }
    /// Datei mit den Terminen der nächsten Tage
    pub fn dates(&self) -> Option<&Path> {
        self.src.get("termine").map(PathBuf::as_path)
    }
    pub fn has(&self, p: Page) -> bool {
        match p {
            Page::Sky | Page::Open | Page::Today => true,
            Page::Token => self.token.is_some(),
            Page::Market => self.market.is_some(),
            Page::Content => self.plan.is_some(),
        }
    }
}

// ---------------------------------------------------------------- Bausteine

pub fn card<R>(ui: &mut Ui, p: &Pal, glow: bool, f: impl FnOnce(&mut Ui) -> R) -> R {
    let s = Stroke::new(1.0, if glow { EMBER.gamma_multiply(0.75) } else { p.line });
    let r = Frame::new().fill(p.island.gamma_multiply(0.94)).stroke(s).corner_radius(14).inner_margin(Margin::symmetric(18, 15)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        f(ui)
    });
    ui.add_space(6.0);
    r.inner
}
pub fn title(ui: &mut Ui, t: &str, p: &Pal) {
    ui.label(RichText::new(t).font(theme::disp(17.0)).color(p.text));
}
pub fn note(ui: &mut Ui, t: &str, col: Color32) {
    ui.label(RichText::new(t).font(theme::sans(12.5)).color(col));
}
/// Verteilt Karten so auf Spalten, dass sie etwa gleich lang werden
fn masonry<T>(ui: &mut Ui, items: Vec<(f32, T)>, min: f32, mut f: impl FnMut(&mut Ui, T)) {
    let n = ((ui.available_width() / min) as usize).clamp(1, 3).min(items.len().max(1));
    let mut cols: Vec<(f32, Vec<T>)> = (0..n).map(|_| (0.0, vec![])).collect();
    for (h, t) in items {
        let c = cols.iter_mut().min_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        c.0 += h;
        c.1.push(t);
    }
    ui.columns(n, |u| {
        for (u, c) in u.iter_mut().zip(cols) {
            u.spacing_mut().item_spacing.y = 5.0;
            for t in c.1 {
                f(u, t);
            }
        }
    });
}
fn tip(ui: &Ui, at: egui::Pos2, lines: Vec<(Option<Color32>, String)>, p: &Pal) {
    let g: Vec<_> = lines.into_iter().map(|(c, t)| (c, ui.painter().layout_no_wrap(t, theme::sans(12.5), p.text))).collect();
    let size = vec2(g.iter().map(|x| x.1.size().x + if x.0.is_some() { 15.0 } else { 0.0 }).fold(0.0, f32::max) + 24.0, g.iter().map(|x| x.1.size().y + 3.0).sum::<f32>() + 17.0);
    let view = ui.ctx().content_rect();
    let mut r = Rect::from_min_size(at + vec2(14.0, -size.y - 8.0), size);
    if r.right() > view.right() - 8.0 {
        r = r.translate(vec2(-size.x - 28.0, 0.0));
    }
    r = r.translate(vec2(0.0, (view.top() + 8.0 - r.top()).max(0.0)));
    let q = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("seiten-info")));
    q.add(p.shadow().as_shape(r, 10));
    q.rect(r, 10, p.raised, Stroke::new(1.0, p.line), StrokeKind::Inside);
    let mut y = r.top() + 9.0;
    for (c, t) in g {
        if let Some(c) = c {
            q.circle_filled(pos2(r.left() + 15.0, y + t.size().y / 2.0), 4.0, c);
        }
        let h = t.size().y;
        q.galley(pos2(r.left() + if c.is_some() { 27.0 } else { 12.0 }, y), t, p.text);
        y += h + 3.0;
    }
}
/// Tabelle mit rechtsbündigen Zahlen. Jede Zeile: Farbe, Zellen; die letzte Zeile ist die Summe
fn table(ui: &mut Ui, head: &[&str], rows: &[(Option<Color32>, Vec<String>)], p: &Pal) {
    let lay = |ui: &Ui, t: &str, f| ui.painter().layout_no_wrap(t.into(), f, Color32::PLACEHOLDER);
    let mut w: Vec<f32> = head.iter().map(|h| lay(ui, h, theme::sans(12.5)).size().x).collect();
    for (_, r) in rows {
        for (k, t) in r.iter().enumerate() {
            w[k] = w[k].max(lay(ui, t, theme::semi(13.0)).size().x + if k == 0 { 18.0 } else { 0.0 });
        }
    }
    let need: f32 = w.iter().map(|x| x + 26.0).sum();
    let full = ui.available_width().max(need);
    let extra = (full - need) / w.len() as f32;
    for (i, r) in std::iter::once(&(None, head.iter().map(|h| h.to_string()).collect::<Vec<_>>())).chain(rows).enumerate() {
        let (q, s) = ui.allocate_exact_size(vec2(full, 29.0), Sense::hover());
        let last = i == rows.len();
        if s.hovered() && i > 0 {
            ui.painter().rect_filled(q, 6, p.raised);
        }
        if i > 0 {
            ui.painter().hline(q.x_range(), q.top(), Stroke::new(1.0, p.line));
        }
        let mut x = q.left() + 4.0;
        for (k, t) in r.1.iter().enumerate() {
            let g = lay(ui, t, if i == 0 { theme::sans(12.5) } else if last || k == 0 { theme::semi(13.0) } else { theme::sans(13.0) });
            let cw = w[k] + 26.0 + extra;
            let gx = if k == 0 { x + if i > 0 && !last { 18.0 } else { 0.0 } } else { x + cw - g.size().x - 14.0 };
            if let (0, Some(c)) = (k, r.0) {
                ui.painter().circle_filled(pos2(x + 5.0, q.center().y), 4.0, c);
            }
            ui.painter().galley(pos2(gx, q.center().y - g.size().y / 2.0), g, if i == 0 { p.muted } else { p.text });
            x += cw;
        }
    }
}
/// Runde Obergrenze für eine Achse
fn nice(x: f64) -> f64 {
    let m = 10f64.powf(x.max(1e-9).log10().floor());
    [1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 7.5, 10.0].into_iter().map(|k| k * m).find(|k| *k >= x * 0.999).unwrap_or(x)
}
struct Bar {
    parts: Vec<(Color32, f64)>,
    info: Vec<(Option<Color32>, String)>,
    label: String,
}
/// Gestapelte Balken mit Achse, Hinweis beim Zeigen und wahlweise einer Grenzlinie
fn bars(ui: &mut Ui, salt: &str, b: &[Bar], unit: &dyn Fn(f64) -> String, limit: f64, p: &Pal) {
    let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
    let q = ui.painter().clone();
    let top = nice(b.iter().map(|b| b.parts.iter().map(|x| x.1).sum::<f64>()).fold(limit, f64::max));
    let w = [0.0, 0.5, 1.0].iter().map(|k| q.layout_no_wrap(unit(top * k), theme::sans(11.5), p.muted).size().x).fold(0.0, f32::max) + 12.0;
    let plot = Rect::from_min_max(r.min + vec2(w, 8.0), r.max - vec2(0.0, 24.0));
    for k in [0.0, 0.5, 1.0] {
        let y = plot.bottom() - plot.height() * k as f32;
        q.hline(plot.x_range(), y, Stroke::new(1.0, p.line));
        q.text(pos2(plot.left() - 9.0, y), Align2::RIGHT_CENTER, unit(top * k), theme::sans(11.5), p.muted);
    }
    let step = plot.width() / b.len().max(1) as f32;
    let bw = (step * 0.72).clamp(1.0, 46.0);
    let hot = s.hover_pos().filter(|m| m.x >= plot.left()).map(|m| ((m.x - plot.left()) / step) as usize).filter(|i| *i < b.len());
    for (i, x) in b.iter().enumerate() {
        let cx = plot.left() + step * (i as f32 + 0.5);
        if hot == Some(i) {
            q.rect_filled(Rect::from_x_y_ranges(cx - step / 2.0..=cx + step / 2.0, plot.y_range()), 4, Color32::from_white_alpha(12));
        }
        let mut y = plot.bottom();
        let grow = ui.ctx().animate_bool_with_time(Id::unique((salt, "auf")), true, 0.5);
        for (c, v) in x.parts.iter().filter(|x| x.1 > 0.0) {
            let h = (*v / top) as f32 * plot.height() * grow;
            let gap = if h > 4.0 { 1.0 } else { 0.0 };
            q.rect_filled(Rect::from_min_max(pos2(cx - bw / 2.0, y - h + gap), pos2(cx + bw / 2.0, y)), if bw > 8.0 { 2.0 } else { 0.0 }, if hot.is_none_or(|h| h == i) { *c } else { c.gamma_multiply(0.6) });
            y -= h;
        }
    }
    if limit > 0.0 {
        let y = plot.bottom() - (limit / top) as f32 * plot.height();
        q.extend(Shape::dashed_line(&[pos2(plot.left(), y), pos2(plot.right(), y)], Stroke::new(1.2, WARN), 5.0, 4.0));
    }
    let every = b.len().div_ceil(6).max(1);
    for (i, x) in b.iter().enumerate().filter(|(i, _)| i % every == 0) {
        let cx = plot.left() + step * (i as f32 + 0.5);
        let g = q.layout_no_wrap(x.label.clone(), theme::sans(11.5), p.muted);
        let gx = (cx - g.size().x / 2.0).clamp(plot.left(), (plot.right() - g.size().x).max(plot.left()));
        q.galley(pos2(gx, plot.bottom() + 7.0), g, p.muted);
    }
    if let Some(i) = hot {
        tip(ui, s.hover_pos().unwrap(), b[i].info.clone(), p);
    }
}

// ---------------------------------------------------------------- Seiten

impl App {
    pub(crate) fn page(&mut self, ui: &mut Ui, r: Rect, c: &mut Cosmos, acts: &mut Vec<Act>) {
        let mut u = at(ui, r, "kosmos-seite");
        let page = c.page;
        ScrollArea::vertical().id_salt(("kosmos-seite", page as u8)).auto_shrink(false).show(&mut u, |ui| {
            ui.set_width(r.width() - 12.0);
            match page {
                Page::Today => self.today_page(ui, c, acts),
                Page::Open => self.open_tasks(ui, c, acts),
                Page::Token => self.tokens(ui, &mut c.data),
                Page::Market => self.market(ui, &mut c.data, acts),
                Page::Content => self.plan(ui, &c.data, acts),
                Page::Sky => {}
            }
            ui.add_space(30.0);
        });
    }

    fn open_tasks(&mut self, ui: &mut Ui, c: &mut Cosmos, acts: &mut Vec<Act>) {
        let p = self.pal;
        type Row = (usize, String, bool);
        struct Group {
            area: usize,
            notes: Vec<(usize, Option<NaiveDate>, Vec<Row>)>,
        }
        let today = Local::now().date_naive();
        let (mut total, mut done) = (0, 0);
        let mut groups: Vec<Group> = vec![];
        for (a, ar) in c.areas.iter().enumerate() {
            let mut g = Group { area: a, notes: vec![] };
            for i in ar.members.iter().filter(|i| c.hits.as_ref().is_none_or(|h| h.contains(i))) {
                let Some(n) = self.v.notes.get(&c.stars[*i].path) else { continue };
                let mut rows: Vec<Row> = vec![];
                for (r, ch) in &n.meta.tasks {
                    let ok = *ch != ' ';
                    total += 1;
                    done += ok as usize;
                    if ok && !c.data.done {
                        continue;
                    }
                    let line = &n.text[editor::lines(&n.text, r)];
                    let l = line.trim_start_matches(['>', ' ', '\t']);
                    let t = md::list_head(l).map_or(l, |h| &l[h.text..]);
                    rows.push((n.text[..r.start].matches('\n').count(), md::plain(t), ok));
                }
                if !rows.is_empty() {
                    let due = ["faellig", "fällig", "due"].iter().find_map(|k| n.meta.prop(k).first().and_then(|d| date(d)));
                    g.notes.push((*i, due, rows));
                }
            }
            // Fälliges zuerst
            g.notes.sort_by_key(|n| (n.1.is_none(), n.1));
            if !g.notes.is_empty() {
                groups.push(g);
            }
        }
        ui.horizontal(|ui| {
            ui.label(RichText::new(count(total - done, "offene Aufgabe", "offene Aufgaben")).font(theme::disp(24.0)).color(p.text));
            ui.add_space(10.0);
            ui.label(mono(&format!("{done} erledigt"), &p));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pill(ui, "Erledigte zeigen", c.data.done, &p).clicked() {
                    c.data.done ^= true;
                }
            });
        });
        ui.add_space(8.0);
        if groups.is_empty() {
            card(ui, &p, false, |ui| note(ui, if c.hits.is_some() { "Keine offene Aufgabe passt zur Suche." } else { "Keine offenen Aufgaben. Eine Zeile „- [ ] …“ in einer Notiz erscheint hier." }, p.muted));
            return;
        }
        let items = groups.into_iter().map(|g| (60.0 + g.notes.iter().map(|n| 30.0 + 24.0 * n.2.iter().map(|r| 1.0 + (r.1.chars().count() / 46) as f32).sum::<f32>()).sum::<f32>(), g)).collect();
        masonry(ui, items, 350.0, |ui, g| {
            let ar = &c.areas[g.area];
            card(ui, &p, false, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(10.0, 20.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 7.0, ar.col.gamma_multiply(0.18));
                    ui.painter().circle_filled(r.center(), 4.0, ar.col);
                    ui.label(RichText::new(&ar.name).font(theme::disp(16.0)).color(p.text));
                    ui.label(RichText::new(g.notes.iter().map(|n| n.2.len()).sum::<usize>().to_string()).font(theme::mono(11.5)).color(p.muted));
                });
                for (i, due, rows) in g.notes {
                    let s = &c.stars[i];
                    ui.add_space(6.0);
                    let (r, h) = ui.allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                    let mut w = r.width();
                    if let Some(d) = due {
                        let late = d < today;
                        let t = if d == today { "heute fällig".into() } else { format!("{} {}", if late { "überfällig seit" } else { "fällig" }, show_day(d)) };
                        w -= ui.painter().text(r.right_center(), Align2::RIGHT_CENTER, t, theme::semi(12.0), if late { RED } else { WARN }).width() + 10.0;
                    }
                    let g = clip(ui, &s.title, theme::semi(13.0), if h.hovered() { EMBER } else { ar.col }, w);
                    ui.painter().galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, p.text);
                    if h.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Notiz öffnen").clicked() {
                        acts.push(Act::Open(s.path.clone(), Where::Here));
                    }
                    for (line, t, ok) in rows {
                        let w = ui.available_width() - 26.0;
                        let mut j = egui::text::LayoutJob::simple(t, theme::sans(13.5), if ok { p.faint } else { p.text }, w);
                        if ok {
                            j.sections[0].format.strikethrough = Stroke::new(1.0, p.faint);
                        }
                        let g = ui.painter().layout_job(j);
                        let (r, h) = ui.allocate_exact_size(vec2(w + 26.0, g.size().y.max(19.0) + 3.0), Sense::click());
                        editor::checkbox(ui, Rect::from_center_size(r.min + vec2(9.0, 10.5), Vec2::splat(14.0)), ok, h.hovered(), &p);
                        ui.painter().galley(r.min + vec2(26.0, 1.0), g, p.text);
                        if h.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            acts.push(Act::Task(s.path.clone(), line));
                        }
                    }
                }
            });
        });
    }

    fn tokens(&mut self, ui: &mut Ui, d: &mut Data) {
        let p = self.pal;
        let Some(t) = &d.token else { return };
        let (first, last) = (*t.days.keys().next().unwrap(), *t.days.keys().last().unwrap());
        let spans = [("1 Tag", 1), ("7 Tage", 7), ("30 Tage", 30), ("90 Tage", 90), ("Gesamt", 100_000)];
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (i, (n, _)) in spans.iter().enumerate() {
                if pill(ui, n, d.range == i, &p).clicked() {
                    d.range = i;
                }
            }
        });
        ui.add_space(4.0);
        let from = first.max(last - Duration::days(spans[d.range].1 - 1));
        let days: Vec<NaiveDate> = from.iter_days().take_while(|x| *x <= last).collect();
        let rows: Vec<&Use> = days.iter().filter_map(|x| t.days.get(x)).flatten().collect();
        let cost: f64 = rows.iter().filter_map(|u| t.cost(u)).sum();
        let kpi = [
            ("Kosten", usd(cost)),
            ("Tokens", short(rows.iter().map(|u| u.tokens()).sum())),
            ("Aufrufe", num(rows.iter().map(|u| u.calls).sum(), 0)),
            ("Aktive Tage", format!("{} von {}", days.iter().filter(|x| t.days.contains_key(x)).count(), days.len())),
        ];
        let n = if ui.available_width() > 620.0 { 4 } else { 2 };
        for part in kpi.chunks(n) {
            ui.columns(n, |u| {
                for (u, (k, v)) in u.iter_mut().zip(part) {
                    card(u, &p, false, |ui| {
                        ui.label(mono(k, &p));
                        ui.label(RichText::new(v).font(theme::disp(25.0)).color(p.text));
                    });
                }
            });
        }
        note(ui, &format!("Gerechnet zu API-Listenpreisen, {} bis {}.", show_day(from), show_day(last)), p.muted);
        let mut free: Vec<&str> = rows.iter().filter(|u| !t.prices.contains_key(&u.model)).map(|u| u.model.as_str()).collect();
        free.sort();
        free.dedup();
        if !free.is_empty() {
            note(ui, &format!("Für {} ist kein Preis hinterlegt. Die Tokens zählen mit, die Kosten fehlen in den Summen.", free.join(", ")), WARN);
        }
        ui.add_space(4.0);
        let name = |m: &str| m.trim_start_matches("claude-").to_string();
        let col = |m: &str| row(t.models.iter().position(|x| x == m).unwrap_or(6));
        let info = |x: NaiveDate| {
            let mut l = vec![(None, format!("{}, {}", crate::DAYS[x.weekday().num_days_from_monday() as usize], show_day(x))), (None, format!("{} · {} Tokens", usd(t.day_cost(x)), short(t.days.get(&x).into_iter().flatten().map(Use::tokens).sum())))];
            let mut u: Vec<&Use> = t.days.get(&x).into_iter().flatten().collect();
            u.sort_by(|a, b| t.cost(b).partial_cmp(&t.cost(a)).unwrap());
            l.extend(u.into_iter().map(|u| (Some(col(&u.model)), format!("{}: {}", name(&u.model), t.cost(u).map_or("kein Preis".into(), usd)))));
            l
        };

        let (mut months, mut limit) = (d.months, d.limit);
        let activity = |ui: &mut Ui| {
            card(ui, &p, false, |ui| {
                title(ui, "Aktivität pro Tag", &p);
                ui.add_space(4.0);
                let lead = first.weekday().num_days_from_monday() as i64;
                let all = (last - first).num_days() + 1;
                let weeks = (lead + all + 6) / 7;
                let cell = (ui.available_width() / weeks as f32 - 3.0).clamp(5.0, 30.0);
                let max = first.iter_days().take(all as usize).map(|x| t.day_cost(x)).fold(1e-9, f64::max);
                let (r, s) = ui.allocate_exact_size(vec2(weeks as f32 * (cell + 3.0), 7.0 * (cell + 3.0)), Sense::hover());
                let mut hot = None;
                for k in 0..all {
                    let (x, i) = (first + Duration::days(k), k + lead);
                    let q = Rect::from_min_size(r.min + vec2((i / 7) as f32, (i % 7) as f32) * (cell + 3.0), Vec2::splat(cell));
                    let v = t.day_cost(x);
                    let a = if v > 0.0 { 0.14 + 0.86 * (v / max).sqrt() as f32 } else { 0.0 } * if x < from { 0.4 } else { 1.0 };
                    ui.painter().rect_filled(q, 3, p.raised.lerp_to_gamma(EMBER, a));
                    if let Some(m) = s.hover_pos().filter(|m| q.expand(1.5).contains(*m)) {
                        ui.painter().rect_stroke(q, 3, Stroke::new(1.5, p.text), StrokeKind::Outside);
                        hot = Some((m, x));
                    }
                }
                if let Some((m, x)) = hot {
                    tip(ui, m, info(x), &p);
                }
            });
        };
        let mut trend = |ui: &mut Ui| {
            card(ui, &p, false, |ui| {
                ui.horizontal(|ui| {
                    title(ui, "Trend", &p);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if pill(ui, "Monate", months, &p).clicked() {
                            months = true;
                        }
                        if pill(ui, "Wochen", !months, &p).clicked() {
                            months = false;
                        }
                    });
                });
                let start = |x: NaiveDate| if months { x.with_day(1).unwrap() } else { x - Duration::days(x.weekday().num_days_from_monday() as i64) };
                let mut sum: BTreeMap<NaiveDate, f64> = first.iter_days().take_while(|x| *x <= last).map(|x| (start(x), 0.0)).collect();
                for x in t.days.keys() {
                    *sum.entry(start(*x)).or_default() += t.day_cost(*x);
                }
                let v: Vec<(NaiveDate, f64)> = sum.into_iter().collect();
                let v = &v[v.len().saturating_sub(if months { 12 } else { 16 })..];
                let l = limit[months as usize];
                let say = |x: NaiveDate| if months { moment("MMMM YYYY", x.and_hms_opt(0, 0, 0).unwrap()) } else { format!("Woche ab {}", show_day(x)) };
                let b: Vec<Bar> = v.iter().map(|(x, c)| Bar { parts: vec![(if l > 0.0 && *c >= l { RED } else if l > 0.0 && *c >= l * 0.8 { WARN } else { EMBER }, *c)], info: vec![(None, say(*x)), (None, usd(*c))], label: if months { moment("MMM", x.and_hms_opt(0, 0, 0).unwrap()) } else { x.format("%d.%m.").to_string() } }).collect();
                bars(ui, "trend", &b, &usd, l, &p);
                let cur = v.last().map_or(0.0, |x| x.1);
                let mut s = format!("{} bisher {}", if months { "Laufender Monat" } else { "Laufende Woche" }, usd(cur));
                if v.len() > 1 {
                    s += &format!(", davor {}", usd(v[v.len() - 2].1));
                }
                if l > 0.0 {
                    s += &format!(". Das sind {} % des Limits", num(cur / l * 100.0, 0));
                }
                ui.horizontal(|ui| {
                    note(ui, &format!("{s}."), if l > 0.0 && cur >= l * 0.8 { WARN } else { p.muted });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.add(egui::DragValue::new(&mut limit[months as usize]).range(0.0..=1e6).speed(1.0).custom_formatter(|x, _| if x <= 0.0 { "keins".into() } else { usd(x) }).custom_parser(|s| s.replace(['$', '.'], "").replace(',', ".").trim().parse().ok()));
                        note(ui, if months { "Limit je Monat" } else { "Limit je Woche" }, p.muted);
                    });
                });
            });
        };
        if ui.available_width() > 900.0 {
            ui.columns(2, |u| {
                activity(&mut u[0]);
                trend(&mut u[1]);
            });
        } else {
            activity(ui);
            trend(ui);
        }
        let mut tokens = d.tokens;
        card(ui, &p, false, |ui| {
            ui.horizontal(|ui| {
                title(ui, "Verlauf pro Tag", &p);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pill(ui, "Tokens", tokens, &p).clicked() {
                        tokens = true;
                    }
                    if pill(ui, "Kosten", !tokens, &p).clicked() {
                        tokens = false;
                    }
                });
            });
            let b: Vec<Bar> = days
                .iter()
                .map(|x| Bar {
                    parts: t.models.iter().map(|m| (col(m), t.days.get(x).into_iter().flatten().filter(|u| u.model == *m).map(|u| if tokens { u.tokens() } else { t.cost(u).unwrap_or(0.0) }).sum())).collect(),
                    info: info(*x),
                    label: x.format("%d.%m.").to_string(),
                })
                .collect();
            bars(ui, "verlauf", &b, &|v| if tokens { short(v) } else { usd(v) }, 0.0, &p);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(7.0, 4.0);
                for m in t.models.iter().filter(|m| rows.iter().any(|u| u.model == **m)) {
                    let (r, _) = ui.allocate_exact_size(vec2(9.0, 16.0), Sense::hover());
                    ui.painter().circle_filled(r.center(), 4.0, col(m));
                    ui.label(RichText::new(name(m)).font(theme::sans(12.5)).color(p.muted));
                    ui.add_space(8.0);
                }
            });
        });
        card(ui, &p, false, |ui| {
            title(ui, "Pro Modell", &p);
            ui.add_space(2.0);
            let mut sum = [0.0; 5];
            let mut lines = vec![];
            for m in t.models.iter().filter(|m| rows.iter().any(|u| u.model == **m)) {
                let mut s = [0.0; 5];
                for u in rows.iter().filter(|u| u.model == *m) {
                    s[0] += u.calls;
                    for k in 0..4 {
                        s[k + 1] += u.n[k];
                    }
                }
                let c = if t.prices.contains_key(m) { usd(rows.iter().filter(|u| u.model == *m).filter_map(|u| t.cost(u)).sum()) } else { "kein Preis".into() };
                lines.push((Some(col(m)), std::iter::once(name(m)).chain(s.iter().map(|x| short(*x))).chain([c]).collect()));
                (0..5).for_each(|k| sum[k] += s[k]);
            }
            lines.push((None, std::iter::once("Summe".to_string()).chain(sum.iter().map(|x| short(*x))).chain([usd(cost)]).collect()));
            ScrollArea::horizontal().id_salt("modelle").show(ui, |ui| table(ui, &["Modell", "Aufrufe", "Eingabe", "Ausgabe", "Cache gelesen", "Cache geschrieben", "Kosten"], &lines, &p));
        });
        (d.tokens, d.months) = (tokens, months);
        if d.limit != limit {
            d.limit = limit;
            self.set_limit(limit);
        }
    }

    fn market(&mut self, ui: &mut Ui, d: &mut Data, acts: &mut Vec<Act>) {
        let p = self.pal;
        let Some(m) = &d.market else { return };
        ui.label(RichText::new(&m.title).font(theme::disp(24.0)).color(p.text));
        let old = m.day.map(|x| (Local::now().date_naive() - x).num_days()).unwrap_or(0);
        note(ui, &format!("{}Recherche von Claude, keine Anlageberatung.", m.day.map(|x| format!("Stand {}. ", show_day(x))).unwrap_or_default()), p.muted);
        if old > 7 {
            note(ui, &format!("Dieser Stand ist {old} Tage alt. Kurse und Aussagen können überholt sein."), WARN);
        }
        ui.add_space(6.0);
        let (mut span, mut flip) = (d.span, None);
        if !m.series.is_empty() {
            card(ui, &p, false, |ui| {
                ui.horizontal(|ui| {
                    title(ui, "Kursverlauf", &p);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (i, t) in ["7 Tage", "30 Tage", "90 Tage"].iter().enumerate().rev() {
                            if pill(ui, t, span == i, &p).clicked() {
                                span = i;
                            }
                        }
                    });
                });
                ui.horizontal_wrapped(|ui| {
                    for (i, s) in m.series.iter().enumerate() {
                        let on = !d.hide.contains(&s.short);
                        let b = egui::Button::new(RichText::new(format!("●  {}", s.name)).font(theme::sans(12.5)).color(if on { row(COIN[i % 4]) } else { p.faint })).fill(if on { p.raised } else { Color32::TRANSPARENT }).stroke(Stroke::new(1.0, p.line)).corner_radius(14);
                        if ui.add(b).clicked() {
                            flip = Some(s.short.clone());
                        }
                    }
                });
                let n = m.days.len();
                let from = n.saturating_sub([7, 30, 90][span] + 1);
                let vis: Vec<(usize, Vec<f64>)> = m.series.iter().enumerate().filter(|s| !d.hide.contains(&s.1.short)).map(|(i, s)| (i, s.v[from..].iter().map(|v| (v / s.v[from] - 1.0) * 100.0).collect())).collect();
                let (lo, hi) = vis.iter().flat_map(|x| &x.1).fold((0f64, 0f64), |a, v| (a.0.min(*v), a.1.max(*v)));
                let step = nice((hi - lo).max(0.1) / 4.0);
                let (lo, hi) = ((lo / step).floor() * step, ((hi / step).ceil() * step).max(step));
                let (r, s) = ui.allocate_exact_size(vec2(ui.available_width(), 270.0), Sense::hover());
                let q = ui.painter().clone();
                let plot = Rect::from_min_max(r.min + vec2(58.0, 10.0), r.max - vec2(48.0, 26.0));
                let x = |k: usize| plot.left() + plot.width() * k as f32 / (n - from - 1).max(1) as f32;
                let y = |v: f64| plot.bottom() - plot.height() * ((v - lo) / (hi - lo)) as f32;
                let mut v = lo;
                while v <= hi + step * 0.5 {
                    let zero = v.abs() < step * 1e-6;
                    q.hline(plot.x_range(), y(v), Stroke::new(1.0, if zero { p.faint } else { p.line }));
                    q.text(pos2(plot.left() - 8.0, y(v)), Align2::RIGHT_CENTER, pct(if zero { 0.0 } else { v }), theme::sans(11.5), p.muted);
                    v += step;
                }
                for k in [0, (n - from - 1) / 2, n - from - 1] {
                    q.text(pos2(x(k), plot.bottom() + 8.0), if k == 0 { Align2::LEFT_TOP } else if k == n - from - 1 { Align2::RIGHT_TOP } else { Align2::CENTER_TOP }, m.days[from + k].format("%d.%m.").to_string(), theme::sans(11.5), p.muted);
                }
                let mut ends: Vec<(f32, usize)> = vec![];
                for (i, v) in &vis {
                    q.add(Shape::line(v.iter().enumerate().map(|(k, v)| pos2(x(k), y(*v))).collect(), Stroke::new(2.0, row(COIN[i % 4]))));
                    ends.push((y(*v.last().unwrap()), *i));
                }
                ends.sort_by(|a, b| a.0.total_cmp(&b.0));
                for k in 1..ends.len() {
                    ends[k].0 = ends[k].0.max(ends[k - 1].0 + 14.0);
                }
                for (y, i) in ends {
                    q.text(pos2(plot.right() + 7.0, y), Align2::LEFT_CENTER, &m.series[i].short, theme::semi(11.5), row(COIN[i % 4]));
                }
                let hot = s.hover_pos().filter(|m| plot.expand(12.0).contains(*m)).map(|h| (h, (((h.x - plot.left()) / plot.width() * (n - from - 1) as f32).round().max(0.0) as usize).min(n - from - 1)));
                if let Some((h, k)) = hot {
                    q.vline(x(k), plot.y_range(), Stroke::new(1.0, p.faint));
                    let mut l = vec![(None, show_day(m.days[from + k]))];
                    for (i, v) in &vis {
                        q.circle(pos2(x(k), y(v[k])), 4.0, row(COIN[i % 4]), Stroke::new(2.0, p.island));
                        l.push((Some(row(COIN[i % 4])), format!("{}: {} ({})", m.series[*i].name, eur(m.series[*i].v[from + k]), pct(v[k]))));
                    }
                    tip(ui, h, l, &p);
                }
                note(ui, &format!("Veränderung seit {}{}. Vergangene Kurse sagen nichts über künftige.", show_day(m.days[from]), if m.from.is_empty() { String::new() } else { format!(", Tageswerte von {}", m.from) }), p.muted);
            });
        }
        let items = m.blocks.iter().map(|b| (60.0 + b.1.iter().map(|x| 24.0 + x.chars().count() as f32 * 0.42).sum::<f32>(), b)).collect();
        masonry(ui, items, 400.0, |ui, b| {
            card(ui, &p, b.0 == "Das Wichtigste", |ui| {
                title(ui, &b.0, &p);
                ui.add_space(4.0);
                let t: String = b.1.iter().map(|x| format!("- {}\n", x.replace('\n', " "))).collect();
                self.read_text(ui, "", &t, 13.5, acts);
            });
        });
        if !m.sources.is_empty() {
            card(ui, &p, false, |ui| {
                title(ui, "Quellen", &p);
                for (t, u) in &m.sources {
                    if ui.add(egui::Label::new(RichText::new(if t.is_empty() { u } else { t }).font(theme::sans(13.0)).color(EMBER)).sense(Sense::click())).on_hover_cursor(CursorIcon::PointingHand).on_hover_text(u).clicked() {
                        acts.push(Act::Url(u.clone()));
                    }
                }
            });
        }
        d.span = span;
        if let Some(k) = flip {
            let left = m.series.len() - d.hide.len();
            if !d.hide.remove(&k) && left > 1 {
                d.hide.insert(k);
            }
        }
    }

    fn plan(&mut self, ui: &mut Ui, d: &Data, acts: &mut Vec<Act>) {
        let p = self.pal;
        let Some(pl) = &d.plan else { return };
        ui.label(RichText::new(&pl.title).font(theme::disp(24.0)).color(p.text));
        if let Some(x) = pl.day {
            note(ui, &format!("Stand {}", show_day(x)), p.muted);
        }
        ui.add_space(6.0);
        let today = Local::now().date_naive();
        // die laufende Woche, sonst die nächste
        let weeks: Vec<Option<(NaiveDate, NaiveDate)>> = pl.parts.iter().map(|x| week(&x.0, pl.day.unwrap_or(today))).collect();
        let now = weeks.iter().position(|w| w.is_some_and(|w| w.0 <= today && today <= w.1));
        let next = weeks.iter().enumerate().filter_map(|(i, w)| w.filter(|w| w.0 > today).map(|w| (w.0, i))).min().map(|x| x.1);
        // die Woche, um die es gerade geht, steht vorn
        let first = now.or(next);
        let mut order: Vec<(usize, &(String, String))> = pl.parts.iter().enumerate().collect();
        order.sort_by_key(|x| Some(x.0) != first);
        let items = order.into_iter().map(|(i, x)| (70.0 + x.1.lines().map(|l| 24.0 + (l.chars().count() / 52) as f32 * 20.0).sum::<f32>(), (i, x))).collect();
        masonry(ui, items, 380.0, |ui, (i, x)| {
            let tag = if now == Some(i) { "Diese Woche" } else if now.is_none() && next == Some(i) { "Als Nächstes" } else { "" };
            card(ui, &p, !tag.is_empty(), |ui| {
                if !tag.is_empty() {
                    ui.label(mono(tag, &p).color(EMBER));
                }
                title(ui, &x.0, &p);
                ui.add_space(4.0);
                self.read_text(ui, "", &x.1, 13.5, acts);
            });
        });
    }
}
/// Farben der Coins wie im Cortex
const COIN: [usize; 4] = [0, 1, 3, 4];

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_read_german() {
        assert_eq!(num(1234567.891, 2), "1.234.567,89");
        assert_eq!(num(-0.04, 1), "0,0");
        assert_eq!(num(-12.0, 0), "−12");
        assert_eq!((short(1.26e6), eur(0.123456), pct(3.21)), ("1,3 Mio.".into(), "0,12346 €".into(), "+3,2 %".into()));
        assert_eq!((nice(0.7), nice(10.0), nice(1700.0)), (0.75, 10.0, 2000.0));
    }

    #[test]
    fn costs_and_missing_prices() {
        let rows = json!([{"day": "2026-12-01", "model": "a", "input": 1e6, "output": 2e6, "cache_read": 0, "cache_write": 0, "calls": 3}, {"day": "2026-12-03", "model": "neu", "input": 5, "calls": 1}, {"day": "kaputt", "model": "a"}]);
        let prices = json!([{"model": "a", "input": 2, "output": 10, "cache_read": 0.1, "cache_write": 1}]);
        for v in [rows.clone(), json!({"updated": "x", "rows": rows})] {
            let t = Token::read(&v, Some(&prices)).unwrap();
            assert_eq!(t.days.len(), 2);
            assert_eq!(t.day_cost(date("2026-12-01").unwrap()), 22.0);
            assert_eq!(t.cost(&t.days[&date("2026-12-03").unwrap()][0]), None);
            assert_eq!(t.models, ["a", "neu"]);
        }
        assert!(Token::read(&json!([]), None).is_none());
    }

    #[test]
    fn plan_weeks_cross_the_year() {
        let s = date("2026-12-23").unwrap();
        assert_eq!(week("Woche 1 · 4.–10.1.", s), Some((date("2027-01-04").unwrap(), date("2027-01-10").unwrap())));
        assert_eq!(week("Woche 0 · 28.12.–3.1.", s), Some((date("2026-12-28").unwrap(), date("2027-01-03").unwrap())));
        assert_eq!(week("Regeln beim Posten", s), None);
        let p = Plan::read(&json!({"titel": "T", "stand": "2026-12-23", "text": "Vorab\n## A\n- x\n\n## B\ny"})).unwrap();
        assert_eq!(p.parts, [("".into(), "Vorab".into()), ("A".into(), "- x".into()), ("B".to_string(), "y".to_string())]);
    }

    #[test]
    fn sources_belong_to_one_folder() {
        let dir = std::env::temp_dir().join(format!("basalt-test-quellen-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("c.json");
        std::fs::write(&f, r###"{"titel":"T","text":"## A\nx"}"###).unwrap();
        let cfg = json!({"ordner": "C:/Notizen", "content": f.to_string_lossy()});
        let mut d = Data::default();
        d.connect(&cfg, Path::new("C:\\Anderswo"));
        assert!(!d.has(Page::Content) && d.has(Page::Open));
        d.connect(&cfg, Path::new("C:\\notizen"));
        assert!(d.has(Page::Content) && !d.has(Page::Token));
        // kaputte Datei: alter Stand bleibt
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::write(&f, "{").unwrap();
        d.refresh();
        assert!(d.has(Page::Content));
        let _ = std::fs::remove_dir_all(dir);
    }
}
