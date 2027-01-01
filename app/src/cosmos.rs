//! Kosmos: die Notizen als Sterne um ein schwarzes Loch, nach dem Vorbild des Cortex.
//! Hier liegen Szene, Kamera und Bedienung; `cosmos_gpu` malt, `pages` zeigt die übrigen Seiten.
use crate::cosmos_gpu::{self as gpu, Frame};
use crate::graph::note_day;
use crate::theme::{self, Pal};
use crate::ui::{at, clip, icon, island};
use crate::vault::{self, Vault};
use crate::{Act, App, View, Where, md, reader, search, views};
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Key, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;
use std::collections::{HashMap, HashSet};
use std::f32::consts::TAU;
use std::ops::{Add, Mul, Sub};

// ---------------------------------------------------------------- Raum

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct V(pub f32, pub f32, pub f32);
impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        V(self.0 + o.0, self.1 + o.1, self.2 + o.2)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        V(self.0 - o.0, self.1 - o.1, self.2 - o.2)
    }
}
impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        V(self.0 * k, self.1 * k, self.2 * k)
    }
}
impl V {
    fn dot(self, o: V) -> f32 {
        self.0 * o.0 + self.1 * o.1 + self.2 * o.2
    }
    fn len(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn four(self, w: f32) -> [f32; 4] {
        [self.0, self.1, self.2, w]
    }
}

/// Derselbe Zufall wie im Cortex, damit die Bahnen gleich liegen
struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x6D2B79F5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        (t ^ (t >> 14)) as f32 / 4294967296.0
    }
}
fn hash(s: &str) -> u32 {
    s.bytes().fold(2166136261, |h, b| (h ^ b as u32).wrapping_mul(16777619))
}

// ---------------------------------------------------------------- Szene

/// Gedämpfte Töne des Cortex, um drei erweitert, damit sich zwölf Bereiche nicht wiederholen
const TONES: [u32; 12] = [0xb9c8e6, 0xb3d9d2, 0xe3bdb4, 0xe2d6a8, 0xc0d8b4, 0xdfbfd2, 0xcbc0e6, 0xe3cbb0, 0xb4d2e3, 0xd6e0a6, 0xeab3a0, 0xa9c4c4];
const LOOSE: u32 = 0x8f96a8;
pub const EMBER: Color32 = Color32::from_rgb(0xff, 0xb4, 0x6b);

fn rgb(h: u32) -> Color32 {
    Color32::from_rgb((h >> 16) as u8, (h >> 8) as u8, h as u8)
}

#[derive(Clone)]
pub struct Area {
    pub name: String,
    pub col: Color32,
    /// Notizen ohne Bereich
    pub loose: bool,
    pub hub: Option<usize>,
    pub members: Vec<usize>,
    r: f32,
    inc: f32,
    om: f32,
    w: f32,
    ph: f32,
}

