#![cfg_attr(not(test), windows_subsystem = "windows")]
mod canvas;
mod cosmos;
mod cosmos_gpu;
mod demo;
mod editor;
#[cfg(test)]
mod flow;
mod graph;
mod i18n;
mod logs;
mod mcp;
mod md;
mod overlay;
mod pages;
mod physics;
mod quick;
mod reader;
mod search;
mod sync;
mod theme;
mod today;
mod ui;
mod vault;
mod views;
mod win;

use chrono::{Datelike, Local, NaiveDateTime, Timelike};
use eframe::egui::{self, Key, Modifiers, Vec2, vec2};
use editor::{Cmd, Ed};
use graph::Graph;
use md::Link;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use theme::Pal;
use vault::Vault;

pub const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];
pub const DAYS: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];
const RECENT: usize = 25;

// ---------------------------------------------------------------- Aktionen

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Where {
    Here,
    Tab,
    Side,
}
impl From<Modifiers> for Where {
    fn from(m: Modifiers) -> Self {
        match (m.command, m.alt) {
            (true, true) => Where::Side,
            (true, false) => Where::Tab,
            _ => Where::Here,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Act {
    Open(String, Where),
    /// Linkziel, Ausgangsnotiz
    Follow(String, String, Where),
    Url(String),
    Tag(String),
    Task(String, usize),
    Close(usize),
    Focus(usize),
    Jump(String, Range<usize>),
    LinkMention(String, Range<usize>),
    Move(String, String),
    New(String, bool),
    Rename(String),
    Delete(String),
    Mark(String),
    Versions(String),
    /// Eigenschaft in den Kopfdaten setzen oder herausnehmen
    SetProp(String, String, Option<String>),
    Run(C),
}
impl Act {
    pub fn link(l: Link, from: &str, w: Where) -> Act {
        match l {
            Link::Note(t, _) => Act::Follow(t, from.into(), w),
            Link::Url(u) => Act::Url(u),
            Link::Tag(t) => Act::Tag(t),
        }
    }
}

/// Alle Befehle: Kennung, Name, Taste
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum C {
    Layout(usize),
    Switcher,
    Palette,
    SearchAll,
    NewNote,
    NewCanvas,
    Daily,
    DailyPrev,
    DailyNext,
    Graph,
    Random,
    Read,
    Template,
    Props,
    Slides,
    Find,
    Replace,
    Rename,
    Delete,
    Mark,
    Versions,
    Side,
    Back,
    Forward,
    CloseTab,
    Reopen,
    NextTab,
    PrevTab,
    Save,
    Left,
    Right,
    Theme,
    Settings,
    OpenVault,
    Reveal,
    Bold,
    Italic,
    Strike,
    Mark2,
    Code,
    Comment,
    Link,
    Check,
    Bullet,
    Number,
    Quote,
    Head(usize),
    Callout,
    CodeBlock,
    Table,
    Rule,
    LineUp,
    LineDown,
    LineDelete,
}
const CT: Modifiers = Modifiers::COMMAND;
const CS: Modifiers = Modifiers { alt: false, ctrl: false, shift: true, mac_cmd: false, command: true };
const CA: Modifiers = Modifiers { alt: true, ctrl: false, shift: false, mac_cmd: false, command: true };
const AL: Modifiers = Modifiers::ALT;
const NO: Modifiers = Modifiers::NONE;

pub const COMMANDS: &[(C, &str, Option<(Modifiers, Key)>)] = &[
    (C::Layout(0), "Anordnung: Werkbank", Some((AL, Key::Num1))),
    (C::Layout(1), "Anordnung: Orbit", Some((AL, Key::Num2))),
    (C::Layout(2), "Anordnung: Stapel", Some((AL, Key::Num3))),
    (C::Layout(3), "Anordnung: Kartenwand", Some((AL, Key::Num4))),
    (C::Layout(4), "Anordnung: Fokus", Some((AL, Key::Num5))),
    (C::Layout(5), "Anordnung: Tafel", Some((AL, Key::Num6))),
    (C::Layout(6), "Anordnung: Zeitleiste", Some((AL, Key::Num7))),
    (C::Layout(7), "Anordnung: Kalender", Some((AL, Key::Num8))),
    (C::Layout(8), "Anordnung: Kosmos", Some((AL, Key::Num9))),
    (C::Switcher, "Notiz schnell öffnen", Some((CT, Key::O))),
    (C::SearchAll, "In allen Notizen suchen", Some((CS, Key::F))),
    (C::NewNote, "Neue Notiz", Some((CT, Key::N))),
    (C::NewCanvas, "Neuer Canvas", None),
    (C::Daily, "Heutige Tagesnotiz öffnen", None),
    (C::DailyPrev, "Vorherige Tagesnotiz", None),
    (C::DailyNext, "Nächste Tagesnotiz", None),
    (C::Graph, "Graph öffnen", Some((CT, Key::G))),
    (C::Random, "Zufällige Notiz öffnen", None),
    (C::Read, "Zwischen Schreiben und Lesen wechseln", Some((CT, Key::E))),
    (C::Template, "Vorlage einfügen", None),
    (C::Props, "Eigenschaften bearbeiten", None),
    (C::Slides, "Als Präsentation zeigen", None),
    (C::Find, "In der Notiz suchen", Some((CT, Key::F))),
    (C::Replace, "In der Notiz ersetzen", Some((CT, Key::H))),
    (C::Rename, "Umbenennen", Some((NO, Key::F2))),
    (C::Delete, "Notiz löschen", None),
    (C::Mark, "Lesezeichen setzen oder entfernen", None),
    (C::Versions, "Frühere Stände ansehen", None),
    (C::Side, "Daneben öffnen", None),
    (C::Back, "Zurück", Some((CA, Key::ArrowLeft))),
    (C::Forward, "Vorwärts", Some((CA, Key::ArrowRight))),
    (C::CloseTab, "Tab schließen", Some((CT, Key::W))),
    (C::Reopen, "Geschlossenen Tab wieder öffnen", Some((CS, Key::T))),
    (C::NextTab, "Nächster Tab", Some((CT, Key::Tab))),
    (C::PrevTab, "Vorheriger Tab", Some((CS, Key::Tab))),
    (C::Save, "Speichern", Some((CT, Key::S))),
    (C::Left, "Linke Leiste ein- oder ausblenden", None),
    (C::Right, "Rechte Leiste ein- oder ausblenden", None),
    (C::Theme, "Hell oder dunkel", None),
    (C::Settings, "Einstellungen", Some((CT, Key::Comma))),
    (C::OpenVault, "Anderen Ordner öffnen", None),
    (C::Reveal, "Ordner im Explorer zeigen", None),
    (C::Bold, "Text: Fett", Some((CT, Key::B))),
    (C::Italic, "Text: Kursiv", Some((CT, Key::I))),
    (C::Strike, "Text: Durchgestrichen", None),
    (C::Mark2, "Text: Markieren", None),
    (C::Code, "Text: Code", None),
    (C::Comment, "Text: Kommentar", Some((CT, Key::Slash))),
    (C::Link, "Text: Weblink", Some((CT, Key::K))),
    (C::Check, "Zeile: Aufgabe", Some((CT, Key::L))),
    (C::Bullet, "Zeile: Aufzählung", None),
    (C::Number, "Zeile: Nummerierung", None),
    (C::Quote, "Zeile: Zitat", None),
    (C::Head(1), "Zeile: Überschrift 1", None),
    (C::Head(2), "Zeile: Überschrift 2", None),
    (C::Head(3), "Zeile: Überschrift 3", None),
    (C::Head(0), "Zeile: Überschrift entfernen", None),
    (C::Callout, "Einfügen: Hinweiskasten", None),
    (C::CodeBlock, "Einfügen: Codeblock", None),
    (C::Table, "Einfügen: Tabelle", None),
    (C::Rule, "Einfügen: Trennlinie", None),
    (C::LineUp, "Zeile nach oben", Some((AL, Key::ArrowUp))),
    (C::LineDown, "Zeile nach unten", Some((AL, Key::ArrowDown))),
    (C::LineDelete, "Zeile löschen", Some((CT, Key::D))),
    (C::Palette, "Befehle anzeigen", Some((CT, Key::P))),
];

pub fn key_text(m: Modifiers, k: Key) -> String {
    let n = match k {
        Key::ArrowLeft => "←",
        Key::ArrowRight => "→",
        Key::ArrowUp => "↑",
        Key::ArrowDown => "↓",
        Key::Comma => ",",
        Key::Slash => "/",
        k => k.name(),
    };
    format!("{}{}{}{n}", if m.command { "Strg+" } else { "" }, if m.shift { "Umschalt+" } else { "" }, if m.alt { "Alt+" } else { "" })
}

/// Genau diese Umschalttasten, damit AltGr-Zeichen wie € nichts auslösen
pub fn hit(ctx: &egui::Context, m: Modifiers, k: Key) -> bool {
    ctx.input_mut(|i| {
        let n = i.modifiers;
        n.command == m.command && n.shift == m.shift && n.alt == m.alt && i.consume_key(n, k)
    })
}

// ---------------------------------------------------------------- Zustand

#[derive(Clone, PartialEq, Debug)]
pub enum View {
    Empty,
    Note(String),
    Graph,
    Canvas(String),
    Image(String),
}
impl View {
    fn of(p: &str) -> View {
        match vault::ext(p).as_str() {
            "md" => View::Note(p.into()),
            "canvas" => View::Canvas(p.into()),
            _ if vault::is_image(p) => View::Image(p.into()),
            _ => View::Empty,
        }
    }
    pub fn path(&self) -> Option<&str> {
        match self {
            View::Note(p) | View::Canvas(p) | View::Image(p) => Some(p),
            _ => None,
        }
    }
    pub fn title(&self) -> &str {
        match self {
            View::Empty => "Neuer Tab",
            View::Graph => "Graph",
            _ => vault::title(self.path().unwrap()),
        }
    }
}

pub struct Tab {
    pub view: View,
    past: Vec<View>,
    next: Vec<View>,
    pub read: bool,
    pub id: u64,
}

#[derive(Clone)]
pub struct Cfg {
    pub dark: bool,
    pub accent: usize,
    pub size: f32,
    pub narrow: bool,
    pub read: bool,
    pub ask: bool,
    pub layout: usize,
    pub daily_dir: String,
    pub daily_fmt: String,
    pub daily_tpl: String,
    pub tpl_dir: String,
    pub left_w: f32,
    pub right_w: f32,
    pub sort: usize,
    pub lang: i18n::Lang,
    pub log_keywords: BTreeMap<String, Vec<String>>,
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg { dark: true, accent: 0, size: 16.0, narrow: true, read: false, ask: true, layout: 0, daily_dir: "Tagebuch".into(), daily_fmt: "YYYY-MM-DD".into(), daily_tpl: "Vorlagen/Tagesnotiz".into(), tpl_dir: "Vorlagen".into(), left_w: 270.0, right_w: 300.0, sort: 0, lang: i18n::Lang::De, log_keywords: BTreeMap::new() }
    }
}

impl Cfg {
    /// Tagesnotiz und Vorlagen liegen je Sammlung woanders: gemerkter Stand, sonst Obsidians eigene Einstellung
    pub fn places(&mut self, all: &Value, root: &Path) {
        let key = root.to_string_lossy().to_string();
        let st = &all["vaults"][&key];
        // Stände ohne eigene Angaben: die allgemeinen gelten nur für die zuletzt offene Sammlung
        let d = if all["last"].as_str() == Some(&key) { self.clone() } else { Cfg::default() };
        let read = |f: &str| std::fs::read(root.join(".obsidian").join(f)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).unwrap_or(Value::Null);
        let (day, tpl) = (read("daily-notes.json"), read("templates.json"));
        let pick = |k: &str, o: &Value, d: &str| st[k].as_str().or(o.as_str()).unwrap_or(d).to_string();
        self.daily_dir = pick("daily_dir", &day["folder"], &d.daily_dir);
        self.daily_fmt = pick("daily_fmt", &day["format"], &d.daily_fmt);
        self.daily_tpl = pick("daily_tpl", &day["template"], &d.daily_tpl);
        self.tpl_dir = pick("tpl_dir", &tpl["folder"], &d.tpl_dir);
    }
    /// Der Kosmos bringt die Farben des Cortex mit
    pub fn palette(&self) -> Pal {
        if self.layout == 8 { Pal::space() } else { Pal::new(self.dark, self.accent) }
    }
    pub fn read(all: &Value) -> Cfg {
        let d = Cfg::default();
        let c = &all["app"];
        let (b, f, s) = (|k: &str, d: bool| c[k].as_bool().unwrap_or(d), |k: &str, d: f32| c[k].as_f64().map_or(d, |x| x as f32), |k: &str, d: &str| c[k].as_str().unwrap_or(d).to_string());
        Cfg {
            dark: b("dark", d.dark),
            accent: f("accent", 0.0) as usize,
            size: f("size", d.size).clamp(10.0, 30.0),
            narrow: b("narrow", d.narrow),
            read: b("read", d.read),
            ask: b("ask", d.ask),
            layout: (f("layout", 0.0) as usize).min(8),
            daily_dir: s("daily_dir", &d.daily_dir),
            daily_fmt: s("daily_fmt", &d.daily_fmt),
            daily_tpl: s("daily_tpl", &d.daily_tpl),
            tpl_dir: s("tpl_dir", &d.tpl_dir),
            left_w: f("left_w", d.left_w).clamp(200.0, 900.0),
            right_w: f("right_w", d.right_w).clamp(200.0, 900.0),
            sort: f("sort", 0.0) as usize % 6,
            lang: i18n::Lang::parse(&s("lang", "de")),
            log_keywords: logs::parse_keywords(&c["log_keywords"]),
        }
    }
}

#[derive(PartialEq, Clone, Copy)]
pub enum LeftTab {
    Files,
    Search,
    Marks,
    Tags,
}
#[derive(PartialEq, Clone, Copy)]
pub enum RightTab {
    Back,
    Outline,
    Out,
}

pub enum Dialog {
    New { dir: String, text: String, folder: bool },
    Rename { path: String, text: String, fix: bool, links: usize },
    Delete(String),
    Versions(String, Vec<(u64, PathBuf)>, Option<String>),
    Settings,
}
#[derive(Clone, Copy, PartialEq)]
pub enum PickMode {
    Notes,
    Commands,
    Templates,
}
pub struct Pick {
    pub mode: PickMode,
    pub q: String,
    pub sel: usize,
}

pub struct FindBar {
    pub q: String,
    pub r: String,
    pub replace: bool,
    pub focus: bool,
}

pub struct App {
    pub v: Vault,
    pub pal: Pal,
    pub cfg: Cfg,
    pub tabs: Vec<Tab>,
    pub cur: usize,
    pub split: Option<u64>,
    next_id: u64,
    closed: Vec<View>,
    pub eds: HashMap<String, Ed>,
    pub parsed: HashMap<String, (u64, Rc<Vec<md::Block>>)>,
    pub canvases: HashMap<String, canvas::Canvas>,
    pub g: Graph,
    pub lg: Graph,
    pub left: LeftTab,
    pub right: RightTab,
    pub show_left: [bool; 9],
    pub show_right: bool,
    pub card: bool,
    pub open_dirs: HashSet<String>,
    pub recent: Vec<String>,
    pub marks: Vec<String>,
    pub pick: Option<Pick>,
    pub dialog: Option<Dialog>,
    pub find: Option<FindBar>,
    pub slides: Option<(String, usize)>,
    pub query: String,
    pub query_focus: bool,
    pub results: Option<(u64, String, Result<Vec<(String, Vec<Range<usize>>)>, String>)>,
    pub mentions: Option<(u64, String, Vec<(String, Range<usize>)>)>,
    pub mentions_open: bool,
    pub wall: ui::Wall,
    pub vs: views::State,
    pub cos: cosmos::Cosmos,
    pub today: today::State,
    pub month: (i32, u32),
    pub toasts: Vec<(String, Instant, bool)>,
    pub sel_text: String,
    pub vaults: Vec<String>,
    home: PathBuf,
    all: Value,
    last_scan: Instant,
    pub cfg_dirty: bool,
    shot: Option<Shot>,
    frame: u32,
    inbox: Option<mpsc::Receiver<(Args, mpsc::Sender<String>)>>,
    /// was gerade im Menü am Symbol steht
    jumps: Option<Vec<(String, String)>>,
}

struct Shot {
    file: PathBuf,
}

fn config_home() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config"))).unwrap_or_else(std::env::temp_dir);
    base.join("Basalt")
}

fn read_settings(home: &Path) -> Value {
    std::fs::read(home.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

/// Name und Pfad der Tagesnotiz
fn daily_path(cfg: &Cfg, now: NaiveDateTime) -> Result<(String, String), String> {
    let name = moment(&cfg.daily_fmt, now).trim().to_string();
    let p = vault::clean(&vault::join(cfg.daily_dir.trim_matches('/'), &format!("{name}.md"))).ok_or("Das Format der Tagesnotiz ergibt keinen gültigen Dateinamen.")?;
    Ok((name, p))
}
fn template(v: &Vault, p: &str, title: &str, now: NaiveDateTime) -> Option<String> {
    let p = if vault::ext(p) == "md" { p.to_string() } else { format!("{p}.md") };
    v.notes.get(&p).map(|n| fill_template(&n.text, title, now))
}

/// Datum nach den Platzhaltern des Originals (YYYY, MM, DD, dddd, MMMM, HH, mm …)
pub fn moment(f: &str, d: NaiveDateTime) -> String {
    let mut o = String::new();
    let mut r = f;
    'a: while !r.is_empty() {
        if let Some(e) = r.strip_prefix('[').and_then(|x| x.find(']')) {
            o += &r[1..1 + e];
            r = &r[e + 2..];
            continue;
        }
        let (mo, wd) = (MONTHS[d.month0() as usize], DAYS[d.weekday().num_days_from_monday() as usize]);
        let short = |s: &str| s.chars().take(if s.len() > 4 { 3 } else { 4 }).collect::<String>();
        let table: [(&str, String); 17] = [
            ("YYYY", format!("{:04}", d.year())),
            ("YY", format!("{:02}", d.year().rem_euclid(100))),
            ("MMMM", mo.into()),
            ("MMM", short(mo)),
            ("MM", format!("{:02}", d.month())),
            ("M", d.month().to_string()),
            ("dddd", wd.into()),
            ("ddd", wd.chars().take(2).collect()),
            ("DD", format!("{:02}", d.day())),
            ("D", d.day().to_string()),
            ("WW", format!("{:02}", d.iso_week().week())),
            ("HH", format!("{:02}", d.hour())),
            ("H", d.hour().to_string()),
            ("mm", format!("{:02}", d.minute())),
            ("m", d.minute().to_string()),
            ("ss", format!("{:02}", d.second())),
            ("s", d.second().to_string()),
        ];
        for (k, v) in table {
            if let Some(x) = r.strip_prefix(k) {
                o += &v;
                r = x;
                continue 'a;
            }
        }
        let c = r.chars().next().unwrap();
        o.push(c);
        r = &r[c.len_utf8()..];
    }
    o
}

pub fn fill_template(t: &str, title: &str, now: NaiveDateTime) -> String {
    let re = regex::Regex::new(r"(?i)\{\{\s*(title|date|time)\s*(?::(.*?))?\}\}").unwrap();
    re.replace_all(t, |c: &regex::Captures| match (c[1].to_lowercase().as_str(), c.get(2)) {
        ("title", _) => title.to_string(),
        (_, Some(f)) => moment(f.as_str(), now),
        ("date", None) => moment("YYYY-MM-DD", now),
        _ => moment("HH:mm", now),
    })
    .into_owned()
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, a: Args) -> Self {
        theme::install_fonts(&cc.egui_ctx);
        egui_extras::install_image_loaders(&cc.egui_ctx);
        let shot = a.shot.map(|file| Shot { file });
        let home = a.home.unwrap_or_else(config_home);
        let all: Value = if shot.is_some() { Value::Null } else { read_settings(&home) };
        let mut cfg = Cfg::read(&all);
        cfg.dark &= !a.light;
        cfg.layout = a.layout.unwrap_or(cfg.layout).min(8);
        let vaults: Vec<String> = all["vaults"].as_object().map(|m| m.keys().cloned().collect()).unwrap_or_default();
        let last = all["last"].as_str().map(PathBuf::from).filter(|p| p.is_dir());
        let root = a.vault.or(last).unwrap_or_else(|| {
            let dir = if shot.is_some() { std::env::temp_dir().join("basalt-beispiel") } else { home.join("Beispiele") };
            let _ = demo::write(&dir, shot.is_some());
            dir
        });
        let today = Local::now();
        let mut app = App {
            v: Vault::default(),
            pal: cfg.palette(),
            tabs: vec![],
            cur: 0,
            split: None,
            next_id: 0,
            closed: vec![],
            eds: HashMap::new(),
            parsed: HashMap::new(),
            canvases: HashMap::new(),
            g: Graph::default(),
            lg: Graph::default(),
            left: LeftTab::Files,
            right: RightTab::Back,
            show_left: [true, false, false, false, false, false, false, false, true],
            show_right: true,
            card: true,
            // siehe C::Layout: neue Ansichten starten ohne Karte
            open_dirs: HashSet::new(),
            recent: vec![],
            marks: vec![],
            pick: None,
            dialog: None,
            find: None,
            slides: None,
            query: String::new(),
            query_focus: false,
            results: None,
            mentions: None,
            mentions_open: false,
            wall: Default::default(),
            vs: Default::default(),
            today: Default::default(),
            cos: cosmos::Cosmos::new(cc.wgpu_render_state.as_ref().map(|r| r.target_format)),
            month: (today.year(), today.month()),
            toasts: vec![],
            sel_text: String::new(),
            vaults,
            home,
            all,
            last_scan: Instant::now(),
            cfg_dirty: false,
            shot,
            frame: 0,
            inbox: None,
            jumps: None,
            cfg,
        };
        app.pal.apply(&cc.egui_ctx);
        app.load(root);
        let open_any = !a.open.is_empty();
        for p in a.open {
            match p.as_str() {
                "graph" => app.show(View::Graph, Where::Tab),
                "befehle" => app.run(&cc.egui_ctx, C::Palette),
                "einstellungen" => app.dialog = Some(Dialog::Settings),
                "daneben" => app.run(&cc.egui_ctx, C::Side),
                "folien" => app.run(&cc.egui_ctx, C::Slides),
                p if p.starts_with("suche=") => {
                    app.query = p[6..].into();
                    app.left = LeftTab::Search;
                }
                p => app.act(&cc.egui_ctx, Act::Open(p.into(), Where::Tab)),
            }
        }
        if let Some(r) = a.read {
            app.tabs.iter_mut().for_each(|t| t.read = r);
        }
        if let Some(x) = a.arr {
            app.g.set_arr(graph::ARRS[x.min(graph::ARRS.len() - 1)].0);
        }
        if let Some(c) = a.run {
            app.run(&cc.egui_ctx, c);
        }
        // wer nichts eigens öffnet, sieht in Tafel, Zeitleiste und Kalender erst die ganze Fläche
        if app.cfg.layout >= 5 && !open_any && a.run.is_none() {
            app.card = false;
        }
        app
    }

    /// Öffnet einen Ordner als Sammlung und stellt dessen letzten Stand her.
    pub fn load(&mut self, root: PathBuf) {
        self.save_all();
        self.keep_state();
        let key = root.to_string_lossy().to_string();
        let snaps = self.shot.is_none().then(|| {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut h = DefaultHasher::new();
            key.to_lowercase().hash(&mut h);
            self.home.join("Stände").join(format!("{:016x}", h.finish()))
        });
        self.v = Vault::open(root, snaps);
        let st = self.all["vaults"][&key].clone();
        let list = |k: &str| st[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>();
        self.cfg.places(&self.all, &self.v.root);
        self.recent = list("recent").into_iter().filter(|p| self.v.exists(p)).collect();
        self.marks = list("marks");
        self.open_dirs = list("open").into_iter().collect();
        self.tabs.clear();
        self.eds.clear();
        self.parsed.clear();
        self.canvases.clear();
        self.closed.clear();
        self.split = None;
        (self.g, self.lg) = (Graph::default(), Graph::default());
        (self.results, self.mentions) = (None, None);
        let views: Vec<View> = list("tabs").iter().map(|p| if p == "*graph" { View::Graph } else { View::of(p) }).filter(|v| v.path().is_none_or(|p| self.v.exists(p))).filter(|v| *v != View::Empty).collect();
        for w in views {
            self.show(w, Where::Tab);
        }
        self.cur = (st["cur"].as_u64().unwrap_or(0) as usize).min(self.tabs.len().saturating_sub(1));
        if self.tabs.is_empty() {
            let first = self.recent.first().cloned().or_else(|| self.v.notes.contains_key("Willkommen.md").then(|| "Willkommen.md".into())).or_else(|| self.v.notes.keys().next().cloned());
            self.show(first.map_or(View::Empty, |p| View::of(&p)), Where::Tab);
        }
        if st.is_null() {
            self.open_dirs = self.v.folders.iter().filter(|f| !f.contains('/')).take(2).cloned().collect();
        }
        if !self.vaults.contains(&key) {
            self.vaults.push(key);
        }
        self.v.tone.clear();
        self.cos.data.connect(&self.all["cortex"], &self.v.root);
        self.cfg_dirty = true;
    }

    pub fn set_limit(&mut self, l: [f64; 2]) {
        self.all["cortex"]["limit_woche"] = json!(l[0]);
        self.all["cortex"]["limit_monat"] = json!(l[1]);
        self.cfg_dirty = true;
    }

    fn keep_state(&mut self) {
        if self.v.root.as_os_str().is_empty() {
            return;
        }
        if !self.all.is_object() {
            self.all = json!({});
        }
        let c = &self.cfg;
        let mut app = json!({"dark": c.dark, "accent": c.accent, "size": c.size, "narrow": c.narrow, "read": c.read, "ask": c.ask, "layout": c.layout, "daily_dir": c.daily_dir, "daily_fmt": c.daily_fmt, "daily_tpl": c.daily_tpl, "tpl_dir": c.tpl_dir, "left_w": c.left_w, "right_w": c.right_w, "sort": c.sort});
        if c.lang != i18n::Lang::De {
            app["lang"] = json!(c.lang.code());
        }
        if !c.log_keywords.is_empty() {
            app["log_keywords"] = json!(c.log_keywords);
        }
        self.all["app"] = app;
        let key = self.v.root.to_string_lossy().to_string();
        self.all["last"] = json!(key);
        let tabs: Vec<&str> = self.tabs.iter().filter_map(|t| if t.view == View::Graph { Some("*graph") } else { t.view.path() }).collect();
        let open: Vec<&String> = self.open_dirs.iter().collect();
        self.all["vaults"][&key] = json!({"recent": self.recent, "marks": self.marks, "open": open, "tabs": tabs, "cur": self.cur, "daily_dir": c.daily_dir, "daily_fmt": c.daily_fmt, "daily_tpl": c.daily_tpl, "tpl_dir": c.tpl_dir});
    }

    /// Nachricht eines weiteren Starts: Menü am Symbol, Schnellnotiz oder Doppelklick
    fn receive(&mut self, ctx: &egui::Context, a: Args) -> String {
        if let Some(t) = a.note {
            return match self.change(&json!({"op": "log", "text": t})) {
                Ok(l) => {
                    self.toast(format!("Geloggt: {}", md::plain(l.trim_start_matches("- "))), false);
                    String::new()
                }
                Err(e) => e,
            };
        }
        if let Some(op) = a.op {
            // Antwort für Claude: Ergebnis und Fehler unterscheidbar
            return match self.change(&op) {
                Ok(t) => {
                    self.toast("Claude hat etwas in deinen Notizen ergänzt.", false);
                    json!({"ok": t}).to_string()
                }
                Err(e) => json!({"fehler": e}).to_string(),
            };
        }
        if let Some(p) = a.show {
            if self.cfg.layout != 8 {
                self.run(ctx, C::Layout(8));
            }
            self.cos.page = cosmos::Page::Sky;
            self.act(ctx, Act::Open(p, Where::Here));
        }
        if let Some(d) = a.vault.filter(|d| *d != self.v.root) {
            self.load(d);
        }
        for p in a.open {
            self.act(ctx, Act::Open(p, Where::Tab));
        }
        if let Some(c) = a.run {
            self.run(ctx, c);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        String::new()
    }

    /// Hält „Zuletzt geöffnet“ im Menü am Symbol aktuell
    fn update_jumps(&mut self) {
        // Schrägstriche, damit ein „\\“ vor dem Anführungszeichen nichts verschluckt
        let root = self.v.root.to_string_lossy().replace('\\', "/");
        let now: Vec<_> = self.recent.iter().take(6).map(|p| (vault::title(p).to_string(), format!("--vault \"{root}\" --open \"{p}\""))).collect();
        if self.jumps.as_ref() != Some(&now) {
            // ohne Menü läuft alles andere weiter
            let _ = win::jump_list(&now);
            self.jumps = Some(now);
        }
    }

    fn write_cfg(&mut self) {
        self.cfg_dirty = false;
        self.keep_state();
        if self.shot.is_some() {
            return;
        }
        let _ = std::fs::create_dir_all(&self.home);
        let tmp = self.home.join("settings.neu");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(&self.all).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(tmp, self.home.join("settings.json"));
        }
        // nur mit echtem Fenster, nicht im Test
        if self.inbox.is_some() {
            self.update_jumps();
        }
    }

    pub fn toast(&mut self, t: impl Into<String>, bad: bool) {
        self.toasts.push((t.into(), Instant::now(), bad));
    }

    pub fn save_all(&mut self) {
        for p in self.v.dirty() {
            self.save(&p);
        }
        for p in self.canvases.keys().cloned().collect::<Vec<_>>() {
            let r = self.canvases.get_mut(&p).unwrap().save(&self.v);
            self.report(r);
        }
    }
    fn save(&mut self, p: &str) {
        let r = self.v.save(p);
        if r.is_err() {
            // nicht jede Sekunde neu versuchen, aber den Text behalten
            if let Some(n) = self.v.notes.get_mut(p).filter(|n| n.dirty.is_some()) {
                n.dirty = Some(Instant::now() + Duration::from_secs(20));
            }
        }
        self.report(r);
    }
    fn report(&mut self, r: Result<Option<String>, String>) {
        match r {
            Ok(None) => {}
            Ok(Some(t)) | Err(t) => self.toast(t, true),
        }
    }

    // ------------------------------------------------------------ Tabs

    pub fn view(&self) -> &View {
        self.tabs.get(self.cur).map_or(&View::Empty, |t| &t.view)
    }
    pub fn note(&self) -> Option<String> {
        match self.view() {
            View::Note(p) => Some(p.clone()),
            _ => None,
        }
    }

    pub fn show(&mut self, w: View, how: Where) {
        if let Some(p) = w.path().map(String::from) {
            self.recent.retain(|x| *x != p);
            self.recent.insert(0, p);
            self.recent.truncate(RECENT);
        }
        self.card = true;
        self.find = None;
        let stack = self.cfg.layout == 2;
        // Schon offen? Dann dorthin springen statt doppelt zu öffnen.
        if how != Where::Here || stack {
            if let Some(i) = self.tabs.iter().position(|t| t.view == w && w != View::Empty) {
                if how == Where::Side {
                    self.split = Some(self.tabs[i].id);
                    if i == self.cur {
                        self.cur = self.tabs.iter().position(|t| Some(t.id) != self.split).unwrap_or(i);
                    }
                } else {
                    self.cur = i;
                }
                return;
            }
        }
        let new = how != Where::Here || stack || self.tabs.is_empty();
        if new && self.view() != &View::Empty || self.tabs.is_empty() {
            self.next_id += 1;
            let t = Tab { view: w, past: vec![], next: vec![], read: self.cfg.read, id: self.next_id };
            let at = if self.tabs.is_empty() { 0 } else { self.cur + 1 };
            self.tabs.insert(at, t);
            if how == Where::Side {
                self.split = Some(self.next_id);
            } else {
                self.cur = at;
            }
        } else {
            let t = &mut self.tabs[self.cur];
            if t.view != w {
                let old = std::mem::replace(&mut t.view, w);
                if old != View::Empty {
                    t.past.push(old);
                }
                t.next.clear();
            }
        }
        self.cfg_dirty = true;
    }

    fn close(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        let t = self.tabs.remove(i);
        if Some(t.id) == self.split {
            self.split = None;
        }
        if t.view != View::Empty {
            self.closed.push(t.view);
        }
        if self.tabs.is_empty() {
            self.show(View::Empty, Where::Tab);
        }
        if i < self.cur || self.cur >= self.tabs.len() {
            self.cur = self.cur.saturating_sub(1);
        }
        self.cfg_dirty = true;
    }

    fn travel(&mut self, back: bool) {
        let Some(t) = self.tabs.get_mut(self.cur) else { return };
        let (a, b) = if back { (&mut t.past, &mut t.next) } else { (&mut t.next, &mut t.past) };
        if let Some(w) = a.pop() {
            b.push(std::mem::replace(&mut t.view, w));
        }
    }
    pub fn can(&self, back: bool) -> bool {
        self.tabs.get(self.cur).is_some_and(|t| !if back { &t.past } else { &t.next }.is_empty())
    }

    /// Passt offene Ansichten an, wenn Dateien umziehen oder verschwinden.
    fn repath(&mut self, f: &dyn Fn(&str) -> Option<String>) {
        let fix = |w: &View| match w.path() {
            Some(p) => f(p).map(|p| View::of(&p)),
            None => Some(w.clone()),
        };
        for t in &mut self.tabs {
            t.view = fix(&t.view).unwrap_or(View::Empty);
            t.past = t.past.iter().filter_map(fix).collect();
            t.next = t.next.iter().filter_map(fix).collect();
        }
        self.closed = self.closed.iter().filter_map(fix).collect();
        self.recent = self.recent.iter().filter_map(|p| f(p)).collect();
        self.marks = self.marks.iter().filter_map(|p| f(p)).collect();
        self.canvases.clear();
        self.parsed.clear();
        self.eds.clear();
        self.cfg_dirty = true;
    }

    // ------------------------------------------------------------ Ausführen

    pub fn act(&mut self, ctx: &egui::Context, a: Act) {
        match a {
            Act::Open(p, w) => {
                let p = if self.v.exists(&p) { p } else { self.v.resolve(&p, "").unwrap_or(p) };
                match View::of(&p) {
                    View::Empty => {
                        // fremde Dateitypen dem System überlassen, aber nichts Ausführbares starten
                        if self.v.files.contains_key(&p) && matches!(vault::ext(&p).as_str(), "pdf" | "txt" | "csv" | "svg" | "mp3" | "wav" | "m4a" | "mp4" | "webm" | "docx" | "xlsx" | "odt") {
                            ctx.open_url(egui::OpenUrl::new_tab(format!("file:///{}", self.v.abs(&p).display().to_string().replace('\\', "/"))));
                        } else {
                            self.toast(format!("„{}“ kann hier nicht angezeigt werden.", vault::name(&p)), true);
                        }
                    }
                    x if self.v.exists(&p) => self.show(x, w),
                    _ => self.toast(format!("„{}“ gibt es nicht mehr.", vault::title(&p)), true),
                }
            }
            Act::Follow(t, from, w) => {
                let (name, sub) = t.split_once('#').map(|(a, b)| (a, Some(b))).unwrap_or((&t, None));
                match self.v.resolve(name, &from) {
                    Some(p) => {
                        self.act(ctx, Act::Open(p.clone(), w));
                        if let (Some(s), Some(n)) = (sub, self.v.notes.get(&p)) {
                            let s = s.rsplit('#').next().unwrap_or(s).to_lowercase();
                            if let Some(h) = n.meta.heads.iter().find(|h| h.1.to_lowercase() == s) {
                                self.act(ctx, Act::Jump(p, h.2..h.2));
                            }
                        }
                    }
                    None => {
                        let name = if vault::ext(name) == "md" { name.trim_end_matches(".md") } else { name };
                        match vault::clean(name) {
                            Some(n) => self.create(ctx, &format!("{n}.md"), "", w),
                            None => self.toast(format!("„{name}“ ist kein gültiger Name für eine Notiz."), true),
                        }
                    }
                }
            }
            Act::Url(u) => {
                if ["https://", "http://", "mailto:"].iter().any(|s| u.to_lowercase().starts_with(s)) {
                    ctx.open_url(egui::OpenUrl::new_tab(u));
                } else {
                    self.toast("Nur Web- und Mail-Adressen werden geöffnet.", true);
                }
            }
            Act::Tag(t) => {
                self.query = format!("tag:#{t}");
                self.left = LeftTab::Search;
                if self.cfg.layout == 3 {
                    self.wall.q = self.query.clone();
                } else if self.cfg.layout == 8 {
                    self.cos.q = self.query.clone();
                    self.show_left[8] = true;
                } else {
                    self.show_left[self.cfg.layout] = true;
                }
            }
            Act::Task(p, line) => {
                let was = self.v.notes.get(&p).and_then(|n| n.text.lines().nth(line)).map(String::from);
                if let Some(n) = self.v.notes.get_mut(&p).filter(|n| !n.locked) {
                    let at: usize = n.text.split_inclusive('\n').take(line).map(str::len).sum();
                    let l = n.text[at..].lines().next().unwrap_or("");
                    let q = l.len() - l.trim_start_matches(['>', ' ']).len();
                    if let Some((i, c)) = md::list_head(&l[q..]).and_then(|h| h.task) {
                        let i = at + q + i;
                        n.text.replace_range(i..i + c.len_utf8(), if c == ' ' { "x" } else { " " });
                        self.v.touch(&p);
                        // im Kosmos abgehakt heißt geschafft: das gehört auch ins Log
                        if self.cfg.layout == 8 {
                            let l = was.unwrap_or_default();
                            let l = l.trim_start_matches(['>', ' ', '\t']);
                            let task = md::plain(md::list_head(l).map_or(l, |h| &l[h.text..]));
                            if let Err(e) = logs::finished(&mut self.v, &self.cfg, &task, &p, c == ' ', Local::now().naive_local()) {
                                self.toast(e, true);
                            }
                            self.v.relink();
                        }
                    }
                }
            }
            Act::Close(i) => self.close(i),
            Act::Focus(i) => self.cur = i.min(self.tabs.len().saturating_sub(1)),
            Act::Jump(p, r) => {
                if self.view().path() != Some(&p) {
                    self.act(ctx, Act::Open(p.clone(), Where::Here));
                }
                if self.tabs[self.cur].read {
                    let line = self.v.notes.get(&p).map_or(0, |n| n.text[..r.start.min(n.text.len())].matches('\n').count());
                    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("springe"), (p, line)));
                } else {
                    self.ed(&p).select = Some(r);
                }
            }
            Act::LinkMention(p, r) => {
                if let Some(n) = self.v.notes.get_mut(&p).filter(|n| !n.locked && n.text.get(r.clone()).is_some()) {
                    let s = n.text[r.clone()].to_string();
                    let me = self.tabs[self.cur].view.title().to_string();
                    let l = if s == me { format!("[[{s}]]") } else { format!("[[{me}|{s}]]") };
                    n.text.replace_range(r, &l);
                    self.v.touch(&p);
                    self.v.relink();
                }
            }
            Act::Move(p, dir) => {
                if vault::parent(&p) != dir && p != dir && !dir.starts_with(&format!("{p}/")) {
                    self.rename(&p, &vault::join(&dir, vault::name(&p)), true);
                }
            }
            Act::New(dir, folder) => self.dialog = Some(Dialog::New { dir, text: String::new(), folder }),
            Act::Rename(p) => {
                let links = self.v.back.get(&p).map_or(0, Vec::len);
                let text = if self.v.folders.contains(&p) || !matches!(vault::ext(&p).as_str(), "md" | "canvas") { vault::name(&p) } else { vault::title(&p) }.to_string();
                self.dialog = Some(Dialog::Rename { path: p, text, fix: true, links });
            }
            Act::Delete(p) => {
                if self.cfg.ask {
                    self.dialog = Some(Dialog::Delete(p));
                } else {
                    self.delete(&p);
                }
            }
            Act::Mark(p) => {
                if self.marks.contains(&p) {
                    self.marks.retain(|m| *m != p);
                } else {
                    self.marks.push(p);
                }
                self.cfg_dirty = true;
            }
            Act::Versions(p) => {
                let h = self.v.history(&p);
                self.dialog = Some(Dialog::Versions(p, h, None));
            }
            Act::SetProp(p, k, v) => match self.v.notes.get_mut(&p) {
                Some(n) if !n.locked => {
                    n.text = md::set_prop(&n.text, &k, v.as_deref());
                    self.v.touch(&p);
                    self.v.relink();
                }
                _ => self.toast(format!("„{}“ lässt sich nicht ändern.", vault::title(&p)), true),
            },
            Act::Run(c) => self.run(ctx, c),
        }
    }