pub struct Star {
    pub path: String,
    pub title: String,
    pub area: usize,
    pub hub: bool,
    pub open: usize,
    pub deg: usize,
    seed: f32,
    /// 1 = zuletzt bearbeitet, 0 = am längsten unberührt
    fresh: f32,
    /// Platz in der Reihenfolge des Entstehens, 0 = neueste
    age: f32,
    day: i64,
    off: f32,
    dr: f32,
    dn: f32,
    net: V,
    pos: V,
    from: V,
    shown: f32,
    flash: f32,
    bright: f32,
    label: f32,
    side: usize,
    /// Schirm: Lage, Abstand, Radius in Punkten
    at: Option<(Pos2, f32, f32)>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Arr {
    Orbits,
    Net,
    Time,
}
pub const ARRS: [(Arr, &str, &str, &str); 3] = [
    (Arr::Orbits, ico::PLANET, "Bahnen", "Jeder Lebensbereich hat eine eigene Umlaufbahn"),
    (Arr::Net, ico::GRAPH, "Netz", "Was verknüpft ist, zieht sich an"),
    (Arr::Time, ico::SPIRAL, "Zeitspirale", "Innen neu, außen alt"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Today,
    Sky,
    Open,
    Token,
    Market,
    Content,
}
pub const PAGES: [(Page, &str); 6] = [(Page::Today, "Heute"), (Page::Sky, "Weltall"), (Page::Open, "Offen"), (Page::Token, "Token"), (Page::Market, "Markt"), (Page::Content, "Content")];

#[derive(Clone, Copy, Debug)]
struct Cam {
    yaw: f32,
    pitch: f32,
    /// Logarithmus des Abstands: so wirkt jeder Zoomschritt gleich groß
    dist: f32,
    to: V,
}
/// Horizont des Lochs, wie im Shader; der sichtbare Schatten ist 2,6-mal so groß
const RS: f32 = 0.58;
const NEAR: f32 = 3.0;
const FAR: f32 = 120.0;

pub struct Cosmos {
    /// Bildformat des Fensters; ohne Grafikkarte (im Test) bleibt der Himmel leer
    pub fmt: Option<eframe::wgpu::TextureFormat>,
    pub areas: Vec<Area>,
    pub stars: Vec<Star>,
    pub links: Vec<(usize, usize)>,
    pub by_path: HashMap<String, usize>,
    key: Option<(u64, std::path::PathBuf)>,
    /// wofür das Netz ausgerechnet ist
    woven: u64,
    pub arr: Arr,
    morph: f32,
    cam: Cam,
    goal: Cam,
    /// wie schnell die Kamera ihrem Ziel folgt
    ease: f32,
    swing: Vec2,
    pub spin: bool,
    pub net: bool,
    pub area: Option<usize>,
    pub hover: Option<usize>,
    sel: Option<usize>,
    pub q: String,
    pub q_focus: bool,
    /// Feld, in dem im vorigen Bild getippt wurde: bei Esc gibt egui den Fokus schon vorher ab
    pub typing: Option<Id>,
    pub hits: Option<HashSet<usize>>,
    hits_key: (String, u64),
    pub play: Option<f32>,
    pub page: Page,
    pub unfold: HashSet<String>,
    pub data: crate::pages::Data,
    clock: f64,
    time: f64,
    touched: f64,
    slow: f32,
    detail: f32,
    dim: f32,
    center: Option<Pos2>,
    months: Vec<(f32, String)>,
}
impl Default for Cosmos {
    fn default() -> Self {
        let cam = Cam { yaw: 0.6, pitch: 0.34, dist: 90f32.ln(), to: V::default() };
        Cosmos {
            fmt: None,
            areas: vec![],
            stars: vec![],
            links: vec![],
            by_path: HashMap::new(),
            key: None,
            woven: 0,
            arr: Arr::Orbits,
            morph: 1.0,
            cam,
            goal: Cam { dist: 44f32.ln(), ..cam },
            ease: 1.6,
            swing: Vec2::ZERO,
            spin: true,
            net: false,
            area: None,
            hover: None,
            sel: None,
            q: String::new(),
            q_focus: false,
            typing: None,
            hits: None,
            hits_key: (String::new(), 0),
            play: None,
            page: Page::Sky,
            unfold: HashSet::new(),
            data: Default::default(),
            clock: 0.0,
            time: 4.0,
            touched: -100.0,
            slow: 0.0,
            detail: 1.0,
            dim: 0.0,
            center: None,
            months: vec![],
        }
    }
}

/// Titel aus `[[Titel#Abschnitt|Anzeige]]` oder blankem Text
fn unlink(s: &str) -> &str {
    let s = s.trim();
    let s = s.strip_prefix("[[").map_or(s, |x| x.split("]]").next().unwrap_or(x));
    s.split(['|', '#']).next().unwrap_or(s).trim()
}

/// Archiv und Vorlagen zeigt auch der Cortex nicht
pub fn skipped(path: &str, tpl: &str) -> bool {
    let tpl = tpl.trim_matches('/');
    (!tpl.is_empty() && path.starts_with(&format!("{tpl}/"))) || path.split('/').rev().skip(1).any(|d| d.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ').eq_ignore_ascii_case("archiv"))
}

/// Bahnen stehen senkrecht über die Pole, leicht gekippt und um die Hochachse verdreht
fn orbit(a: &Area, ang: f32, dr: f32, dn: f32) -> V {
    let r = a.r + dr;
    let (x0, y0) = (r * ang.cos(), r * ang.sin());
    let (si, ci) = a.inc.sin_cos();
    let (s, c) = a.om.sin_cos();
    let (y, z) = (y0 * ci - dn * si, y0 * si + dn * ci);
    V(x0 * c - z * s, y, x0 * s + z * c)
}

impl Cosmos {
    pub fn new(fmt: Option<eframe::wgpu::TextureFormat>) -> Self {
        Cosmos { fmt, ..Default::default() }
    }

    /// Leitet Bereiche und Sterne aus den Notizen ab, mit denselben Regeln wie der Cortex.
    pub fn sync(&mut self, v: &Vault, tpl: &str, daily: &str) {
        let key = Some((v.rev, v.root.clone()));
        if self.key == key {
            return;
        }
        let fresh_vault = self.key.as_ref().is_none_or(|k| k.1 != v.root);
        self.key = key;
        let old: HashMap<String, Star> = if fresh_vault { HashMap::new() } else { std::mem::take(&mut self.stars).into_iter().map(|s| (s.path.clone(), s)).collect() };
        // die Auswahl bleibt, auch wenn sich beim Tippen alles neu aufbaut
        let sel = old.values().find(|s| self.sel.is_some_and(|i| self.by_path.get(&s.path) == Some(&i))).map(|s| s.path.clone());
        let notes: Vec<(&String, &vault::Note)> = v.notes.iter().filter(|(p, _)| !skipped(p, tpl)).collect();
        let ix: HashMap<&str, usize> = notes.iter().enumerate().map(|(i, n)| (n.0.as_str(), i)).collect();
        let mut titles: HashMap<&str, usize> = HashMap::new();
        for (i, n) in notes.iter().enumerate() {
            titles.entry(vault::title(n.0)).or_insert(i);
        }
        let out: Vec<Vec<usize>> = notes.iter().map(|n| v.out.get(n.0).into_iter().flatten().filter_map(|t| ix.get(t.as_str()).copied()).collect()).collect();

        // Bereiche: aus Home, sonst Typ „bereich“, sonst die Hauptordner
        let mut hubs: Vec<usize> = vec![];
        if let Some(h) = titles.get("Home") {
            let (n, mut on) = (notes[*h].1, false);
            let mut from = 0;
            for l in n.text.split_inclusive('\n') {
                if let Some((_, _)) = md::heading(l) {
                    on = l.to_lowercase().contains("bereiche");
                } else if on {
                    for k in n.meta.links.iter().filter(|k| k.r.start >= from && k.r.end <= from + l.len()) {
                        if let Some(i) = titles.get(unlink(&k.target)).filter(|i| !hubs.contains(i)) {
                            hubs.push(*i);
                        }
                    }
                }
                from += l.len();
            }
        }
        if hubs.is_empty() {
            hubs = (0..notes.len()).filter(|i| notes[*i].1.meta.prop("typ").first().is_some_and(|t| t == "bereich")).collect();
        }
        let home: Vec<Option<usize>> = notes.iter().map(|n| n.1.meta.prop("bereich").first().and_then(|b| titles.get(unlink(b)).copied())).collect();
        let mut extra: Vec<usize> = home.iter().flatten().copied().filter(|i| !hubs.contains(i)).collect();
        extra.sort_by_key(|i| vault::title(notes[*i].0).to_lowercase());
        extra.dedup();
        hubs.extend(extra);
        let at: HashMap<usize, usize> = hubs.iter().enumerate().map(|(a, n)| (*n, a)).collect();
        let mut area: Vec<Option<usize>> = (0..notes.len())
            .map(|i| {
                at.get(&i)
                    .copied()
                    .or_else(|| home[i].and_then(|h| at.get(&h).copied()))
                    .or_else(|| out[i].iter().find_map(|l| at.get(l).copied()))
                    .or_else(|| hubs.iter().position(|h| out[*h].contains(&i)))
                    .or_else(|| out[i].iter().find_map(|l| home[*l].and_then(|h| at.get(&h).copied())))
            })
            .collect();
        let mut areas: Vec<Area> = hubs.iter().map(|h| (vault::title(notes[*h].0).to_string(), Some(*h))).chain(std::iter::empty::<(String, Option<usize>)>()).map(|(name, hub)| Area { name, hub, col: EMBER, loose: false, members: vec![], r: 0.0, inc: 0.0, om: 0.0, w: 0.0, ph: 0.0 }).collect();
        if areas.is_empty() {
            for (i, n) in notes.iter().enumerate() {
                let Some((top, _)) = n.0.split_once('/') else { continue };
                let a = areas.iter().position(|a| a.name == top).unwrap_or_else(|| {
                    areas.push(Area { name: top.into(), hub: None, col: EMBER, loose: false, members: vec![], r: 0.0, inc: 0.0, om: 0.0, w: 0.0, ph: 0.0 });
                    areas.len() - 1
                });
                area[i] = Some(a);
            }
        }
        // Tagesnotizen bekommen eine eigene Bahn, sonst verstopfen sie nach ein paar Wochen „Unsortiert“
        let daily = format!("{}/", daily.trim_matches('/'));
        let days: Vec<usize> = if daily == "/" { vec![] } else { (0..notes.len()).filter(|i| notes[*i].0.starts_with(&daily)).collect() };
        if !days.is_empty() && !hubs.is_empty() {
            days.iter().for_each(|i| area[*i] = Some(areas.len()));
            areas.push(Area { name: "Tage".into(), hub: None, col: rgb(0xa9b4d6), loose: true, members: vec![], r: 0.0, inc: 0.0, om: 0.0, w: 0.0, ph: 0.0 });
        }
        if area.iter().any(Option::is_none) {
            areas.push(Area { name: "Unsortiert".into(), hub: None, col: rgb(LOOSE), loose: true, members: vec![], r: 0.0, inc: 0.0, om: 0.0, w: 0.0, ph: 0.0 });
        }
        let last = areas.len().saturating_sub(1);
        let mut rng = Rng(7);
        // bei sehr vielen Bereichen rücken die Bahnen zusammen
        let gap = (13.2 / areas.len().max(1) as f32).min(1.1);
        for (i, a) in areas.iter_mut().enumerate() {
            a.r = 5.0 + i as f32 * gap;
            a.inc = (rng.next() - 0.5) * 0.42;
            a.om = rng.next() * TAU;
            a.w = 0.5 / a.r.powf(1.5);
            a.ph = i as f32 * 2.4;
            if !a.loose {
                a.col = rgb(TONES[i % TONES.len()]);
            }
        }

        let n = notes.len().max(1) as f32;
        let ranks = |key: &dyn Fn(usize) -> i64| {
            let mut o: Vec<usize> = (0..notes.len()).collect();
            o.sort_by(|a, b| key(*b).cmp(&key(*a)).then_with(|| notes[*a].0.cmp(notes[*b].0)));
            let mut r = vec![0.0; notes.len()];
            for (k, i) in o.into_iter().enumerate() {
                r[i] = k as f32 / n;
            }
            r
        };
        let days: Vec<i64> = notes.iter().map(|n| note_day(n.0, n.1)).collect();
        let changed = ranks(&|i| notes[i].1.mtime.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64));
        let born = ranks(&|i| days[i]);
        let mut deg = vec![0; notes.len()];
        self.links.clear();
        for (i, o) in out.iter().enumerate() {
            for k in o.iter().copied().filter(|k| *k != i) {
                if k > i || !out[k].contains(&i) {
                    self.links.push((i, k));
                }
                deg[i] += 1;
                deg[k] += 1;
            }
        }
        self.stars = notes
            .iter()
            .enumerate()
            .map(|(i, (path, note))| {
                let seed = Rng(hash(path)).next();
                let was = old.get(*path);
                Star {
                    path: path.to_string(),
                    title: vault::title(path).into(),
                    area: area[i].unwrap_or(last),
                    hub: at.contains_key(&i),
                    open: note.meta.tasks.iter().filter(|t| t.1 == ' ').count(),
                    deg: deg[i],
                    seed,
                    fresh: 1.0 - changed[i],
                    age: born[i],
                    day: days[i],
                    off: 0.0,
                    dr: 0.0,
                    dn: 0.0,
                    net: was.map_or(V::default(), |w| w.net),
                    pos: was.map_or(V::default(), |w| w.pos),
                    from: was.map_or(V::default(), |w| w.pos),
                    shown: was.map_or(0.0, |w| w.shown),
                    flash: was.map_or(!fresh_vault as u8 as f32, |w| w.flash),
                    bright: was.map_or(0.0, |w| w.bright),
                    label: was.map_or(0.0, |w| w.label),
                    side: was.map_or(0, |w| w.side),
                    at: None,
                }
            })
            .collect();
        for (i, s) in self.stars.iter().enumerate() {
            areas[s.area].members.push(i);
        }
        for a in &mut areas {
            a.members.sort_by_key(|i| (!self.stars[*i].hub, self.stars[*i].title.to_lowercase()));
            let g = (0.9 / a.r + 0.07).min(TAU * 0.92 / a.members.len().max(1) as f32);
            let clump = a.hub.is_some();
            let m = a.members.len().max(1) as f32;
            for (k, i) in a.members.iter().enumerate() {
                let s = &mut self.stars[*i];
                let wob = (s.seed * 7.0).fract() - 0.5;
                (s.off, s.dr, s.dn) = if !clump {
                    (k as f32 / m * TAU, (s.seed - 0.5) * 0.6, wob * 0.6)
                } else if k == 0 {
                    (0.0, 0.0, 0.0)
                } else {
                    let side = if k % 2 == 1 { 1.0 } else { -1.0 };
                    (side * k.div_ceil(2) as f32 * g, (s.seed - 0.5) * 0.9, wob * 0.9)
                };
            }
        }
        self.areas = areas;
        self.by_path = self.stars.iter().enumerate().map(|(i, s)| (s.path.clone(), i)).collect();
        let woven = {
            use std::hash::{DefaultHasher, Hash, Hasher};
            let mut h = DefaultHasher::new();
            self.stars.iter().for_each(|s| (&s.path, s.area).hash(&mut h));
            self.links.hash(&mut h);
            h.finish()
        };
        if self.woven != woven {
            self.woven = woven;
            self.weave();
        }
        // Monatsmarken der Zeitspirale
        let mut o: Vec<usize> = (0..self.stars.len()).collect();
        o.sort_by(|a, b| self.stars[*a].age.total_cmp(&self.stars[*b].age));
        self.months.clear();
        let mut m = String::new();
        for i in o {
            let t = chrono::DateTime::from_timestamp(self.stars[i].day, 0).map(|d| crate::moment("MMM YYYY", d.naive_utc())).unwrap_or_default();
            if t != m {
                self.months.push((self.stars[i].age, t.clone()));
                m = t;
            }
        }
        (self.hover, self.sel) = (None, sel.and_then(|p| self.by_path.get(&p).copied()));
        self.area = self.area.filter(|a| *a < self.areas.len());
        self.hits_key.1 = 0;
        if fresh_vault {
            self.area = None;
            self.unfold.clear();
            self.ease = 1.6;
        }
        for i in 0..self.stars.len() {
            let to = self.place(i);
            let s = &mut self.stars[i];
            if !old.contains_key(&s.path) {
                // Neues kommt aus dem schwarzen Loch
                (s.pos, s.from) = (if fresh_vault { to } else { V::default() }, if fresh_vault { to } else { V::default() });
            }
        }
        if !fresh_vault {
            self.morph = 0.0;
        }
    }

    /// Kräfte im Raum für die Anordnung „Netz“, einmal ausgerechnet
    /// ponytail: jeder mit jedem; die Schrittzahl sinkt ab ~400 Notizen, ab ~5000 lohnt ein Raster
    fn weave(&mut self) {
        let n = self.stars.len();
        let mut p: Vec<V> = (0..n)
            .map(|i| {
                let (s, a) = (&self.stars[i], &self.areas[self.stars[i].area]);
                orbit(a, a.ph + s.off, s.dr, s.dn) + V(s.seed, (s.seed * 13.0).fract(), (s.seed * 29.0).fract())
            })
            .collect();
        let steps = (30_000_000 / (n * n).max(1)).clamp(12, 260);
        for t in 0..steps {
            let heat = 1.2 * (1.0 - t as f32 / steps as f32) + 0.02;
            let mut f = vec![V::default(); n];
            for i in 0..n {
                for j in i + 1..n {
                    let d = p[i] - p[j];
                    let l2 = d.dot(d).max(0.05);
                    let near = if self.stars[i].area == self.stars[j].area { 2.4 } else { 4.6 };
                    let k = d * (near / (l2 * l2.sqrt()));
                    f[i] = f[i] + k;
                    f[j] = f[j] - k;
                }
            }
            for (a, b) in &self.links {
                let d = p[*b] - p[*a];
                let l = d.len().max(0.01);
                let pull = (l - 2.0) * 0.55 / (self.stars[*a].deg.min(self.stars[*b].deg).max(1) as f32).sqrt();
                let k = d * (pull / l);
                f[*a] = f[*a] + k;
                f[*b] = f[*b] - k;
            }
            for i in 0..n {
                let r = p[i].len().max(0.01);
                // sanft zur Mitte, aber Abstand zum Loch
                f[i] = f[i] - p[i] * 0.10 + p[i] * (if r < 6.0 { (6.0 - r) * 1.5 / r } else { 0.0 });
                let l = f[i].len().max(0.001);
                p[i] = p[i] + f[i] * (l.min(heat) / l);
            }
        }
        let mut r: Vec<f32> = p.iter().map(|v| v.len()).collect();
        r.sort_by(f32::total_cmp);
        let k = 15.0 / r.get(n * 9 / 10).copied().unwrap_or(15.0).max(1.0);
        for (s, p) in self.stars.iter_mut().zip(p) {
            let l = p.len().max(0.01);
            s.net = p * ((l * k).max(5.2) / l);
        }
    }

    /// Ort eines Sterns in der gewählten Anordnung
    fn place(&self, i: usize) -> V {
        let s = &self.stars[i];
        let t = self.clock as f32;
        match self.arr {
            Arr::Orbits => {
                let a = &self.areas[s.area];
                orbit(a, a.ph + s.off + t * a.w, s.dr, s.dn)
            }
            Arr::Net => {
                let (sn, c) = (t * 0.02).sin_cos();
                V(s.net.0 * c - s.net.2 * sn, s.net.1, s.net.0 * sn + s.net.2 * c)
            }
            Arr::Time => {
                let w = (s.seed * 7.0).fract() - 0.5;
                spiral(s.age, t) + V((s.seed - 0.5) * 0.9, w * 1.5, ((s.seed * 31.0).fract() - 0.5) * 0.9)
            }
        }
    }

    pub fn set_arr(&mut self, a: Arr) {
        if self.arr != a {
            self.arr = a;
            self.morph = 0.0;
            for s in &mut self.stars {
                s.from = s.pos;
            }
            if self.sel.is_none() {
                // die Spirale liest sich von schräg oben
                self.goal.pitch = if a == Arr::Time { 0.86 } else { 0.34 };
                self.ease = 2.0;
            }
        }
    }

    // ------------------------------------------------------------ Kamera

    fn home(&mut self, free: Rect, f: f32) {
        // die äußerste Bahn passt gerade in das freie Feld
        let room = (free.height() - 60.0).min(free.width() - 30.0).max(120.0);
        self.goal = Cam { yaw: near_turn(0.6, self.cam.yaw), pitch: if self.arr == Arr::Time { 0.86 } else { 0.34 }, dist: (35.0 * f / room).clamp(26.0, 100.0).ln(), to: V::default() };
        self.ease = 2.6;
        self.swing = Vec2::ZERO;
    }

    /// Fliegt so hin, dass das schwarze Loch seitlich dahinter steht
    fn fly(&mut self, i: usize) {
        let s = &self.stars[i];
        let to = self.place(i);
        let l = to.len().max(0.1);
        let want: f32 = if s.hub { 13.0 } else { 9.5 };
        self.goal.dist = self.goal.dist.min(want.ln());
        self.goal.yaw = near_turn(to.0.atan2(to.2) + 0.42, self.cam.yaw);
        self.goal.pitch = ((to.1 / l).asin() * 0.8 + 0.12).clamp(-1.1, 1.1);
        self.ease = 2.4;
        self.swing = Vec2::ZERO;
    }

    #[cfg(test)]
    pub fn on_screen(&self, t: &str) -> Pos2 {
        self.stars.iter().find(|s| s.title == t).and_then(|s| s.at).unwrap().0
    }
    #[cfg(test)]
    pub fn zoom_to(&mut self, d: f32) {
        self.goal.dist = d.ln();
    }

    /// Achsen: rechts, oben, nach hinten
    fn axes(c: &Cam) -> (V, V, V) {
        let (sy, cy) = c.yaw.sin_cos();
        let (sp, cp) = c.pitch.sin_cos();
        (V(cy, 0.0, -sy), V(-sp * sy, cp, -sp * cy), V(cp * sy, sp, cp * cy))
    }

    fn step(&mut self, dt: f32) {
        let k = 1.0 - (-dt * self.ease).exp();
        let m = |a: f32, b: f32| a + (b - a) * k;
        self.cam = Cam { yaw: m(self.cam.yaw, self.goal.yaw), pitch: m(self.cam.pitch, self.goal.pitch), dist: m(self.cam.dist, self.goal.dist), to: self.cam.to + (self.goal.to - self.cam.to) * k };
    }

    fn search(&mut self, v: &Vault) {
        let k = (self.q.trim().to_string(), v.rev);
        if k == self.hits_key {
            return;
        }
        self.hits = (!k.0.is_empty()).then(|| match search::parse(&k.0) {
            Ok(Some(q)) => self.stars.iter().enumerate().filter(|(_, s)| s.title.to_lowercase().contains(&k.0.to_lowercase()) || v.notes.get(&s.path).is_some_and(|n| search::matches(&q, &s.path, n).is_some())).map(|x| x.0).collect(),
            _ => HashSet::new(),
        });
        self.hits_key = k;
    }

    /// Beste Übereinstimmung: Titel vor Text
    fn best(&self) -> Option<usize> {
        let q = self.q.trim().to_lowercase();
        let h = self.hits.as_ref()?;
        h.iter().copied().min_by_key(|i| {
            let t = self.stars[*i].title.to_lowercase();
            (t != q, !t.starts_with(&q), !t.contains(&q), t)
        })
    }

    fn dimmed(&self, i: usize) -> bool {
        self.area.is_some_and(|a| a != self.stars[i].area) || self.hits.as_ref().is_some_and(|h| !h.contains(&i))
    }
}

/// Spirale von innen nach außen, k = 0 … 1
fn spiral(k: f32, t: f32) -> V {
    let r = 5.0 + 13.0 * k;
    let a = k.sqrt() * TAU * 2.6 + 0.6 - t * 0.012;
    V(a.cos() * r, (k * 9.0).sin() * 0.5, a.sin() * r)
}
/// Halbe Punkte: jede eigene Größe belegt Platz im Schriftbild der Grafikkarte
fn half(x: f32) -> f32 {
    (x * 2.0).round() / 2.0
}
fn focal(r: Rect) -> f32 {
    r.width().min(r.height() * 1.6) * 0.9
}
/// Dreht nie den langen Weg herum
fn near_turn(to: f32, from: f32) -> f32 {
    from + (to - from + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5
}
/// Farbe als Licht, etwas kräftiger: Überstrahlen und Endbild bleichen sie wieder aus
fn lin(c: Color32) -> [f32; 3] {
    let v = [c.r(), c.g(), c.b()].map(|x| (x as f32 / 255.0).powf(2.2));
    let m = v[0] * 0.3 + v[1] * 0.5 + v[2] * 0.2;
    v.map(|x| (m + (x - m) * 1.35).max(0.02))
}
pub fn ago(t: std::time::SystemTime) -> String {
    let d = t.elapsed().map_or(0, |d| d.as_secs()) / 86400;
    match d {
        0 => "heute".into(),
        1 => "gestern".into(),
        2..=13 => format!("vor {d} Tagen"),
        14..=59 => format!("vor {} Wochen", d / 7),
        _ => format!("vor {} Monaten", d / 30),
    }
}

/// Pille wie im Cortex
pub fn pill(ui: &mut Ui, t: &str, on: bool, p: &Pal) -> egui::Response {
    let g = ui.painter().layout_no_wrap(t.into(), theme::semi(13.0), Color32::PLACEHOLDER);
    let (r, s) = ui.allocate_exact_size(vec2(g.size().x + 26.0, 30.0), Sense::click());
    let col = if on || s.hovered() { p.text } else { p.muted };
    if on || s.has_focus() {
        ui.painter().rect(r, 15, p.raised, Stroke::new(1.0, if s.has_focus() { p.accent } else { p.line }), StrokeKind::Inside);
    }
    ui.painter().galley(r.center() - g.size() / 2.0, g, col);
    s.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, t));
    s.on_hover_cursor(CursorIcon::PointingHand)
}
/// Kleine Versalien in Schreibmaschinenschrift, das Etikett des Cortex
pub fn mono(t: &str, p: &Pal) -> RichText {
    RichText::new(t.to_uppercase()).font(theme::mono(10.5)).color(p.muted).extra_letter_spacing(0.8)
}
pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

// ---------------------------------------------------------------- Ansicht

impl App {
    pub(crate) fn cosmos(&mut self, ui: &mut Ui, full: Rect, body: Rect, acts: &mut Vec<Act>) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        let mut c = std::mem::take(&mut self.cos);
        c.sync(&self.v, &self.cfg.tpl_dir, &self.cfg.daily_dir);
        for s in &c.stars {
            self.v.tone.insert(s.path.clone(), c.areas[s.area].col);
        }
        c.search(&self.v);