    pub fn create(&mut self, ctx: &egui::Context, p: &str, text: &str, w: Where) {
        match self.v.create(p, text) {
            Ok(()) => {
                self.act(ctx, Act::Open(p.into(), w));
                if let Some(t) = self.tabs.get_mut(self.cur) {
                    t.read = false;
                }
                if vault::ext(p) == "md" && w != Where::Side {
                    let n = text.len();
                    self.ed(p).select = Some(n..n);
                }
            }
            Err(e) => self.toast(e, true),
        }
    }

    pub fn rename(&mut self, from: &str, to: &str, fix: bool) {
        self.save_all();
        match self.v.rename(from, to, fix) {
            Ok(n) => {
                let (from, to) = (from.to_string(), to.to_string());
                let pre = format!("{from}/");
                self.repath(&|p| Some(if p == from { to.clone() } else { p.strip_prefix(&pre).map_or(p.into(), |r| format!("{to}/{r}")) }));
                if self.open_dirs.remove(&from) {
                    self.open_dirs.insert(to);
                }
                if n > 0 {
                    self.toast(format!("Links in {n} {} angepasst.", if n == 1 { "Notiz" } else { "Notizen" }), false);
                }
            }
            Err(e) => self.toast(e, true),
        }
    }

    pub fn delete(&mut self, p: &str) {
        self.save_all();
        match self.v.delete(p) {
            Ok(()) => {
                let pre = format!("{p}/");
                self.repath(&|x| (x != p && !x.starts_with(&pre)).then(|| x.into()));
                self.toast(format!("„{}“ liegt im Papierkorb.", vault::title(p)), false);
            }
            Err(e) => self.toast(e, true),
        }
    }

    pub fn ed(&mut self, p: &str) -> &mut Ed {
        self.eds.entry(p.into()).or_insert_with(|| Ed::new(egui::Id::unique(("schreiben", p))))
    }

    pub fn template(&self, p: &str, title: &str, now: NaiveDateTime) -> Option<String> {
        template(&self.v, p, title, now)
    }

    pub fn daily(&mut self, ctx: &egui::Context, d: chrono::NaiveDate) {
        let now = d.and_time(Local::now().time());
        let (name, p) = match daily_path(&self.cfg, now) {
            Ok(x) => x,
            Err(e) => return self.toast(e, true),
        };
        if self.v.exists(&p) {
            self.act(ctx, Act::Open(p, Where::Here));
        } else {
            let t = self.template(&self.cfg.daily_tpl, &name, now).unwrap_or_default();
            self.create(ctx, &p, &t, Where::Here);
        }
    }

    fn daily_step(&mut self, ctx: &egui::Context, dir: i32) {
        // Datum wird über denselben Weg gebildet wie der Name
        let pre = if self.cfg.daily_dir.is_empty() { String::new() } else { format!("{}/", self.cfg.daily_dir.trim_matches('/')) };
        let days: Vec<&String> = self.v.notes.keys().filter(|p| p.starts_with(&pre) && self.is_daily(p)).collect();
        let cur = self.note().filter(|p| self.is_daily(p));
        let to = match cur.and_then(|c| days.iter().position(|d| **d == c)) {
            Some(i) => i.checked_add_signed(dir as isize).and_then(|i| days.get(i)),
            None => days.last(),
        };
        match to.map(|p| p.to_string()) {
            Some(p) => self.act(ctx, Act::Open(p, Where::Here)),
            None => self.toast(if dir < 0 { "Keine frühere Tagesnotiz vorhanden." } else { "Keine spätere Tagesnotiz vorhanden." }, false),
        }
    }
    /// ponytail: erkennt nur Formate, die mit Jahr-Monat-Tag beginnen; für andere bräuchte es einen Datumsleser
    fn is_daily(&self, p: &str) -> bool {
        chrono::NaiveDate::parse_from_str(vault::title(p).get(..10).unwrap_or(""), "%Y-%m-%d").is_ok()
    }