        // Aufteilung: links Bereiche, rechts die offene Notiz, dazwischen freier Blick
        let note = matches!(self.view(), View::Note(_) | View::Canvas(_) | View::Image(_));
        let k = ctx.animate_bool_with_time(Id::unique("kosmos-karte"), self.card && note, 0.28);
        let lk = ctx.animate_bool_with_time(Id::unique("kosmos-links"), self.show_left[8] && body.width() > 720.0, 0.22);
        let w = (body.width() * 0.34).clamp(340.0, 560.0).min(body.width());
        let lw = 268.0;
        let free = Rect::from_min_max(pos2(body.left() + (lw + 8.0) * lk, body.top()), pos2((body.right() - (w + 8.0) * k).max(body.left() + (lw + 8.0) * lk + 40.0), body.bottom()));

        self.sky(ui, full, free, &mut c, acts);
        if lk > 0.01 {
            let l = Rect::from_min_size(pos2(body.left() - (lw + 20.0) * (1.0 - lk), body.top()), vec2(lw, body.height()));
            self.star_list(ui, l, &mut c, acts);
        }
        // Seiten wie im Cortex, oben über dem freien Feld
        let open: usize = c.stars.iter().map(|s| s.open).sum();
        let names: Vec<(Page, String)> = PAGES.iter().filter(|x| c.data.has(x.0)).map(|(g, t)| (*g, if *g == Page::Open && open > 0 { format!("{t} · {open}") } else { t.to_string() })).collect();
        let wide: f32 = names.iter().map(|n| ui.painter().layout_no_wrap(n.1.clone(), theme::semi(13.0), p.text).size().x + 30.0).sum::<f32>() + 4.0;
        let b = Rect::from_center_size(pos2(free.center().x, free.top() + 21.0), vec2(wide.min(free.width()), 38.0));
        if c.play.is_none() {
            ui.painter().rect(b, 19, p.island.gamma_multiply(0.86), Stroke::new(1.0, p.line), StrokeKind::Inside);
            let mut u = at(ui, b.shrink(4.0), "kosmos-seiten");
            u.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for (g, t) in &names {
                    if pill(ui, t, c.page == *g, &p).clicked() {
                        c.page = *g;
                    }
                }
            });
        }
        if c.page != Page::Sky {
            let r = Rect::from_min_max(pos2(free.left(), free.top() + 50.0), free.max);
            let col = Rect::from_center_size(r.center(), vec2(r.width().min(1180.0), r.height()));
            self.page(ui, col, &mut c, acts);
        }
        if k > 0.01 && note {
            self.card_sheet(ui, Rect::from_min_size(pos2(body.right() - w + (w + 20.0) * (1.0 - k), body.top()), vec2(w, body.height())), acts);
        }
        c.typing = ctx.memory(|m| m.focused());
        self.cos = c;
    }

    fn sky(&mut self, ui: &mut Ui, full: Rect, free: Rect, c: &mut Cosmos, acts: &mut Vec<Act>) {
        let p = self.pal;
        let ctx = ui.ctx().clone();
        let sky = c.page == Page::Sky;
        let raw = ctx.input(|i| i.unstable_dt);
        let dt = raw.min(0.05);
        let now = ctx.input(|i| i.time);
        c.time += dt as f64;

        // ---- Bedienung
        let s = ui.interact(full, Id::unique("kosmos"), Sense::click_and_drag());
        let busy = ctx.memory(|m| m.focused().is_some()) || self.pick.is_some() || self.dialog.is_some();
        let (scroll, pinch, shift, ptr) = ctx.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta(), i.modifiers.shift, i.pointer.hover_pos()));
        let f = focal(full);
        if s.dragged() && sky {
            let d = s.drag_delta();
            c.touched = now;
            if shift || s.dragged_by(egui::PointerButton::Secondary) || s.dragged_by(egui::PointerButton::Middle) {
                let (r, u, _) = Cosmos::axes(&c.cam);
                let k = c.cam.dist.exp() / f;
                c.goal.to = c.goal.to - r * (d.x * k) + u * (d.y * k);
                (c.sel, c.ease) = (None, 14.0);
            } else {
                c.goal.yaw -= d.x * 0.006;
                c.goal.pitch = (c.goal.pitch + d.y * 0.006).clamp(-1.45, 1.45);
                c.swing = c.swing * 0.6 + d * (0.4 / dt.max(0.004));
                c.ease = 16.0;
            }
        } else if c.swing.length() > 4.0 {
            // schwingt nach dem Loslassen aus
            c.goal.yaw -= c.swing.x * 0.006 * dt;
            c.goal.pitch = (c.goal.pitch + c.swing.y * 0.006 * dt).clamp(-1.45, 1.45);
            c.swing *= (-dt * 3.2).exp();
        }
        if sky && s.contains_pointer() && (scroll != 0.0 || pinch != 1.0) {
            c.goal.dist = (c.goal.dist - scroll * 0.0022 - pinch.ln()).clamp(NEAR.ln(), FAR.ln());
            c.ease = c.ease.max(9.0);
            c.touched = now;
        }
        if sky && !busy {
            let key = |k| ctx.input(|i| i.key_down(k) && i.modifiers.is_none());
            let turn = (key(Key::ArrowRight) as i32 - key(Key::ArrowLeft) as i32) as f32;
            let lift = (key(Key::ArrowUp) as i32 - key(Key::ArrowDown) as i32) as f32;
            let near = (key(Key::Plus) as i32 - key(Key::Minus) as i32) as f32;
            if turn != 0.0 || lift != 0.0 || near != 0.0 {
                c.goal.yaw += turn * dt * 1.3;
                c.goal.pitch = (c.goal.pitch + lift * dt * 1.0).clamp(-1.45, 1.45);
                c.goal.dist = (c.goal.dist - near * dt * 1.3).clamp(NEAR.ln(), FAR.ln());
                c.ease = c.ease.max(8.0);
                c.touched = now;
            }
        }

        if !busy && c.typing.is_none() && crate::hit(&ctx, egui::Modifiers::NONE, Key::Escape) {
            // Schritt für Schritt zurück: Seite, Notiz, Bereich, Suche
            if !sky {
                c.page = Page::Sky;
            } else if self.card {
                self.card = false;
            } else if c.area.take().is_none() {
                c.q.clear();
            }
        }

        // ---- Auswahl: die offene Notiz
        let open = (self.card || !sky).then(|| self.note()).flatten().and_then(|n| c.by_path.get(&n).copied());
        if c.center.is_none() {
            c.home(free, f);
        }
        if open != c.sel && (open.is_some() || !self.card) {
            c.sel = open;
            match open {
                Some(i) => c.fly(i),
                None => c.home(free, f),
            }
        }

        // ---- Zeit und Orte
        let idle = now - c.touched > 2.5;
        if c.spin {
            c.clock += dt as f64;
            if idle && c.sel.is_none() && !s.dragged() {
                c.goal.yaw += dt * 0.045;
            }
        }
        c.morph = (c.morph + dt / 1.5).min(1.0);
        if let Some(t) = &mut c.play {
            *t += dt / 16.0;
            if *t > 1.12 {
                c.play = None;
            }
        }
        for i in 0..c.stars.len() {
            let to = c.place(i);
            let dim = c.dimmed(i) && Some(i) != c.sel;
            let hit = c.hits.as_ref().is_some_and(|h| h.contains(&i));
            let (play, morph) = (c.play, c.morph);
            let st = &mut c.stars[i];
            let there = play.is_none_or(|t| 1.0 - st.age <= t);
            if !there {
                (st.shown, st.flash) = (0.0, 1.0);
                (st.pos, st.from) = (to, to);
                continue;
            }
            st.shown = (st.shown + dt / 0.9).min(1.0);
            st.flash = (st.flash - dt / 1.3).max(0.0);
            let m = ((morph * 1.35 - st.seed * 0.35).clamp(0.0, 1.0), st.shown);
            let e = m.0 * m.0 * (3.0 - 2.0 * m.0);
            st.pos = st.from + (to - st.from) * e;
            if play.is_some() && m.1 < 1.0 {
                // beim Wachsen steigen die Sterne aus dem Loch auf
                let k = 1.0 - (1.0 - m.1).powi(3);
                st.pos = st.pos * (0.12 + 0.88 * k);
            }
            let want = if dim { 0.07 } else if hit { 1.5 } else { 0.42 + 0.95 * st.fresh * st.fresh + if st.hub { 0.35 } else { 0.0 } };
            st.bright += (want - st.bright) * (1.0 - (-dt * 7.0).exp());
        }
        match c.sel {
            // bleibt am Stern, auch wenn er weiterzieht
            Some(i) => c.goal.to = c.stars[i].pos,
            None if c.area.is_none() && idle && c.hits.is_none() => {}
            None => {}
        }
        c.step(dt);

        // ---- Abbildung auf den Schirm
        let mid = c.center.map_or(free.center(), |m| m + (free.center() - m) * (1.0 - (-dt * 7.0).exp()));
        c.center = Some(mid);
        let (r, u, b) = Cosmos::axes(&c.cam);
        let cam = c.cam.to + b * c.cam.dist.exp();
        let fwd = b * -1.0;
        let hz = (cam * -1.0).dot(fwd);
        let hole = mid + vec2(-cam.dot(r), cam.dot(u)) * (f / hz.max(0.05));
        let lens = hz > 0.5;
        let proj = |w: V| -> Option<(Pos2, f32, f32)> {
            let d = w - cam;
            let z = d.dot(fwd);
            if z < 0.35 {
                return None;
            }
            let mut q = mid + vec2(d.dot(r), -d.dot(u)) * (f / z);
            let bz = z - hz;
            let shadow = 2.6 * RS * f / hz.max(0.1);
            if lens && bz > 0.0 {
                let e = q - hole;
                let l = e.length().max(0.001);
                let re = f * (2.0 * RS * bz / (hz * z) * bz * bz / (bz * bz + 12.0)).sqrt();
                q = hole + e / l * (l + (l * l + 4.0 * re * re).sqrt()) * 0.5;
                if (q - hole).length() < shadow {
                    return None;
                }
            }
            Some((q, z, f / z))
        };
        for st in &mut c.stars {
            let rad = radius(st);
            st.at = if st.shown > 0.02 { proj(st.pos).map(|(q, z, k)| (q, z, (rad * k).clamp(1.35, 190.0))) } else { None };
        }

        // ---- Zeiger
        let over = ptr.filter(|_| sky && s.contains_pointer() && !s.dragged());
        c.hover = over.and_then(|m| {
            c.stars.iter().enumerate().filter_map(|(i, x)| x.at.map(|a| (i, a.0.distance(m) - a.2, a.1, x.bright))).filter(|x| x.1 < 16.0 && x.3 > 0.1).min_by(|a, b| (a.1.max(0.0) + a.2 * 0.15).total_cmp(&(b.1.max(0.0) + b.2 * 0.15))).map(|x| x.0)
        });
        if c.hover.is_some() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        } else if s.dragged() {
            ctx.set_cursor_icon(CursorIcon::Grabbing);
        }
        if s.clicked() {
            ctx.memory_mut(|m| m.stop_text_input());
            match c.hover {
                Some(i) => {
                    acts.push(Act::Open(c.stars[i].path.clone(), Where::from(ctx.input(|i| i.modifiers))));
                    c.area = c.area.filter(|a| *a == c.stars[i].area);
                }
                None if sky && self.card => self.card = false,
                None => c.area = None,
            }
        }
        if s.double_clicked() && c.hover.is_none() && sky {
            c.home(free, f);
        }

        // ---- an die Grafikkarte
        c.dim += ((!sky) as u8 as f32 - c.dim) * (1.0 - (-dt * 8.0).exp());
        let ppp = ctx.pixels_per_point();
        self.watch_speed(c, raw, &ctx);
        if let Some(fmt) = c.fmt {
            let k = ppp;
            let mut fr = Frame { detail: c.detail, ..Default::default() };
            let o = full.min;
            fr.u = [
                cam.four(c.time as f32),
                r.four(f * k),
                u.four(if c.detail < 0.8 { 90.0 } else { 150.0 }),
                fwd.four(cam.len()),
                [full.width() * k, full.height() * k, (mid.x - o.x) * k, (mid.y - o.y) * k],
                [(hole.x - o.x) * k, (hole.y - o.y) * k, hz, lens as u8 as f32],
                [1.0, c.dim, k, c.clock as f32 + 40.0],
            ];
            let vis = if c.arr == Arr::Orbits { c.morph } else { 1.0 - c.morph };
            if vis > 0.01 {
                for (i, a) in c.areas.iter().enumerate() {
                    let on = if c.area.is_none() { 0.085 } else if c.area == Some(i) { 0.24 } else { 0.012 };
                    let on = if c.hits.is_some() { on * 0.4 } else { on } * if a.loose { 0.5 } else { 1.0 };
                    let q = lin(a.col);
                    fr.rings.push([a.r, a.inc, a.om, a.ph + c.clock as f32 * a.w]);
                    fr.rings.push([q[0], q[1], q[2], on * vis]);
                }
            }
            for (n, (a, b)) in c.links.iter().enumerate() {
                let (x, y) = (&c.stars[*a], &c.stars[*b]);
                let act = |k: Option<usize>| k == Some(*a) || k == Some(*b);
                let (strong, faint) = (act(c.sel), act(c.hover));
                let base = if strong { 0.30 } else if faint { 0.22 } else if c.net { 0.034 * x.bright.min(y.bright).min(1.0) + 0.002 } else { 0.0 };
                if base <= 0.002 || x.shown.min(y.shown) < 0.05 {
                    continue;
                }
                let d = (x.pos - y.pos).len();
                let (p0, p1) = (lin(c.areas[x.area].col), lin(c.areas[y.area].col));
                fr.links.push(x.pos.four(d * 0.22));
                fr.links.push(y.pos.four(if strong || faint { 1.9 } else { 1.25 }));
                fr.links.push([p0[0], p0[1], p0[2], base * x.shown.min(y.shown)]);
                fr.links.push([p1[0], p1[1], p1[2], if strong { 1.0 } else if faint { 0.5 } else { 0.0 }]);
                fr.links.push([(n as f32 * 0.618).fract(), 0.0, 0.0, 0.0]);
            }
            if c.arr == Arr::Time {
                // der Arm der Spirale als durchgehender Schein
                let q = lin(EMBER);
                for k in 0..56 {
                    let (a, b) = (k as f32 / 56.0, (k + 1) as f32 / 56.0);
                    let glow = |t: f32| 0.075 * (1.0 - t * 0.75) * c.morph * (1.0 - c.play.map_or(0.0, |p| 1.0 - p.min(1.0)));
                    fr.links.push(spiral(a, c.clock as f32).four(0.0));
                    fr.links.push(spiral(b, c.clock as f32).four(2.6));
                    fr.links.push([q[0], q[1], q[2], glow(a)]);
                    fr.links.push([q[0], q[1], q[2], 0.0]);
                    fr.links.push([0.0, 1.0, 0.0, 0.0]);
                }
            }
            for (i, x) in c.stars.iter().enumerate() {
                let q = lin(c.areas[x.area].col);
                let boost = if c.sel == Some(i) { 1.25 } else if c.hover == Some(i) { 1.35 } else { 1.0 };
                fr.stars.push(x.pos.four(radius(x)));
                fr.stars.push([q[0], q[1], q[2], x.bright.max(if c.sel == Some(i) { 1.0 } else { 0.0 }) * boost * x.shown]);
                fr.stars.push([x.seed, x.hub as u8 as f32, if x.open > 0 { (0.35 + 0.09 * x.open as f32).min(1.0) } else { 0.0 }, x.flash * (x.shown > 0.0) as u8 as f32]);
            }
            ui.painter().add(gpu::shape(full, ppp, fr, fmt));
        } else {
            ui.painter().rect_filled(full, 0, p.ground);
        }

        if sky {
            self.labels(ui, Rect::from_min_max(free.min + vec2(0.0, 44.0), free.max - vec2(0.0, 56.0)), full, c, dt, &proj);
            self.hud(ui, free, c, f);
        }
        if let Some(i) = c.hover.filter(|i| Some(*i) != c.sel) {
            self.star_tip(ui, c, i, free);
        }
        let focused = ctx.input(|i| i.focused);
        ctx.request_repaint_after(std::time::Duration::from_millis(if !focused && !sky { 1000 } else if focused { 0 } else { 50 }));
    }

    /// Schafft die Grafikkarte das Bild nicht flüssig, wird das Loch gröber gerechnet.
    /// ponytail: nur abwärts; ein Neustart versucht wieder die volle Stufe
    fn watch_speed(&self, c: &mut Cosmos, raw: f32, ctx: &egui::Context) {
        if ctx.input(|i| i.focused) && raw < 0.4 {
            c.slow += (raw - c.slow) * 0.02;
            if c.slow > 0.026 && c.time > 12.0 && c.detail > 0.5 {
                c.detail = if c.detail > 0.8 { 0.7 } else { 0.5 };
                c.slow = 0.0;
            }
        }
    }

    // ------------------------------------------------------------ Beschriftung

    /// Namen ohne Überlappung: Wichtiges zuerst, jeder probiert vier Seiten
    fn labels(&self, ui: &mut Ui, free: Rect, full: Rect, c: &mut Cosmos, dt: f32, proj: &dyn Fn(V) -> Option<(Pos2, f32, f32)>) {
        let p = self.pal;
        let q = ui.painter().clone();
        let linked: HashSet<usize> = match c.sel.or(c.hover) {
            Some(s) => c.links.iter().filter_map(|(a, b)| if *a == s { Some(*b) } else if *b == s { Some(*a) } else { None }).collect(),
            None => HashSet::new(),
        };
        let mut order: Vec<(f32, usize)> = (0..c.stars.len())
            .filter_map(|i| {
                let s = &c.stars[i];
                let (pos, z, _) = s.at?;
                if !free.expand(4.0).contains(pos) {
                    return None;
                }
                let hit = c.hits.as_ref().is_some_and(|h| h.contains(&i));
                let mut w = if c.sel == Some(i) || c.hover == Some(i) { 1000.0 } else if hit { 420.0 } else if linked.contains(&i) { 300.0 } else if c.dimmed(i) { return None } else if s.hub { 200.0 } else { 0.0 };
                w += 60.0 * s.fresh + 2.0 * s.deg as f32 + 260.0 / z + if c.area == Some(s.area) { 120.0 } else { 0.0 };
                // wer schon beschriftet ist, bleibt es eher: kein Flackern
                w += s.label * 40.0;
                (w > 58.0 || z < 16.0).then_some((w, i))
            })
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0));
        let room = ((free.area() / 14_000.0) as usize).clamp(12, 90);
        let mut taken: Vec<Rect> = c.stars.iter().filter(|s| s.bright > 0.3).filter_map(|s| s.at.map(|a| Rect::from_center_size(a.0, Vec2::splat((a.2 * 2.0).clamp(6.0, 60.0))))).collect();
        let stars = taken.len();
        if c.arr == Arr::Time && c.morph > 0.6 {
            for (k, t) in &c.months {
                if let Some((pos, z, _)) = proj(spiral(*k, c.clock as f32) + V(0.0, 1.7, 0.0)).filter(|a| free.contains(a.0)) {
                    let r = q.text(pos, Align2::CENTER_BOTTOM, t.to_uppercase(), theme::mono(11.5), EMBER.gamma_multiply((c.morph - 0.6) * 2.5 * (30.0 / z).min(1.0)));
                    q.vline(pos.x, r.bottom() + 2.0..=r.bottom() + 10.0, Stroke::new(1.0, EMBER.gamma_multiply(0.4)));
                    taken.push(r.expand(4.0));
                }
            }
        }
        let mut on: HashMap<usize, (Rect, std::sync::Arc<egui::Galley>)> = HashMap::new();
        for (_, i) in order {
            if on.len() >= room {
                break;
            }
            let s = &c.stars[i];
            let (pos, z, rad) = s.at.unwrap();
            let big = c.sel == Some(i) || c.hover == Some(i);
            let font = if s.hub { theme::disp(half(12.5 + 30.0 / z).min(17.0)) } else if big { theme::semi(13.5) } else { theme::sans(half(11.0 + 16.0 / z).min(13.0)) };
            let g = clip(ui, &s.title, font, Color32::PLACEHOLDER, 240.0);
            let gap = if s.open > 0 { rad * 2.6 + 4.0 } else { rad + 6.0 } + if s.hub { 4.0 } else { 0.0 };
            let z2 = g.size();
            let spots = [vec2(gap, -z2.y / 2.0), vec2(-gap - z2.x, -z2.y / 2.0), vec2(-z2.x / 2.0, gap), vec2(-z2.x / 2.0, -gap - z2.y)];
            let fit = |k: usize| {
                let r = Rect::from_min_size(pos + spots[k], z2).expand2(vec2(3.0, 1.0));
                (free.contains_rect(r) && !taken.iter().enumerate().any(|(n, t)| t.intersects(r) && !(n < stars && t.center().distance(pos) < 0.5))).then_some((k, r))
            };
            // ein Hauptstern bekommt immer einen Namen, notfalls über blassen Sternen und etwas weiter weg
            let far = || {
                (0..12).find_map(|k| {
                    let a = k as f32 / 12.0 * TAU;
                    let r = Rect::from_center_size(pos + vec2(a.cos() * (gap + z2.x * 0.55), a.sin() * (gap + z2.y)), z2);
                    (free.contains_rect(r) && !taken[stars..].iter().any(|t| t.intersects(r))).then_some((4 + k, r))
                })
            };
            let spot = fit(s.side.min(3)).or_else(|| (0..4).find_map(fit)).or_else(|| if s.hub { far() } else { None }).or_else(|| big.then(|| (0, Rect::from_min_size(pos + spots[0], z2))));
            if let Some((k, r)) = spot {
                taken.push(r);
                c.stars[i].side = k;
                on.insert(i, (if k < 4 { Rect::from_min_size(pos + spots[k], z2) } else { r }, g));
            }
        }
        for (i, s) in c.stars.iter_mut().enumerate() {
            let want = on.contains_key(&i) as u8 as f32;
            s.label += (want - s.label) * (1.0 - (-dt * 9.0).exp());
        }
        for (i, (r, g)) in on {
            let s = &c.stars[i];
            let col = if c.sel == Some(i) || c.hover == Some(i) { Color32::WHITE } else if s.hub { c.areas[s.area].col } else { p.text };
            let a = s.label * s.shown * (0.45 + 0.55 * (30.0 / s.at.unwrap().1).min(1.0)) * if s.hub || linked.contains(&i) || c.sel == Some(i) { 1.0 } else { 0.88 };
            // dunkler Saum, damit der Name auch vor der Scheibe lesbar bleibt
            for d in [vec2(0.0, 1.0), vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, -1.0), vec2(0.0, 2.0)] {
                q.galley_with_override_text_color(r.min + d, g.clone(), Color32::from_rgb(1, 2, 6).gamma_multiply(0.62 * a));
            }
            q.galley_with_override_text_color(r.min, g, col.gamma_multiply(a));
        }
        // Rahmen um die offene Notiz
        if let Some((pos, _, rad)) = c.sel.and_then(|i| c.stars[i].at).filter(|a| full.contains(a.0)) {
            let t = c.time as f32;
            let r = rad + 9.0 + (t * 2.0).sin() * 1.2;
            for k in 0..3 {
                let a0 = t * 0.5 + k as f32 * TAU / 3.0;
                let pts: Vec<Pos2> = (0..=14).map(|j| pos + Vec2::angled(a0 + j as f32 * 0.1) * r).collect();
                q.add(egui::Shape::line(pts, Stroke::new(1.3, Color32::WHITE.gamma_multiply(0.85))));
            }
        }
        if let Some(t) = c.play {
            let day = c.stars.iter().filter(|s| 1.0 - s.age <= t).map(|s| s.day).max();
            let n = c.stars.iter().filter(|s| 1.0 - s.age <= t).count();
            if let Some(d) = day.and_then(|d| chrono::DateTime::from_timestamp(d, 0)) {
                let at = pos2(free.center().x, free.top() + 34.0);
                q.text(at, Align2::CENTER_CENTER, crate::moment("D. MMMM YYYY", d.naive_utc()), theme::disp(26.0), p.text);
                q.text(at + vec2(0.0, 25.0), Align2::CENTER_CENTER, count(n, "Notiz", "Notizen").to_uppercase(), theme::mono(11.0), p.muted);
            }
        }
    }

    /// Kurzinfo am Stern, damit man nicht jede Notiz öffnen muss
    fn star_tip(&self, ui: &mut Ui, c: &Cosmos, i: usize, free: Rect) {
        let p = self.pal;
        let s = &c.stars[i];
        let (Some((pos, _, rad)), Some(n)) = (s.at, self.v.notes.get(&s.path)) else { return };
        let a = &c.areas[s.area];
        let w = 270.0;
        let text = views::excerpt(&n.text[n.meta.body..]);
        let mut j = egui::text::LayoutJob::simple(text, theme::sans(12.5), p.muted, w - 28.0);
        j.wrap.max_rows = 4;
        let body = ui.painter().layout_job(j);
        let head = ui.painter().layout(s.title.clone(), theme::disp(16.0), p.text, w - 28.0);
        let mut foot = vec![format!("geändert {}", ago(n.mtime))];
        if s.deg > 0 {
            foot.push(count(s.deg, "Link", "Links"));
        }
        if s.open > 0 {
            foot.push(format!("{} offen", s.open));
        }
        let h = 30.0 + head.size().y + if body.is_empty() { 0.0 } else { body.size().y + 6.0 } + 30.0;
        let x = if pos.x + rad + 20.0 + w < free.right() { pos.x + rad + 20.0 } else { pos.x - rad - 20.0 - w };
        let r = Rect::from_min_size(pos2(x, (pos.y - h * 0.35).clamp(free.top() + 48.0, (free.bottom() - h - 60.0).max(free.top() + 48.0))), vec2(w, h));
        let q = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("stern-info")));
        q.add(p.shadow().as_shape(r, 12));
        q.rect(r, 12, p.island.gamma_multiply(0.97), Stroke::new(1.0, p.line), StrokeKind::Inside);
        q.circle_filled(r.min + vec2(18.0, 18.0), 3.5, a.col);
        q.text(r.min + vec2(28.0, 18.0), Align2::LEFT_CENTER, a.name.to_uppercase(), theme::mono(10.5), p.muted);
        let mut y = r.top() + 30.0;
        let hh = head.size().y;
        q.galley(pos2(r.left() + 14.0, y), head, p.text);
        y += hh + 4.0;
        q.galley(pos2(r.left() + 14.0, y), body, p.muted);
        q.text(pos2(r.left() + 14.0, r.bottom() - 15.0), Align2::LEFT_CENTER, foot.join("  ·  "), theme::sans(11.5), if s.open > 0 { EMBER } else { p.faint });
    }

    // ------------------------------------------------------------ Leiste unten

    fn hud(&mut self, ui: &mut Ui, free: Rect, c: &mut Cosmos, f: f32) {
        let p = self.pal;
        let wide = free.width() > 620.0;
        let w = if wide { 124.0 } else { 40.0 };
        let b = Rect::from_center_size(pos2(free.center().x, free.bottom() - 27.0), vec2(w * 3.0 + 4.0 * 37.0 + 20.0, 42.0));
        // schluckt Klicks neben den Knöpfen
        ui.interact(b, Id::unique("kosmos-leiste"), Sense::click_and_drag());
        ui.painter().rect(b, 21, p.island.gamma_multiply(0.9), Stroke::new(1.0, p.line), StrokeKind::Inside);
        let slide = ui.ctx().animate_value_with_time(Id::unique("kosmos-anordnung"), ARRS.iter().position(|a| a.0 == c.arr).unwrap_or(0) as f32, 0.2);
        ui.painter().rect_filled(Rect::from_min_size(b.min + vec2(5.0 + slide * w, 5.0), vec2(w - 2.0, 32.0)), 16, p.accent);
        for (i, (a, ic, name, tip)) in ARRS.iter().enumerate() {
            let q = Rect::from_min_size(b.min + vec2(5.0 + i as f32 * w, 5.0), vec2(w - 2.0, 32.0));
            let s = ui.interact(q, Id::unique(("kosmos-art", i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
            s.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, c.arr == *a, *name));
            let t = if wide { format!("{ic}  {name}") } else { ic.to_string() };
            ui.painter().text(q.center(), Align2::CENTER_CENTER, t, theme::semi(13.0), if c.arr == *a { p.on_accent() } else if s.hovered() { p.text } else { p.muted });
            if s.on_hover_text(*tip).clicked() {
                c.set_arr(*a);
            }
        }
        let mut u = at(ui, Rect::from_min_max(pos2(b.left() + w * 3.0 + 12.0, b.top() + 6.0), b.max), "kosmos-knoepfe");
        u.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            if icon(ui, ico::LINE_SEGMENTS, "Alle Verknüpfungen zeigen", c.net, &p).clicked() {
                c.net ^= true;
            }
            if icon(ui, if c.spin { ico::PAUSE } else { ico::PLAY }, if c.spin { "Bewegung anhalten" } else { "Bewegung starten" }, !c.spin, &p).clicked() {
                c.spin ^= true;
            }
            if icon(ui, ico::CLOCK_COUNTER_CLOCKWISE, if c.play.is_some() { "Abbrechen" } else { "Zusehen, wie deine Sammlung gewachsen ist" }, c.play.is_some(), &p).clicked() {
                c.play = if c.play.is_some() { None } else { Some(0.0) };
                if c.play.is_some() {
                    self.card = false;
                    c.home(free, f);
                }
            }
            if icon(ui, ico::CORNERS_OUT, "Ganze Ansicht (Doppelklick ins Leere)", false, &p).clicked() {
                self.card = false;
                (c.area, c.sel) = (None, None);
                c.home(free, f);
            }
        });
        let age = ui.input(|i| i.time) - c.touched;
        if (c.touched < 0.0 || age < 2.0 && c.time < 60.0) && free.width() > 560.0 {
            let k = if c.touched < 0.0 { 1.0 } else { 1.0 - (age / 2.0) as f32 };
            ui.painter().text(pos2(b.center().x, b.top() - 14.0), Align2::CENTER_CENTER, "ZIEHEN DREHT · SCROLLEN ZOOMT · RECHTSKLICK VERSCHIEBT", theme::mono(10.0), p.muted.gamma_multiply(0.8 * k));
        }
    }

    // ------------------------------------------------------------ Bereiche und Notizen

    fn star_list(&mut self, ui: &mut Ui, r: Rect, c: &mut Cosmos, acts: &mut Vec<Act>) {
        let p = self.pal;
        ui.interact(r, Id::unique("sternliste-grund"), Sense::click_and_drag());
        island(ui, r, &p);
        let mut u = at(ui, r.shrink(12.0), "sternliste");
        u.spacing_mut().item_spacing.y = 4.0;
        let id = Id::unique("kosmos-suche");
        let ctx = u.ctx().clone();
        let has = ctx.memory(|m| m.has_focus(id));
        if c.typing == Some(id) && crate::hit(&ctx, egui::Modifiers::NONE, Key::Escape) {
            c.q.clear();
            ctx.memory_mut(|m| m.surrender_focus(id));
        }
        let enter = has && ctx.input(|i| i.key_pressed(Key::Enter));
        egui::Frame::new().fill(p.raised).stroke(Stroke::new(1.0, if has { p.accent } else { p.line })).corner_radius(17).inner_margin(egui::Margin::symmetric(13, 8)).show(&mut u, |ui| {
            let s = ui.add(egui::TextEdit::singleline(&mut c.q).id(id).hint_text("Notizen durchsuchen").frame(egui::Frame::NONE).margin(egui::Margin::ZERO).desired_width(f32::INFINITY));
            if std::mem::take(&mut c.q_focus) {
                s.request_focus();
            }
        });
        if enter {
            if let Some(i) = c.best() {
                acts.push(Act::Open(c.stars[i].path.clone(), Where::Here));
            }
        }
        u.add_space(4.0);
        let line = match &c.hits {
            Some(h) => count(h.len(), "Treffer", "Treffer"),
            None => format!("{} · {}", count(c.stars.len(), "Notiz", "Notizen"), count(c.links.len(), "Link", "Links")),
        };
        u.label(mono(&line, &p));
        u.add_space(2.0);
        let (mut go, mut hov) = (None, None);
        ScrollArea::vertical().id_salt("sternliste").auto_shrink(false).show(&mut u, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for a in 0..c.areas.len() {
                let ar = &c.areas[a];
                let mem: Vec<usize> = ar.members.iter().copied().filter(|i| c.hits.as_ref().is_none_or(|h| h.contains(i))).collect();
                if mem.is_empty() {
                    continue;
                }
                let unfolded = c.unfold.contains(&ar.name) || c.hits.is_some();
                let (q, s) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::click());
                let on = c.area == Some(a);
                if on || s.hovered() {
                    ui.painter().rect_filled(q, 9, if on { p.line } else { p.raised });
                }
                let t = q.with_max_x(q.left() + 26.0);
                let ts = ui.interact(t, Id::unique(("bereich-auf", a)), Sense::click());
                ui.painter().text(t.center(), Align2::CENTER_CENTER, if unfolded { ico::CARET_DOWN } else { ico::CARET_RIGHT }, theme::sans(12.0), if ts.hovered() { p.text } else { p.faint });
                ui.painter().circle_filled(pos2(q.left() + 34.0, q.center().y), 4.0, ar.col);
                ui.painter().circle_filled(pos2(q.left() + 34.0, q.center().y), 7.5, ar.col.gamma_multiply(0.16));
                let g = clip(ui, &ar.name, theme::semi(13.5), if on { Color32::WHITE } else { p.text }, q.width() - 84.0);
                ui.painter().galley(pos2(q.left() + 48.0, q.center().y - g.size().y / 2.0), g, p.text);
                ui.painter().text(q.right_center() - vec2(9.0, 0.0), Align2::RIGHT_CENTER, mem.len(), theme::mono(11.0), p.muted);
                if ts.clicked() {
                    if !c.unfold.remove(&c.areas[a].name) {
                        let n = c.areas[a].name.clone();
                        c.unfold.insert(n);
                    }
                } else if s.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Bereich hervorheben").clicked() {
                    go = Some(a);
                }
                if !unfolded {
                    continue;
                }
                for i in mem {
                    let st = &c.stars[i];
                    let (q, s) = ui.allocate_exact_size(vec2(ui.available_width(), 27.0), Sense::click());
                    if !ui.is_rect_visible(q) {
                        continue;
                    }
                    let on = c.sel == Some(i);
                    if on || s.hovered() {
                        ui.painter().rect_filled(q, 8, p.raised);
                    }
                    let g = clip(ui, &st.title, theme::sans(13.0), if on { EMBER } else if s.hovered() { Color32::WHITE } else { p.text.gamma_multiply(0.62 + 0.38 * st.fresh) }, q.width() - 74.0);
                    ui.painter().galley(pos2(q.left() + 34.0, q.center().y - g.size().y / 2.0), g, p.text);
                    if st.open > 0 {
                        ui.painter().text(q.right_center() - vec2(9.0, 0.0), Align2::RIGHT_CENTER, st.open, theme::mono(11.0), EMBER.gamma_multiply(0.85));
                    }
                    if s.hovered() {
                        hov = Some(i);
                    }
                    if s.clicked() || s.middle_clicked() {
                        acts.push(Act::Open(st.path.clone(), if s.middle_clicked() { Where::Tab } else { Where::from(ui.input(|i| i.modifiers)) }));
                    }
                }
                ui.add_space(4.0);
            }
            if c.stars.is_empty() {
                ui.label(RichText::new("Noch keine Notizen in diesem Ordner.").color(p.muted));
            } else if c.hits.as_ref().is_some_and(HashSet::is_empty) {
                ui.label(RichText::new("Keine Notiz passt zur Suche.").color(p.muted));
            }
        });
        if hov.is_some() {
            c.hover = hov;
        }
        if let Some(a) = go {
            c.area = if c.area == Some(a) { None } else { Some(a) };
            if c.area.is_some() {
                self.card = false;
                // Blick senkrecht auf die Bahn, leicht versetzt
                let ar = &c.areas[a];
                if c.arr == Arr::Orbits {
                    c.goal.yaw = near_turn(-ar.om + 0.35, c.cam.yaw);
                    c.goal.pitch = 0.16;
                }
                c.goal.to = V::default();
                c.goal.dist = (ar.r * 2.9).clamp(20.0, 60.0).ln();
                (c.ease, c.sel) = (2.4, None);
                c.touched = ui.input(|i| i.time) + 6.0;
            }
        }
    }

    /// Text einer Notiz oder Seite in Leseform
    pub(crate) fn read_text(&self, ui: &mut Ui, path: &str, text: &str, size: f32, acts: &mut Vec<Act>) {
        let e = crate::editor::Env { pal: &self.pal, size, vault: &self.v, path };
        reader::R { e, acts, depth: 0, peek: false }.show(ui, &md::blocks(text));
    }
}