    pub fn run(&mut self, ctx: &egui::Context, c: C) {
        let note = self.note();
        let ed = |s: &mut Self, c: Cmd| {
            let Some(p) = s.note() else { return };
            if s.tabs[s.cur].read || s.v.notes.get(&p).is_none_or(|n| n.locked) {
                return;
            }
            let mut t = std::mem::take(&mut s.v.notes.get_mut(&p).unwrap().text);
            s.ed(&p).cmd(ctx, &mut t, c);
            s.v.notes.get_mut(&p).unwrap().text = t;
            s.v.touch(&p);
        };
        match c {
            C::Layout(i) => {
                let swap = (i == 8) != (self.cfg.layout == 8);
                self.cfg.layout = i;
                if swap {
                    self.restyle(ctx);
                }
                // in Tafel, Zeitleiste, Kalender und Kosmos bleibt die Fläche erst frei
                self.card = i < 5;
                self.cfg_dirty = true;
                self.g.follow = true;
                if i == 1 && self.view() == &View::Graph {
                    self.card = false;
                }
            }
            C::Switcher => self.pick = Some(Pick { mode: PickMode::Notes, q: String::new(), sel: 0 }),
            C::Palette => self.pick = Some(Pick { mode: PickMode::Commands, q: String::new(), sel: 0 }),
            C::Template => self.pick = Some(Pick { mode: PickMode::Templates, q: String::new(), sel: 0 }),
            C::SearchAll => {
                self.left = LeftTab::Search;
                self.show_left[self.cfg.layout] = true;
                if self.cfg.layout == 8 {
                    self.cos.q_focus = true;
                    return;
                }
                self.query_focus = true;
            }
            C::NewNote => {
                let p = self.v.free("", "Unbenannt", ".md");
                self.create(ctx, &p, "", if self.blank() { Where::Here } else { Where::Tab });
            }
            C::NewCanvas => {
                let p = self.v.free("", "Unbenannt", ".canvas");
                self.create(ctx, &p, "{}", Where::Tab);
            }
            C::Daily => self.daily(ctx, Local::now().date_naive()),
            C::DailyPrev => self.daily_step(ctx, -1),
            C::DailyNext => self.daily_step(ctx, 1),
            C::Graph => self.show(View::Graph, Where::Tab),
            C::Random => {
                let n = self.v.notes.len();
                if n > 0 {
                    let i = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize / 97) % n;
                    let p = self.v.notes.keys().nth(i).unwrap().clone();
                    self.act(ctx, Act::Open(p, Where::Here));
                }
            }
            C::Read => {
                if let Some(t) = self.tabs.get_mut(self.cur) {
                    t.read = !t.read;
                }
            }
            C::Props => {
                let Some(p) = note else { return };
                let Some(n) = self.v.notes.get_mut(&p).filter(|n| !n.locked) else { return };
                let mut at = 4;
                if n.meta.body == 0 {
                    n.text.insert_str(0, "---\ntags: []\n---\n");
                    at = 11;
                    self.v.touch(&p);
                }
                self.tabs[self.cur].read = false;
                self.act(ctx, Act::Jump(p, at..at));
            }
            C::Slides => self.slides = note.map(|p| (p, 0)),
            C::Find | C::Replace => {
                if note.is_some() {
                    self.tabs[self.cur].read = false;
                    let q = self.find.take().map(|f| f.q).filter(|_| self.sel_text.is_empty()).unwrap_or(self.sel_text.lines().next().unwrap_or("").into());
                    self.find = Some(FindBar { q, r: String::new(), replace: c == C::Replace, focus: true });
                }
            }
            C::Rename => {
                if let Some(p) = self.view().path().map(String::from) {
                    self.act(ctx, Act::Rename(p));
                }
            }
            C::Delete => {
                if let Some(p) = self.view().path().map(String::from) {
                    self.act(ctx, Act::Delete(p));
                }
            }
            C::Mark => {
                if let Some(p) = self.view().path().map(String::from) {
                    self.act(ctx, Act::Mark(p));
                }
            }
            C::Versions => {
                if let Some(p) = note {
                    self.act(ctx, Act::Versions(p));
                }
            }
            C::Side => {
                self.run(ctx, C::Layout(0));
                self.split = match self.split {
                    Some(_) => None,
                    None => self.tabs.iter().enumerate().filter(|(i, _)| *i != self.cur).min_by_key(|(i, _)| i.abs_diff(self.cur)).map(|(_, t)| t.id),
                };
                if self.split.is_none() && self.tabs.len() == 1 {
                    self.toast("Öffne erst eine zweite Notiz in einem Tab.", false);
                }
            }
            C::Back => self.travel(true),
            C::Forward => self.travel(false),
            C::CloseTab => self.close(self.cur),
            C::Reopen => {
                if let Some(w) = self.closed.pop() {
                    self.show(w, Where::Tab);
                }
            }
            C::NextTab | C::PrevTab => {
                let n = self.tabs.len().max(1);
                self.cur = (self.cur + if c == C::NextTab { 1 } else { n - 1 }) % n;
            }
            C::Save => self.save_all(),
            C::Left => self.show_left[self.cfg.layout] ^= true,
            C::Right => self.show_right ^= true,
            C::Theme if self.cfg.layout == 8 => self.toast("Der Kosmos ist immer dunkel.", false),
            C::Theme => {
                self.cfg.dark ^= true;
                self.restyle(ctx);
            }
            C::Settings => self.dialog = Some(Dialog::Settings),
            C::OpenVault => {
                if let Some(d) = rfd::FileDialog::new().set_title("Ordner mit Notizen wählen").pick_folder() {
                    self.load(d);
                }
            }
            C::Reveal => ctx.open_url(egui::OpenUrl::new_tab(format!("file:///{}", self.v.root.display().to_string().replace('\\', "/")))),
            C::Bold => ed(self, Cmd::Wrap("**")),
            C::Italic => ed(self, Cmd::Wrap("*")),
            C::Strike => ed(self, Cmd::Wrap("~~")),
            C::Mark2 => ed(self, Cmd::Wrap("==")),
            C::Code => ed(self, Cmd::Wrap("`")),
            C::Comment => ed(self, Cmd::Wrap("%%")),
            C::Link => ed(self, Cmd::Link),
            C::Check => ed(self, Cmd::Check),
            C::Bullet => ed(self, Cmd::Bullet),
            C::Number => ed(self, Cmd::Number),
            C::Quote => ed(self, Cmd::Quote),
            C::Head(n) => ed(self, Cmd::Head(n)),
            C::Callout => ed(self, Cmd::Callout),
            C::CodeBlock => ed(self, Cmd::Insert("```\n\n```\n".into())),
            C::Table => ed(self, Cmd::Insert("| Spalte 1 | Spalte 2 |\n|---|---|\n|  |  |\n".into())),
            C::Rule => ed(self, Cmd::Insert("\n---\n".into())),
            C::LineUp => ed(self, Cmd::Up),
            C::LineDown => ed(self, Cmd::Down),
            C::LineDelete => ed(self, Cmd::DeleteLine),
        }
    }

    pub fn restyle(&mut self, ctx: &egui::Context) {
        self.pal = self.cfg.palette();
        self.pal.apply(ctx);
        self.cfg_dirty = true;
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() || self.slides.is_some() {
            return;
        }
        if matches!(self.view(), View::Canvas(_)) && self.pick.is_none() {
            let p = self.view().path().unwrap().to_string();
            if !ctx.memory(|m| m.focused().is_some()) {
                if let Some(c) = self.canvases.get_mut(&p) {
                    if hit(ctx, CS, Key::Z) || hit(ctx, CT, Key::Y) {
                        c.step(false);
                    } else if hit(ctx, CT, Key::Z) {
                        c.step(true);
                    }
                }
            }
        }
        for (c, _, k) in COMMANDS {
            if let Some((m, k)) = k {
                if hit(ctx, *m, *k) {
                    let same = matches!((&self.pick, c), (Some(Pick { mode: PickMode::Notes, .. }), C::Switcher) | (Some(Pick { mode: PickMode::Commands, .. }), C::Palette));
                    self.pick = None;
                    if !same {
                        self.run(ctx, *c);
                    }
                }
            }
        }
        if hit(ctx, CT, Key::T) {
            self.show(View::Empty, Where::Tab);
            self.run(ctx, C::Switcher);
        }
        for (i, k) in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8].into_iter().enumerate() {
            if hit(ctx, CT, k) && i < self.tabs.len() {
                self.cur = i;
            }
        }
        if hit(ctx, CT, Key::Num9) {
            self.cur = self.tabs.len().saturating_sub(1);
        }
    }

    /// Dateien aus dem Explorer: in den Vault kopieren und einfügen
    fn drops(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| Some(f.path().to_path_buf())).collect());
        for f in files {
            let Some(n) = f.file_name().and_then(|n| n.to_str()).and_then(vault::clean).filter(|_| f.is_file()) else { continue };
            let (stem, e) = n.rsplit_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((n.clone(), String::new()));
            let p = self.v.free("", &stem, &e);
            if let Err(e) = std::fs::copy(&f, self.v.abs(&p)) {
                self.toast(format!("Kopieren ging nicht: {e}"), true);
                continue;
            }
            self.v.scan();
            match self.view().clone() {
                View::Canvas(c) => self.canvases.get_mut(&c).into_iter().for_each(|c| c.add_file(&p, None)),
                View::Note(n) if !self.tabs[self.cur].read => {
                    let l = format!("{}[[{}]]", if vault::is_image(&p) { "!" } else { "" }, self.v.link_text(&p));
                    let mut t = std::mem::take(&mut self.v.notes.get_mut(&n).unwrap().text);
                    self.ed(&n).cmd(ctx, &mut t, Cmd::Insert(l));
                    self.v.notes.get_mut(&n).unwrap().text = t;
                    self.v.touch(&n);
                }
                _ => self.act(ctx, Act::Open(p, Where::Tab)),
            }
        }
    }

    fn upkeep(&mut self, ctx: &egui::Context) {
        if self.v.stale.is_some_and(|t| t.elapsed() > Duration::from_millis(400)) {
            self.v.relink();
        }
        let now = Instant::now();
        for p in self.v.dirty() {
            if self.v.notes[&p].dirty.is_some_and(|t| now.saturating_duration_since(t) >= vault::SAVE_DELAY && t <= now) {
                self.save(&p);
            }
        }
        let due: Vec<String> = self.canvases.iter().filter(|c| c.1.dirty.is_some_and(|t| t.elapsed() >= vault::SAVE_DELAY)).map(|c| c.0.clone()).collect();
        for p in due {
            let r = self.canvases.get_mut(&p).unwrap().save(&self.v);
            self.report(r);
        }
        if ctx.input(|i| i.raw.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false)))) {
            self.save_all();
        }
        if self.last_scan.elapsed() > Duration::from_secs(3) {
            let focus = ctx.input(|i| i.focused);
            // das Dashboard bleibt auch neben anderen Fenstern aktuell
            if (focus || self.cfg.layout == 8) && self.v.scan() {
                let gone: Vec<String> = self.tabs.iter().filter_map(|t| t.view.path()).filter(|p| !self.v.exists(p)).map(String::from).collect();
                if !gone.is_empty() {
                    self.repath(&|p| (!gone.iter().any(|g| g == p)).then(|| p.into()));
                }
            }
            if self.cfg.layout == 8 {
                self.cos.data.refresh();
            }
            self.last_scan = Instant::now();
            if self.cfg_dirty {
                self.write_cfg();
            }
        }
        self.toasts.retain(|t| t.1.elapsed() < Duration::from_secs(if t.2 { 9 } else { 4 }));
        ctx.request_repaint_after(Duration::from_millis(if self.v.stale.is_some() || !self.toasts.is_empty() { 200 } else { 1000 }));
    }
}

impl eframe::App for App {
    /// Läuft auch, wenn das Fenster minimiert ist
    fn logic(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        while let Some((a, back)) = self.inbox.as_ref().and_then(|i| i.try_recv().ok()) {
            let _ = back.send(self.receive(ctx, a));
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _f: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);
        self.drops(&ctx);
        self.frame_ui(ui);
        self.upkeep(&ctx);
        if let Some(s) = &self.shot {
            self.frame += 1;
            ctx.request_repaint();
            if self.frame == 120 {
                let file = s.file.clone();
                ctx.request_screenshot(move |img| {
                    let px: Vec<u8> = img.pixels().iter().flat_map(|p| p.to_array()).collect();
                    if let Some(d) = file.parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let r = image::save_buffer(&file, &px, img.resolution()[0] as u32, img.resolution()[1] as u32, image::ColorType::Rgba8);
                    if let Err(e) = &r {
                        eprintln!("Bild konnte nicht gespeichert werden: {e}");
                    }
                    std::process::exit(r.is_err() as i32);
                });
            }
            if self.frame > 900 {
                eprintln!("Kein Bild erhalten");
                std::process::exit(2);
            }
        }
    }
    fn on_exit(&mut self) {
        self.save_all();
        self.write_cfg();
    }
}

#[derive(Default)]
struct Args {
    shot: Option<PathBuf>,
    layout: Option<usize>,
    light: bool,
    read: Option<bool>,
    arr: Option<usize>,
    vault: Option<PathBuf>,
    open: Vec<String>,
    size: Option<Vec2>,
    run: Option<C>,
    /// Text für die heutige Tagesnotiz
    note: Option<String>,
    /// nur das kleine Feld für die Schnellnotiz
    quick: bool,
    /// Änderung von Claude als JSON
    op: Option<Value>,
    /// Notiz im Kosmos zeigen
    show: Option<String>,
    /// Verbindung für Claude statt Fenster
    mcp: bool,
    /// wartet unsichtbar auf Strg+Alt+N
    helper: bool,
    /// Handy einrichten: Prüfwert nennen (auf Wunsch mit neuem Schlüssel), Adresse merken
    phone: Option<bool>,
    base: Option<String>,
    /// Start mit Windows: großes Fenster und Helfer
    login: bool,
    /// anderer Ort für Einstellungen (nur für Tests)
    home: Option<PathBuf>,
}