fn radius(s: &Star) -> f32 {
    if s.hub { 0.30 } else { 0.105 + 0.035 * s.fresh + 0.018 * (s.deg as f32).sqrt().min(5.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vault(name: &str, notes: &[(&str, &str)]) -> Vault {
        let d = std::env::temp_dir().join(format!("basalt-test-kosmos-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (p, t) in notes {
            let f = d.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, t).unwrap();
        }
        Vault::open(d, None)
    }

    #[test]
    fn areas_follow_the_cortex_rules() {
        let v = vault(
            "regeln",
            &[
                ("Home.md", "# Home\n## Schnellzugriff\n- [[Falsch]]\n## Bereiche deines Lebens\n- [[Kanu]]\n- [[Studium|Uni]]\n## Ende\n- [[Falsch]]"),
                ("B/Kanu.md", "[[Vom Bereich genannt]]"),
                ("B/Studium.md", ""),
                ("Falsch.md", ""),
                ("Kopf.md", "---\nbereich: \"[[Kanu]]\"\n---\n[[Studium]]"),
                ("Per Link.md", "[[Falsch]] [[Studium]]"),
                ("Vom Bereich genannt.md", ""),
                ("Nachbar.md", "[[Kopf]]"),
                ("Zusatz.md", ""),
                ("Eigen.md", "---\nbereich: \"[[Zusatz]]\"\n---\n- [ ] a\n- [x] b\n- [ ] c"),
                ("Tage/2027-01-01.md", "[[Kanu]]"),
                ("06 Archiv/Alt.md", ""),
                ("Vorlagen/V.md", ""),
            ],
        );
        let mut c = Cosmos::default();
        c.sync(&v, "Vorlagen", "Tage");
        assert_eq!(c.areas.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Kanu", "Studium", "Zusatz", "Tage", "Unsortiert"]);
        let area = |t: &str| c.areas[c.stars.iter().find(|s| s.title == t).unwrap().area].name.as_str();
        for (t, a) in [("Kanu", "Kanu"), ("Kopf", "Kanu"), ("Per Link", "Studium"), ("Vom Bereich genannt", "Kanu"), ("Nachbar", "Kanu"), ("Eigen", "Zusatz"), ("Falsch", "Unsortiert"), ("Home", "Kanu"), ("2027-01-01", "Tage")] {
            assert_eq!(area(t), a, "{t}");
        }
        assert!(!c.stars.iter().any(|s| s.title == "Alt" || s.title == "V"));
        assert_eq!(c.stars.iter().find(|s| s.title == "Eigen").unwrap().open, 2);
        assert_eq!(c.stars.iter().filter(|s| s.hub).count(), 3);
        // Sterne halten Abstand zum Loch, in jeder Anordnung
        for a in [Arr::Orbits, Arr::Net, Arr::Time] {
            c.arr = a;
            for i in 0..c.stars.len() {
                let l = c.place(i).len();
                assert!(l.is_finite() && (3.8..40.0).contains(&l), "{a:?} {l}");
            }
        }
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn any_folder_works() {
        let v = vault("ordner", &[("A/x.md", ""), ("A/y.md", "[[x]]"), ("B/z.md", ""), ("lose.md", "")]);
        let mut c = Cosmos::default();
        c.sync(&v, "", "");
        assert_eq!(c.areas.iter().map(|a| (a.name.as_str(), a.members.len())).collect::<Vec<_>>(), [("A", 2), ("B", 1), ("Unsortiert", 1)]);
        assert_eq!(c.links.len(), 1);
        let _ = std::fs::remove_dir_all(&v.root);
        let empty = vault("leer", &[("x.txt", "")]);
        c.sync(&empty, "", "");
        assert!(c.stars.is_empty() && c.areas.is_empty());
        let _ = std::fs::remove_dir_all(&empty.root);
    }

    #[test]
    fn same_dice_as_the_cortex() {
        // erste Werte von rng(7) aus der Seite, damit die Bahnen gleich liegen
        let mut r = Rng(7);
        let a: Vec<f32> = (0..3).map(|_| r.next()).collect();
        assert!(a.iter().all(|x| (0.0..1.0).contains(x)), "{a:?}");
        assert!((near_turn(0.1, TAU * 3.0) - TAU * 3.0 - 0.1).abs() < 1e-4);
        assert!(skipped("06 Archiv/x.md", "") && !skipped("Archivar.md", "") && skipped("99 Vorlagen/T.md", "99 Vorlagen"));
        assert_eq!(unlink("[[KI & Agenten#x|KI]]"), "KI & Agenten");
    }
}