fn args(it: &[String]) -> Args {
    let mut a = Args::default();
    let mut it = it.iter().cloned();
    while let Some(x) = it.next() {
        match x.as_str() {
            "--screenshot" => a.shot = it.next().map(PathBuf::from),
            "--layout" => a.layout = it.next().and_then(|x| x.parse::<usize>().ok()).map(|x| x.saturating_sub(1)),
            "--light" => a.light = true,
            "--read" => a.read = Some(true),
            "--arr" => a.arr = it.next().and_then(|x| x.parse::<usize>().ok()).map(|x| x.saturating_sub(1)),
            "--vault" => a.vault = it.next().map(|p| PathBuf::from(p.replace('/', "\\"))).filter(|p| p.is_dir()),
            "--new" => a.run = Some(C::NewNote),
            "--today" => a.run = Some(C::Daily),
            "--search" => a.run = Some(C::SearchAll),
            "--note" => a.note = it.next(),
            "--quick" => a.quick = true,
            "--op" => a.op = it.next().and_then(|j| serde_json::from_str(&j).ok()),
            "--show" => a.show = it.next(),
            "--mcp" => a.mcp = true,
            "--helfer" => a.helper = true,
            "--handy-pruefwert" | "--sync-hash" => a.phone = Some(a.phone.unwrap_or(false)),
            "--handy-neu" | "--sync-reset" => a.phone = Some(true),
            "--handy-adresse" | "--sync-url" => a.base = it.next(),
            "--login" => a.login = true,
            "--open" => a.open.extend(it.next()),
            "--size" => a.size = it.next().and_then(|s| s.split_once('x').and_then(|(w, h)| Some(vec2(w.parse().ok()?, h.parse().ok()?)))),
            _ => {}
        }
    }
    a
}

/// Symbol im Fenstertitel; dasselbe Bild steckt über build.rs in der EXE
fn icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/basalt.png")).expect("assets/basalt.png ist ein gültiges PNG")
}

/// Bevorzugt native Backends (Vulkan/DX12/Metal) und überspringt OpenGL (WGL/atio6axx.dll),
/// weil der AMD-OpenGL-Treiber auf Hybrid-Systemen beim Start abstürzen kann. `WGPU_BACKEND` bleibt wirksam.
pub(crate) fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu::Backends;
    let mut cfg = WgpuConfiguration::default();
    if let WgpuSetup::CreateNew(WgpuSetupCreateNew { instance_descriptor, .. }) = &mut cfg.wgpu_setup {
        instance_descriptor.backends = Backends::from_env().unwrap_or(Backends::PRIMARY);
    }
    cfg
}

fn main() -> eframe::Result {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let a = args(&raw);
    if a.mcp {
        mcp::run();
        return Ok(());
    }
    if a.helper {
        win::helper(&config_home());
        return Ok(());
    }
    if a.phone.is_some() || a.base.is_some() {
        let r = match &a.base {
            Some(b) => sync::set_base(&config_home(), b).map(|_| "Gespeichert.".into()),
            None => sync::token_hash(&config_home(), a.phone == Some(true)),
        };
        // ohne angeschlossene Ausgabe geht die Antwort ins Leere
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), "{}", r.as_ref().unwrap_or_else(|e| e));
        std::process::exit(r.is_err() as i32);
    }
    if a.quick {
        return quick::run();
    }
    if a.login {
        win::spawn("--helfer");
    }
    let line = win::line_name(&config_home(), "app");
    let pipe = if a.shot.is_some() { None } else { win::claim(&line) };
    if a.shot.is_none() && pipe.is_none() && win::send(&line, &raw).is_some_and(|e| e.is_empty()) {
        return Ok(());
    }
    let mut vp = egui::ViewportBuilder::default().with_title("Basalt").with_inner_size(a.size.unwrap_or(vec2(1440.0, 900.0))).with_min_inner_size([760.0, 480.0]).with_icon(icon());
    if a.login {
        vp = vp.with_maximized(true);
    }
    if a.shot.is_some() {
        vp = vp.with_active(false);
        if cfg!(windows) {
            vp = vp.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    eframe::run_native("Basalt", eframe::NativeOptions { viewport: vp, wgpu_options: wgpu_options(), ..Default::default() }, Box::new(|cc| {
        let mut app = App::new(cc, a);
        // der Tag beginnt auf der Heute-Seite
        app.cos.page = cosmos::Page::Today;
        app.today.focus = true;
        if let Some(p) = pipe {
            let (tx, rx) = mpsc::channel();
            let ctx = cc.egui_ctx.clone();
            app.inbox = Some(rx);
            win::serve(p, move |raw| {
                let (back, answer) = mpsc::channel();
                let _ = tx.send((args(&raw), back));
                ctx.request_repaint();
                answer.recv_timeout(Duration::from_secs(5)).unwrap_or("Basalt ist gerade beschäftigt.".into())
            });
        }
        Ok(Box::new(app))
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn quick_note_appends() {
        let dir = std::env::temp_dir().join(format!("basalt-test-schnell-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Vorlagen")).unwrap();
        std::fs::write(dir.join("Vorlagen/Tagesnotiz.md"), "# {{title}}").unwrap();
        let (mut v, cfg) = (Vault::open(dir.clone(), None), Cfg::default());
        let at = |h| chrono::NaiveDate::from_ymd_opt(2026, 3, 7).unwrap().and_hms_opt(h, 5, 0).unwrap();
        let f = dir.join("Tagebuch/2026-03-07.md");
        let log = |v: &mut Vault, t: &str, h| logs::write(v, &cfg, t, None, at(h));
        assert!(log(&mut v, "  \n ", 8).is_err() && !f.exists());
        log(&mut v, "Öl\nkaufen ", 9).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "# 2026-03-07\n\n## 📓 Log\n- 09:05 Öl kaufen\n");
        // ein anderes Programm schreibt dazwischen: beides bleibt, keine Konfliktdatei
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(&f, "von Obsidian").unwrap();
        assert_eq!(log(&mut v, "zwei", 10), Ok("- 10:05 zwei".into()));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "von Obsidian\n\n## 📓 Log\n- 10:05 zwei\n");
        // Ungespeichertes im Editor geht nicht verloren
        v.notes.get_mut("Tagebuch/2026-03-07.md").unwrap().text += "getippt";
        v.touch("Tagebuch/2026-03-07.md");
        log(&mut v, "drei", 11).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "von Obsidian\n\n## 📓 Log\n- 10:05 zwei\ngetippt\n- 11:05 drei\n");
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn daily_folder_follows_the_collection() {
        let dir = std::env::temp_dir().join(format!("basalt-test-orte-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(".obsidian")).unwrap();
        std::fs::write(dir.join(".obsidian/daily-notes.json"), r#"{"folder":"01 Täglich","template":"99 Vorlagen/Tagesnotiz"}"#).unwrap();
        std::fs::write(dir.join(".obsidian/templates.json"), r#"{"folder":"99 Vorlagen"}"#).unwrap();
        let key = dir.to_string_lossy().to_string();
        let start = || Cfg { daily_dir: "Anderes".into(), ..Default::default() };
        // zum ersten Mal geöffnet: Obsidians Einstellung, auch wenn der Ordner schon als letzter eingetragen ist
        let mut c = start();
        c.places(&json!({"last": key}), &dir);
        assert_eq!((c.daily_dir.as_str(), c.daily_fmt.as_str(), c.daily_tpl.as_str(), c.tpl_dir.as_str()), ("01 Täglich", "YYYY-MM-DD", "99 Vorlagen/Tagesnotiz", "99 Vorlagen"));
        // eigene Wahl in Basalt geht vor
        let mut all = json!({"last": "x"});
        all["vaults"][&key] = json!({"daily_dir": "Meins"});
        c.places(&all, &dir);
        assert_eq!(c.daily_dir, "Meins");
        // anderer Ordner ohne Angaben erbt nichts vom vorigen
        c.places(&all, Path::new("C:\\gibt es nicht"));
        assert_eq!((c.daily_dir.as_str(), c.tpl_dir.as_str()), ("Tagebuch", "Vorlagen"));
        let mut c = start();
        c.places(&json!({"last": "C:\\gibt es nicht"}), Path::new("C:\\gibt es nicht"));
        assert_eq!(c.daily_dir, "Anderes");
        let _ = std::fs::remove_dir_all(dir);
    }
    #[test]
    fn start_options() {
        let a = args(&["--vault", &std::env::temp_dir().to_string_lossy().replace('\\', "/"), "--open", "a b.md", "--today", "--note", "x --new"].map(String::from));
        assert!(a.vault.is_some() && a.open == ["a b.md"] && a.run == Some(C::Daily) && a.note.as_deref() == Some("x --new"));
    }
    #[test]
    fn icon_loads() {
        assert_eq!(icon().width, 256);
    }
    #[test]
    fn wgpu_options_uses_primary_backends() {
        if std::env::var_os("WGPU_BACKEND").is_none() {
            let cfg = wgpu_options();
            if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = cfg.wgpu_setup {
                assert_eq!(setup.instance_descriptor.backends, eframe::wgpu::Backends::PRIMARY);
                assert!(!setup.instance_descriptor.backends.contains(eframe::wgpu::Backends::GL));
            } else {
                panic!("expected WgpuSetup::CreateNew");
            }
        }
    }
    #[test]
    fn dates_and_templates() {
        let d = chrono::NaiveDate::from_ymd_opt(2026, 3, 7).unwrap().and_hms_opt(9, 5, 0).unwrap();
        assert_eq!(moment("YYYY-MM-DD", d), "2026-03-07");
        assert_eq!(moment("dddd, D. MMMM [um] HH:mm", d), "Samstag, 7. März um 09:05");
        assert_eq!(fill_template("# {{title}} {{date}} {{time}} {{date:DD.MM.}}", "X", d), "# X 2026-03-07 09:05 07.03.");
    }
}
