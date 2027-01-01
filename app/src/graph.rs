//! Graph: Physik nach MECHANICS.md, dazu fünf neue Anordnungen (Galaxie, Ringe, Zeitbogen, Baum, Inseln).
use crate::physics::{self, Body, Forces};
use crate::search;
use crate::theme::{self, Pal};
use crate::vault::{self, Vault};
use eframe::egui::{self, Align2, Color32, Pos2, Rect, Sense, Stroke, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;
use std::collections::{BTreeMap, HashMap, HashSet};

const ALPHA_MIN: f32 = 0.001;
const GOLDEN: f32 = 2.399_963;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Arr {
    Force,
    Galaxy,
    Rings,
    Time,
    Tree,
    Islands,
}
pub const ARRS: [(Arr, &str, &str, &str); 6] = [
    (Arr::Force, ico::ATOM, "Frei", "Kräfte ziehen Verknüpftes zusammen"),
    (Arr::Galaxy, ico::SPIRAL, "Galaxie", "Jeder Ordner bildet einen eigenen Haufen"),
    (Arr::Rings, ico::TARGET, "Ringe", "Abstand zur offenen Notiz in Schritten"),
    (Arr::Time, ico::CLOCK, "Zeitbogen", "Nach Datum aufgereiht, Links als Bögen"),
    (Arr::Tree, ico::TREE_STRUCTURE, "Baum", "Ordner als Äste, Notizen als Blätter"),
    (Arr::Islands, ico::CIRCLES_THREE, "Inseln", "Was zusammenhängt, bildet eine Insel"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Note,
    Missing,
    Tag,
    File,
}

pub struct Node {
    pub id: String,
    pub kind: Kind,
    label: String,
    hue: Option<usize>,
    group: String,
    date: i64,
    p: Vec2,
    v: Vec2,
    to: Vec2,
    pin: Option<Vec2>,
    weight: f32,
    fade: f32,
    vis: bool,
}

#[derive(Clone)]
pub struct Opts {
    pub tags: bool,
    pub files: bool,
    pub missing: bool,
    pub orphans: bool,
    pub arrows: bool,
    pub text_fade: f32,
    pub node: f32,
    pub line: f32,
    pub center: f32,
    pub repel: f32,
    pub link: f32,
    pub dist: f32,
    pub filter: String,
    pub depth: usize,
    /// Suchabfrage → Farbton
    pub groups: Vec<(String, usize)>,
}
impl Default for Opts {
    fn default() -> Self {
        // Regler 0,5187 entspricht Kraft 0,1; 1 entspricht 1
        Opts { tags: false, files: false, missing: true, orphans: true, arrows: false, text_fade: 0.0, node: 1.0, line: 1.0, center: 0.5187, repel: 10.0, link: 1.0, dist: 250.0, filter: String::new(), depth: 1, groups: vec![] }
    }
}
/// Reglerstellung → Kraft (Kurve des Originals mit Basis 0,01)
fn curve(x: f32) -> f32 {
    (0.01f32.powf(1.0 - x) - 0.01) / 0.99
}

pub struct Graph {
    pub nodes: Vec<Node>,
    links: Vec<(usize, usize)>,
    pub arr: Arr,
    pub o: Opts,
    alpha: f32,
    alpha_to: f32,
    pan: Vec2,
    scale: f32,
    want: f32,
    zoom_at: Vec2,
    /// Kamera folgt dem ganzen Graphen, bis jemand selbst schiebt oder zoomt
    pub follow: bool,
    drag: Option<usize>,
    hover: Option<usize>,
    acc: f32,
    pub play: Option<f32>,
    key: u64,
    center_id: String,
    clusters: Vec<(String, Vec2, f32, Option<usize>)>,
    rings: Vec<f32>,
    ticks: Vec<(f32, String)>,
    /// Äste des Baums: Ordnerpunkte und ihre Verbindungen
    hubs: Vec<(String, Vec2, Option<usize>)>,
    branches: Vec<(Vec2, Vec2)>,
    pub panel: bool,
}

pub enum Event {
    Open(String, Kind, bool),
}

impl Default for Graph {
    fn default() -> Self {
        Graph {
            nodes: vec![],
            links: vec![],
            arr: Arr::Force,
            o: Opts::default(),
            alpha: 0.0,
            alpha_to: 0.0,
            pan: Vec2::ZERO,
            scale: 0.5,
            want: 0.5,
            zoom_at: Vec2::ZERO,
            follow: true,
            drag: None,
            hover: None,
            acc: 0.0,
            play: None,
            key: 0,
            center_id: String::new(),
            clusters: vec![],
            rings: vec![],
            ticks: vec![],
            hubs: vec![],
            branches: vec![],
            panel: false,
        }
    }
}

/// Datum einer Notiz: Eigenschaft, Tagesnotiz-Name oder Dateidatum
pub fn note_day(p: &str, n: &vault::Note) -> i64 {
    let parse = |s: &str| chrono::NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok();
    let d = ["erstellt", "created", "date", "datum"].iter().find_map(|k| n.meta.prop(k).first().and_then(|s| parse(s))).or_else(|| parse(vault::title(p)));
    match d {
        Some(d) => d.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp(),
        None => n.ctime.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64),
    }
}

fn hash(s: &impl std::hash::Hash) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

impl Graph {
    /// Baut die Knoten neu, wenn sich Vault, Filter oder Mitte geändert haben.
    pub fn sync(&mut self, v: &Vault, local: Option<&str>) {
        let o = &self.o;
        let key = hash(&(v.rev, local, (o.tags, o.files, o.missing, o.orphans, o.depth), &o.filter, &o.groups));
        if key == self.key {
            return;
        }
        let first = self.key == 0;
        self.key = key;
        let q = search::parse(&o.filter).ok().flatten();
        let groups: Vec<_> = o.groups.iter().filter_map(|(s, h)| Some((search::parse(s).ok()??, *h))).collect();
        let pass = |p: &str| q.as_ref().is_none_or(|q| v.notes.get(p).is_some_and(|n| search::matches(q, p, n).is_some()));

        struct D {
            kind: Kind,
            links: HashSet<String>,
        }
        let mut d: BTreeMap<String, D> = BTreeMap::new();
        for p in v.notes.keys().filter(|p| pass(p)) {
            d.insert(p.clone(), D { kind: Kind::Note, links: HashSet::new() });
        }
        if o.files && q.is_none() {
            for p in v.files.keys() {
                d.insert(p.clone(), D { kind: Kind::File, links: HashSet::new() });
            }
        }
        let have: Vec<String> = d.iter().filter(|x| x.1.kind == Kind::Note).map(|x| x.0.clone()).collect();
        for p in have {
            let mut l: HashSet<String> = v.out.get(&p).into_iter().flatten().filter(|t| **t != p && d.contains_key(*t)).cloned().collect();
            if o.missing {
                for m in v.missing.get(&p).into_iter().flatten() {
                    let id = format!("?{}", m.to_lowercase());
                    d.entry(id.clone()).or_insert(D { kind: Kind::Missing, links: HashSet::new() });
                    l.insert(id);
                }
            }
            if o.tags {
                for (t, _) in &v.notes[&p].meta.tags {
                    let id = format!("#{}", t.to_lowercase());
                    d.entry(id.clone()).or_insert(D { kind: Kind::Tag, links: HashSet::new() });
                    l.insert(id);
                }
            }
            d.get_mut(&p).unwrap().links = l;
        }
        let mut weights: HashMap<String, f32> = HashMap::new();
        if let Some(c) = local {
            // Umgebung der offenen Notiz, Schritt für Schritt
            let mut keep: HashSet<String> = HashSet::from([c.to_string()]);
            weights.insert(c.into(), 30.0);
            for step in 0..o.depth {
                let mut add = HashSet::new();
                for (id, x) in &d {
                    for t in &x.links {
                        match (keep.contains(id), keep.contains(t)) {
                            (true, false) => add.insert(t.clone()),
                            (false, true) => add.insert(id.clone()),
                            _ => false,
                        };
                    }
                }
                for a in add {
                    weights.insert(a.clone(), 30.0 - 30.0 / o.depth as f32 * (step + 1) as f32);
                    keep.insert(a);
                }
            }
            d.retain(|k, _| keep.contains(k));
        } else if !o.orphans {
            let linked: HashSet<String> = d.iter().flat_map(|(k, x)| x.links.iter().flat_map(move |t| [k.clone(), t.clone()])).collect();
            d.retain(|k, _| linked.contains(k));
        }

        let mut old: HashMap<String, Node> = self.nodes.drain(..).map(|n| (n.id.clone(), n)).collect();
        let far = old.values().map(|n| n.p.length()).fold(0.0, f32::max);
        let mut fresh = vec![];
        for (id, x) in &d {
            let note = v.notes.get(id);
            let hue = note.and_then(|n| groups.iter().find(|g| search::matches(&g.0, id, n).is_some()).map(|g| g.1)).or_else(|| v.hue(id));
            let label = match x.kind {
                Kind::Tag => id.clone(),
                Kind::Missing => v.missing.values().flatten().find(|m| m.to_lowercase() == id[1..]).cloned().unwrap_or(id[1..].into()),
                _ => vault::title(id).into(),
            };
            let group = match x.kind {
                Kind::Tag => "Schlagwörter".into(),
                Kind::Missing => "Noch nicht angelegt".into(),
                _ => id.split_once('/').map(|x| x.0.to_string()).unwrap_or_default(),
            };
            let date = note.map_or(0, |n| note_day(id, n));
            let mut n = old.remove(id).unwrap_or_else(|| {
                fresh.push(id.clone());
                Node { id: id.clone(), kind: x.kind, label: String::new(), hue: None, group: String::new(), date, p: Vec2::splat(f32::NAN), v: Vec2::ZERO, to: Vec2::ZERO, pin: None, weight: 0.0, fade: 0.0, vis: true }
            });
            (n.label, n.group, n.date, n.hue, n.kind) = (label, group, date, hue, x.kind);
            self.nodes.push(n);
        }
        let at: HashMap<String, usize> = self.nodes.iter().enumerate().map(|(i, n)| (n.id.clone(), i)).collect();
        self.links = d.iter().flat_map(|(k, x)| x.links.iter().filter_map(|t| Some((*at.get(k)?, *at.get(t)?))).collect::<Vec<_>>()).collect();
        self.links.sort();
        let mut deg = vec![0.0; self.nodes.len()];
        for (a, b) in &self.links {
            deg[*a] += 1.0;
            deg[*b] += 1.0;
        }
        for (i, n) in self.nodes.iter_mut().enumerate() {
            n.weight = if local.is_some() { *weights.get(&n.id).unwrap_or(&0.0) } else { deg[i] };
        }
        // neue Knoten starten nahe ihren Nachbarn
        let m = fresh.len() as f32;
        let area = m * 3600.0;
        let grow = (area / std::f32::consts::PI + far * far).sqrt() - far;
        for (k, id) in fresh.iter().enumerate() {
            let i = at[id];
            let near: Vec<Vec2> = self.links.iter().filter_map(|(a, b)| if *a == i { Some(*b) } else if *b == i { Some(*a) } else { None }).map(|j| self.nodes[j].p).filter(|p| p.x.is_finite()).collect();
            let (r1, r2) = (rnd(k as u32 * 2 + 1), rnd(k as u32 * 2 + 2));
            self.nodes[i].p = if near.is_empty() {
                Vec2::angled(r1 * std::f32::consts::TAU) * (far + r2.sqrt() * grow)
            } else {
                near.iter().fold(Vec2::ZERO, |a, b| a + *b) / near.len() as f32 + (vec2(r1, r2) - Vec2::splat(0.5)) * area.sqrt()
            };
        }
        self.hover = None;
        self.drag = None;
        self.heat();
        self.arrange(local);
        if first && self.nodes.len() < 1500 {
            for _ in 0..220 {
                self.tick();
            }
            self.heat();
            self.alpha = 0.08;
        }
    }

    pub fn heat(&mut self) {
        self.alpha = self.alpha.max(0.3);
    }

    pub fn set_center(&mut self, id: &str) {
        if self.center_id != id {
            self.center_id = id.into();
            if self.arr == Arr::Rings {
                self.arrange(None);
            }
        }
    }

    pub fn set_arr(&mut self, a: Arr) {
        self.arr = a;
        self.follow = true;
        self.heat();
        self.arrange(None);
    }

    /// Rechnet die Zielplätze der gewählten Anordnung aus.
    pub fn arrange(&mut self, _local: Option<&str>) {
        self.clusters.clear();
        self.rings.clear();
        self.ticks.clear();
        self.hubs.clear();
        self.branches.clear();
        let n = self.nodes.len();
        if n == 0 {
            return;
        }
        match self.arr {
            Arr::Force => {}
            Arr::Galaxy => {
                let mut g: BTreeMap<String, Vec<usize>> = BTreeMap::new();
                for (i, x) in self.nodes.iter().enumerate() {
                    g.entry(x.group.clone()).or_default().push(i);
                }
                self.pack(g.into_iter().map(|(k, v)| (if k.is_empty() { "Ohne Ordner".into() } else { k }, v)).collect());
            }
            Arr::Islands => {
                // zusammenhängende Teile über Links finden
                let mut up: Vec<usize> = (0..n).collect();
                fn top(up: &mut [usize], mut i: usize) -> usize {
                    while up[i] != i {
                        up[i] = up[up[i]];
                        i = up[i];
                    }
                    i
                }
                for (a, b) in &self.links {
                    let (x, y) = (top(&mut up, *a), top(&mut up, *b));
                    up[x] = y;
                }
                let mut g: HashMap<usize, Vec<usize>> = HashMap::new();
                for i in 0..n {
                    let t = top(&mut up, i);
                    g.entry(t).or_default().push(i);
                }
                let (big, single): (Vec<_>, Vec<_>) = g.into_values().partition(|v| v.len() > 1);
                let mut groups: Vec<(String, Vec<usize>)> = big
                    .into_iter()
                    .map(|v| {
                        let hub = *v.iter().max_by(|a, b| self.nodes[**a].weight.total_cmp(&self.nodes[**b].weight).then(self.nodes[**b].id.cmp(&self.nodes[**a].id))).unwrap();
                        (format!("{} · {}", self.nodes[hub].label, v.len()), v)
                    })
                    .collect();
                if !single.is_empty() {
                    groups.push(("Ohne Verbindung".into(), single.into_iter().flatten().collect()));
                }
                self.pack(groups);
            }
            Arr::Tree => self.tree(),
            Arr::Rings => {
                let root = self.nodes.iter().position(|x| x.id == self.center_id).unwrap_or_else(|| (0..n).max_by(|a, b| self.nodes[*a].weight.total_cmp(&self.nodes[*b].weight)).unwrap());
                let mut adj = vec![vec![]; n];
                for (a, b) in &self.links {
                    adj[*a].push(*b);
                    adj[*b].push(*a);
                }
                let mut ang = vec![f32::NAN; n];
                let mut seen = vec![false; n];
                seen[root] = true;
                ang[root] = 0.0;
                self.nodes[root].to = Vec2::ZERO;
                let mut level = vec![root];
                let mut r = 0.0f32;
                loop {
                    let mut next = vec![];
                    for i in &level {
                        for j in &adj[*i] {
                            if !seen[*j] {
                                seen[*j] = true;
                                ang[*j] = ang[*i] + next.len() as f32 * 1e-4;
                                next.push(*j);
                            }
                        }
                    }
                    let last = next.is_empty();
                    if last {
                        next = (0..n).filter(|i| !seen[*i]).collect();
                        if next.is_empty() {
                            break;
                        }
                        r += 120.0;
                    } else {
                        next.sort_by(|a, b| ang[*a].total_cmp(&ang[*b]));
                    }
                    let c = next.len() as f32;
                    r = (r + 210.0).max(c * 92.0 / std::f32::consts::TAU);
                    self.rings.push(r);
                    for (k, i) in next.iter().enumerate() {
                        ang[*i] = (k as f32 + 0.5 * (self.rings.len() % 2) as f32) / c * std::f32::consts::TAU;
                        self.nodes[*i].to = Vec2::angled(ang[*i] - 1.2) * r;
                    }
                    if last {
                        break;
                    }
                    level = next;
                }
            }
            Arr::Time => {
                let mut ids: Vec<usize> = (0..n).filter(|i| self.nodes[*i].kind == Kind::Note).collect();
                ids.sort_by(|a, b| (self.nodes[*a].date, &self.nodes[*a].id).cmp(&(self.nodes[*b].date, &self.nodes[*b].id)));
                let half = ids.len() as f32 / 2.0;
                let mut month = String::new();
                for (k, i) in ids.iter().enumerate() {
                    let x = (k as f32 - half) * 84.0;
                    self.nodes[*i].to = vec2(x, 0.0);
                    if let Some(d) = chrono::DateTime::from_timestamp(self.nodes[*i].date, 0) {
                        let m = format!("{} {}", crate::MONTHS[chrono::Datelike::month0(&d) as usize], chrono::Datelike::year(&d));
                        if m != month {
                            self.ticks.push((x - 42.0, m.clone()));
                            month = m;
                        }
                    }
                }
                let (mut cx, y) = (-half * 84.0, 260.0);
                for i in 0..n {
                    if self.nodes[i].kind != Kind::Note {
                        self.nodes[i].to = vec2(cx, y);
                        cx += 84.0;
                    }
                }
            }
        }
    }

    /// Legt Gruppen als Kreise nebeneinander, die größte in die Mitte.
    fn pack(&mut self, mut groups: Vec<(String, Vec<usize>)>) {
        groups.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
        let mut placed: Vec<(Vec2, f32)> = vec![];
        for (name, mut ids) in groups {
            ids.sort_by(|a, b| self.nodes[*b].weight.total_cmp(&self.nodes[*a].weight).then(self.nodes[*a].id.cmp(&self.nodes[*b].id)));
            let r = 74.0 * (ids.len() as f32).sqrt() + 70.0;
            let mut t = 0.0f32;
            let c = loop {
                let c = Vec2::angled(t * GOLDEN) * 34.0 * t.sqrt();
                if placed.iter().all(|(p, q)| (*p - c).length() > q + r + 50.0) {
                    break c;
                }
                t += 1.0;
            };
            placed.push((c, r));
            for (k, i) in ids.iter().enumerate() {
                self.nodes[*i].to = c + Vec2::angled(k as f32 * GOLDEN) * 74.0 * (k as f32).sqrt();
            }
            let hue = self.nodes[ids[0]].hue;
            self.clusters.push((name, c, r, hue));
        }
    }

    /// Strahlenförmiger Baum: Mitte = Sammlung, Ringe = Ordnerebenen, außen die Notizen.
    fn tree(&mut self) {
        struct T {
            name: String,
            depth: usize,
            dirs: BTreeMap<String, usize>,
            leaves: Vec<usize>,
        }
        let mut t = vec![T { name: String::new(), depth: 0, dirs: BTreeMap::new(), leaves: vec![] }];
        for (i, x) in self.nodes.iter().enumerate() {
            let parts: Vec<String> = match x.kind {
                Kind::Tag => vec!["Schlagwörter".into()],
                Kind::Missing => vec!["Noch nicht angelegt".into()],
                _ => x.id.split('/').rev().skip(1).collect::<Vec<_>>().into_iter().rev().map(String::from).collect(),
            };
            let mut at = 0;
            for p in parts {
                at = match t[at].dirs.get(&p) {
                    Some(k) => *k,
                    None => {
                        let d = t[at].depth + 1;
                        t.push(T { name: p.clone(), depth: d, dirs: BTreeMap::new(), leaves: vec![] });
                        let k = t.len() - 1;
                        t[at].dirs.insert(p, k);
                        k
                    }
                };
            }
            t[at].leaves.push(i);
        }
        // Blätter je Ast und das erste Blatt (für die Farbe), von außen nach innen
        let mut count = vec![0usize; t.len()];
        let mut first = vec![None; t.len()];
        for k in (0..t.len()).rev() {
            count[k] = t[k].leaves.len() + t[k].dirs.values().map(|c| count[*c]).sum::<usize>();
            first[k] = t[k].leaves.first().copied().or_else(|| t[k].dirs.values().find_map(|c| first[*c]));
        }
        let deepest = (0..t.len()).filter(|k| !t[*k].leaves.is_empty()).map(|k| t[k].depth + 1).max().unwrap_or(1);
        let step = (count[0] as f32 * 70.0 / std::f32::consts::TAU / deepest as f32).max(230.0);
        let at = |d: usize, a: f32| Vec2::angled(a - std::f32::consts::FRAC_PI_2) * d as f32 * step;
        let mut todo = vec![(0usize, 0.0f32, std::f32::consts::TAU)];
        while let Some((k, a0, a1)) = todo.pop() {
            let me = at(t[k].depth, (a0 + a1) / 2.0);
            if k > 0 {
                self.hubs.push((t[k].name.clone(), me, first[k].and_then(|i| self.nodes[i].hue)));
            }
            let per = (a1 - a0) / count[k].max(1) as f32;
            let mut a = a0;
            for c in t[k].dirs.values() {
                let span = per * count[*c] as f32;
                self.branches.push((me, at(t[*c].depth, a + span / 2.0)));
                todo.push((*c, a, a + span));
                a += span;
            }
            let mut leaves = t[k].leaves.clone();
            leaves.sort_by(|x, y| self.nodes[*x].label.to_lowercase().cmp(&self.nodes[*y].label.to_lowercase()));
            for i in leaves {
                let p = at(t[k].depth + 1, a + per / 2.0);
                self.nodes[i].to = p;
                self.branches.push((me, p));
                a += per;
            }
        }
    }

    pub fn tick(&mut self) {
        // erst abkühlen, dann rechnen – wie im Original
        self.alpha += (self.alpha_to - self.alpha) * (1.0 - ALPHA_MIN.powf(1.0 / 300.0));
        if self.arr != Arr::Force {
            for n in &mut self.nodes {
                n.p = n.pin.unwrap_or(n.p + (n.to - n.p) * 0.11);
                n.v = Vec2::ZERO;
            }
            return;
        }
        // nur sichtbare Knoten rechnen mit (beim Abspielen kommen sie nach und nach dazu)
        let vis: Vec<usize> = (0..self.nodes.len()).filter(|i| self.nodes[*i].vis).collect();
        let mut at = vec![usize::MAX; self.nodes.len()];
        for (k, i) in vis.iter().enumerate() {
            at[*i] = k;
        }
        let links: Vec<(usize, usize)> = self.links.iter().map(|(s, t)| (at[*s], at[*t])).filter(|l| l.0.max(l.1) < usize::MAX).collect();
        let mut b: Vec<Body> = vis.iter().map(|i| Body { p: self.nodes[*i].p, v: self.nodes[*i].v }).collect();
        let f = Forces { center: curve(self.o.center), link: curve(self.o.link), dist: self.o.dist, repel: self.o.repel.powi(3).max(1.0) };
        physics::step(&mut b, &links, self.alpha, &f);
        for (i, x) in vis.into_iter().zip(b) {
            let n = &mut self.nodes[i];
            (n.p, n.v) = match n.pin {
                Some(p) => (p, Vec2::ZERO),
                None => (x.p, x.v),
            };
        }
    }

    fn size(&self, n: &Node) -> f32 {
        self.o.node * (3.0 * (n.weight + 1.0).sqrt()).min(30.0).max(8.0)
    }

    /// Zeichnet in `rect`; `free` ist der Teil, der nicht von Karten verdeckt ist.
    pub fn ui(&mut self, ui: &mut egui::Ui, rect: Rect, free: Rect, pal: &Pal, active: Option<&str>, mini: bool) -> Option<Event> {
        let id = ui.scope_id().with(("graph", mini));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let dt = ui.input(|i| i.stable_dt).min(0.05);
        let mut ev = None;

        if let Some(t) = &mut self.play {
            let dur = (self.nodes.len() as f32 * 0.12).clamp(3.0, 15.0);
            *t += dt / dur;
            let done = *t >= 1.0;
            let mut order: Vec<usize> = (0..self.nodes.len()).collect();
            order.sort_by_key(|i| (self.nodes[*i].kind != Kind::Note, self.nodes[*i].date));
            let show = (*t * self.nodes.len() as f32) as usize;
            for (k, i) in order.into_iter().enumerate() {
                let vis = done || k <= show;
                if vis && !self.nodes[i].vis {
                    self.nodes[i].fade = 0.0;
                    self.alpha = self.alpha.max(0.3);
                }
                self.nodes[i].vis = vis;
            }
            if done {
                self.play = None;
            }
        }
        let busy = self.alpha > ALPHA_MIN || self.alpha_to > 0.0 || self.play.is_some();
        if busy {
            self.acc = (self.acc + dt).min(0.05);
            while self.acc >= 1.0 / 60.0 {
                self.acc -= 1.0 / 60.0;
                self.tick();
            }
            ui.ctx().request_repaint();
        }

        // Kamera
        let mid = free.center();
        if self.follow && !self.nodes.is_empty() {
            let mut b = Rect::NOTHING;
            for n in self.nodes.iter().filter(|n| n.vis) {
                b.extend_with(n.p.to_pos2());
            }
            // Kreise, Ringe und Bögen gehören mit ins Bild
            for (_, c, r, _) in &self.clusters {
                b = b.union(Rect::from_center_size(c.to_pos2(), Vec2::splat(r * 2.0)));
            }
            if let Some(r) = self.rings.last() {
                b = b.union(Rect::from_center_size(Pos2::ZERO, Vec2::splat(r * 2.0)));
            }
            for (_, h, _) in &self.hubs {
                b.extend_with(h.to_pos2());
            }
            if self.arr == Arr::Time {
                b.min.y = b.min.y.min(-b.width() * 0.3);
            }
            // unten Platz für die Leiste lassen
            let dock = if mini { 0.0 } else { 78.0 };
            let pad = if mini { 90.0 } else { 120.0 };
            let s = (free.width() / (b.width() + pad)).min((free.height() - dock) / (b.height() + pad)).clamp(1.0 / 128.0, if mini { 0.9 } else { 1.15 });
            let b = b.translate(vec2(0.0, dock / 2.0 / s));
            let k = if self.scale == 0.5 && self.pan == Vec2::ZERO { 1.0 } else { 0.12 };
            let old = (self.scale, self.pan);
            self.scale += (s - self.scale) * k;
            self.pan += (-b.center().to_vec2() * self.scale - self.pan) * k;
            self.want = self.scale;
            if (old.0 - self.scale).abs() > 1e-4 || (old.1 - self.pan).length() > 0.2 {
                ui.ctx().request_repaint();
            }
        }
        if resp.hovered() {
            let (wheel, zoom) = ui.input(|i| {
                let w: f32 = i.events.iter().map(|e| match e {
                    egui::Event::MouseWheel { unit, delta, .. } => delta.y * match unit {
                        egui::MouseWheelUnit::Line => 1.0,
                        egui::MouseWheelUnit::Point => 1.0 / 120.0,
                        egui::MouseWheelUnit::Page => 5.0,
                    },
                    _ => 0.0,
                }).sum();
                (w, i.zoom_delta())
            });
            if wheel != 0.0 || zoom != 1.0 {
                self.follow = false;
                self.want = (self.want * 1.5f32.powf(wheel.clamp(-4.0, 4.0)) * if wheel == 0.0 { zoom } else { 1.0 }).clamp(1.0 / 128.0, 8.0);
                let p = resp.hover_pos().unwrap_or(mid);
                // Hineinzoomen folgt dem Zeiger, Herauszoomen der Mitte
                self.zoom_at = if self.want > self.scale { p - mid } else { Vec2::ZERO };
            }
        }
        if !self.follow && (self.want / self.scale - 1.0).abs() > 0.01 {
            let g = (self.zoom_at - self.pan) / self.scale;
            self.scale = self.scale * 0.85 + self.want * 0.15;
            self.pan = self.zoom_at - g * self.scale;
            ui.ctx().request_repaint();
        }
        let (scale, pan) = (self.scale, self.pan);
        let to = |p: Vec2| mid + pan + p * scale;
        let from = |p: Pos2| (p - mid - pan) / scale;
        let ns = scale.sqrt();

        // Zeiger
        let ptr = ui.input(|i| i.pointer.latest_pos()).filter(|p| rect.contains(*p) && (resp.hovered() || resp.dragged()));
        if self.drag.is_none() {
            self.hover = ptr.and_then(|p| {
                self.nodes.iter().enumerate().filter(|(_, n)| n.vis).map(|(i, n)| (i, (to(n.p) - p).length() - self.size(n) * ns)).filter(|x| x.1 < 5.0).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
            });
        }
        if resp.drag_started() {
            self.drag = self.hover;
        }
        if resp.dragged() {
            match self.drag {
                Some(i) => {
                    if let Some(p) = resp.interact_pointer_pos() {
                        self.nodes[i].pin = Some(from(p));
                        self.nodes[i].p = from(p);
                        self.alpha = self.alpha.max(0.3);
                        self.alpha_to = 0.3;
                        self.follow = false;
                    }
                }
                None => {
                    self.pan += resp.drag_delta();
                    self.follow = false;
                }
            }
        }
        if resp.drag_stopped() {
            if let Some(i) = self.drag.take() {
                self.nodes[i].pin = None;
            }
            self.alpha_to = 0.0;
        }
        if resp.double_clicked() && self.hover.is_none() {
            self.follow = true;
        }
        if self.hover.is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if let Some(i) = self.hover.filter(|_| resp.clicked() || resp.middle_clicked()) {
            let n = &self.nodes[i];
            ev = Some(Event::Open(if n.kind == Kind::Missing { n.label.clone() } else { n.id.clone() }, n.kind, resp.middle_clicked() || ui.input(|i| i.modifiers.command)));
        }

        // Hintergrund der Anordnung
        let settle = (1.0 - self.alpha * 3.0).clamp(0.0, 1.0);
        for (name, c, r, hue) in &self.clusters {
            let col = hue.map(|h| pal.hue(h)).unwrap_or(pal.muted);
            painter.circle(to(*c), *r * scale, col.gamma_multiply(0.05 * settle), Stroke::new(1.0, col.gamma_multiply(0.28 * settle)));
            if !mini {
                painter.text(to(*c - vec2(0.0, *r)) - vec2(0.0, 6.0), Align2::CENTER_BOTTOM, name, theme::disp(14.0), col.gamma_multiply(settle));
            }
        }
        for (i, r) in self.rings.iter().enumerate() {
            painter.circle_stroke(to(Vec2::ZERO), r * scale, Stroke::new(1.0, pal.line.gamma_multiply(settle)));
            if !mini {
                let t = if i == 0 { "1 Schritt".into() } else if i + 1 == self.rings.len() && self.nodes.iter().any(|n| n.weight == 0.0) { "nicht verbunden".into() } else { format!("{} Schritte", i + 1) };
                painter.text(to(vec2(0.0, -r)) - vec2(0.0, 3.0), Align2::CENTER_BOTTOM, t, theme::sans(11.5), pal.faint.gamma_multiply(settle));
            }
        }
        for (a, b) in &self.branches {
            painter.line_segment([to(*a), to(*b)], Stroke::new(1.0, pal.line.gamma_multiply(0.9 * settle)));
        }
        for (name, h, hue) in &self.hubs {
            let col = hue.map(|x| pal.hue(x)).unwrap_or(pal.muted).gamma_multiply(settle);
            painter.circle(to(*h), 5.0, pal.ground, Stroke::new(2.0, col));
            if !mini {
                // Beschriftung nach außen
                let out = if h.length() > 1.0 { *h / h.length() } else { vec2(0.0, -1.0) };
                let al = if out.x > 0.3 { Align2::LEFT_CENTER } else if out.x < -0.3 { Align2::RIGHT_CENTER } else if out.y < 0.0 { Align2::CENTER_BOTTOM } else { Align2::CENTER_TOP };
                painter.text(to(*h) + out * 10.0, al, name, theme::disp(13.5), col);
            }
        }
        if self.arr == Arr::Tree && !mini {
            painter.circle(to(Vec2::ZERO), 7.0, pal.accent.gamma_multiply(settle), Stroke::NONE);
        }
        for (x, m) in &self.ticks {
            let a = to(vec2(*x, 0.0));
            painter.line_segment([pos2(a.x, rect.top()), pos2(a.x, rect.bottom())], Stroke::new(1.0, pal.line.gamma_multiply(0.6 * settle)));
            if !mini {
                painter.text(pos2(a.x + 6.0, free.bottom() - 74.0), Align2::LEFT_BOTTOM, m, theme::disp(13.0), pal.muted.gamma_multiply(settle));
            }
        }

        // Hervorhebung
        let hl = self.drag.or(self.hover);
        let mut near = HashSet::new();
        if let Some(h) = hl {
            near.insert(h);
            for (a, b) in &self.links {
                if *a == h {
                    near.insert(*b);
                } else if *b == h {
                    near.insert(*a);
                }
            }
        }
        for (i, n) in self.nodes.iter_mut().enumerate() {
            let want = if hl.is_none() || near.contains(&i) { 1.0 } else { 0.2 };
            if (n.fade - want).abs() > 0.004 {
                n.fade = n.fade * 0.9 + want * 0.1;
                ui.ctx().request_repaint();
            }
        }
        let view = rect.expand(60.0);
        let base = pal.muted.lerp_to_gamma(pal.island, 0.45);
        for (a, b) in &self.links {
            let (na, nb) = (&self.nodes[*a], &self.nodes[*b]);
            if !na.vis || !nb.vis {
                continue;
            }
            let on = hl == Some(*a) || hl == Some(*b);
            let col = if on { pal.accent } else { base.gamma_multiply(if hl.is_some() { 0.2 } else { na.fade.min(nb.fade) * 0.8 }) };
            let st = Stroke::new(self.o.line * if on { 1.6 } else { 1.0 }, col);
            let (p, q) = (to(na.p), to(nb.p));
            if !view.intersects(Rect::from_two_pos(p, q)) && self.arr != Arr::Time {
                continue;
            }
            let d = q - p;
            let l = d.length();
            let (ra, rb) = (self.size(na) * ns, self.size(nb) * ns);
            if l < ra + rb {
                continue;
            }
            let u = d / l;
            match self.arr {
                Arr::Force => {
                    painter.line_segment([p + u * ra, q - u * rb], st);
                }
                _ => {
                    let bend = match self.arr {
                        Arr::Time if (na.p.y - nb.p.y).abs() < 60.0 => vec2(0.0, -(l * 0.75).min(rect.height() * 1.1)),
                        Arr::Rings | Arr::Tree => (to(Vec2::ZERO) - (p + d * 0.5)) * 0.25,
                        _ => vec2(-d.y, d.x) * 0.12,
                    };
                    let c = p + d * 0.5 + bend;
                    painter.add(egui::epaint::QuadraticBezierShape::from_points_stroke([p, c, q], false, Color32::TRANSPARENT, st));
                }
            }
            if self.o.arrows {
                let k = ((scale - 0.3) * 2.0).clamp(0.0, 1.0);
                let tip = q - u * (rb + 1.0);
                let s = 4.0 * self.o.line.sqrt() * 1.6;
                let nrm = vec2(-u.y, u.x) * s * 0.5;
                painter.add(egui::Shape::convex_polygon(vec![tip, tip - u * s * 1.5 + nrm, tip - u * s * 1.5 - nrm], pal.text.gamma_multiply(k * if hl.is_none() || on { 1.0 } else { 0.2 }), Stroke::NONE));
            }
        }
        let mut order: Vec<usize> = (0..self.nodes.len()).filter(|i| self.nodes[*i].vis && view.contains(to(self.nodes[*i].p))).collect();
        order.sort_by(|a, b| self.nodes[*a].weight.total_cmp(&self.nodes[*b].weight));
        for i in &order {
            let n = &self.nodes[*i];
            let is_active = active == Some(&n.id);
            let col = match n.kind {
                _ if Some(*i) == hl || is_active => pal.accent,
                Kind::Tag => pal.green(),
                Kind::File => pal.hue(2),
                Kind::Missing => pal.faint,
                Kind::Note => n.hue.map(|h| pal.hue(h)).unwrap_or(pal.muted),
            };
            let (p, r) = (to(n.p), self.size(n) * ns);
            if n.kind == Kind::Missing {
                painter.circle(p, r, pal.ground, Stroke::new(1.3, col.gamma_multiply(n.fade)));
                continue;
            }
            if pal.dark && r > 2.0 {
                painter.circle_filled(p, r * 2.1, col.gamma_multiply(0.07 * n.fade));
                painter.circle_filled(p, r * 1.5, col.gamma_multiply(0.09 * n.fade));
            }
            painter.circle_filled(p, r, col.gamma_multiply(n.fade));
            if is_active {
                painter.circle_stroke(p, r + 5.0, Stroke::new(1.5, pal.accent.gamma_multiply(n.fade)));
            }
        }
        // Beschriftung: Wichtiges zuerst, nichts überlappt
        let zoom_a = (scale.log2() + 1.0 - self.o.text_fade).clamp(0.0, 1.0);
        let mut taken: Vec<Rect> = vec![];
        let hubs = if mini { 7 } else { 26 };
        let forced: Vec<usize> = hl.into_iter().chain(order.iter().copied().filter(|i| active == Some(&self.nodes[*i].id))).collect();
        for (k, i) in forced.iter().copied().chain(order.iter().rev().copied().filter(|i| !forced.contains(i))).enumerate() {
            let n = &self.nodes[i];
            let must = forced.contains(&i);
            let a = if must || near.contains(&i) { 1.0 } else if k < hubs && self.o.text_fade < 2.0 { zoom_a.max(0.85) } else { zoom_a } * n.fade;
            if a < 0.05 {
                continue;
            }
            let size = if mini { 11.0 } else { (11.0 + self.size(n) / 5.0) * scale.sqrt().clamp(0.9, 1.6) };
            let max = if mini { 18 } else { 34 };
            let label = if n.label.chars().count() > max && !must { n.label.chars().take(max - 1).collect::<String>() + "…" } else { n.label.clone() };
            let col = if must { pal.text } else { pal.text.lerp_to_gamma(pal.muted, 0.35) }.gamma_multiply(a);
            let g = painter.layout_no_wrap(label, if must { theme::semi(size) } else { theme::sans(size) }, col);
            let top = to(n.p) + vec2(0.0, self.size(n) * ns + 5.0);
            if self.arr == Arr::Time && !must {
                // schräg gestellt passen alle Namen nebeneinander
                if scale * 84.0 > 15.0 {
                    painter.add(egui::epaint::TextShape::new(top + vec2(2.0, 0.0), g, col).with_angle(0.75));
                }
                continue;
            }
            // am Rand nach innen rücken statt abschneiden
            let half = g.size().x / 2.0;
            let x = if view.contains(top) && half * 2.0 + 8.0 < rect.width() { top.x.clamp(rect.left() + half + 4.0, rect.right() - half - 4.0) } else { top.x };
            let r = Rect::from_min_size(pos2(x - half, top.y), g.size());
            if !must && taken.iter().any(|t| t.intersects(r)) {
                continue;
            }
            taken.push(r.expand(2.0));
            painter.galley(r.min, g, col);
        }
        if self.nodes.is_empty() {
            painter.text(mid, Align2::CENTER_CENTER, "Hier erscheint dein Netz, sobald Notizen da sind.", theme::sans(13.0), pal.muted);
        }
        ev
    }
}

/// Kleiner, wiederholbarer Zufall
fn rnd(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995;
    x ^= x >> 15;
    x = x.wrapping_mul(0x85eb_ca6b);
    x ^= x >> 13;
    (x % 100_000) as f32 / 100_000.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linked_nodes_settle_near_link_distance() {
        let mk = |i: usize| Node { id: i.to_string(), kind: Kind::Note, label: String::new(), hue: None, group: String::new(), date: 0, p: vec2(i as f32 * 900.0, 0.0), v: Vec2::ZERO, to: Vec2::ZERO, pin: None, weight: 1.0, fade: 1.0, vis: true };
        let mut g = Graph { nodes: vec![mk(0), mk(1)], links: vec![(0, 1)], alpha: 1.0, ..Default::default() };
        for _ in 0..600 {
            g.tick();
        }
        let d = (g.nodes[0].p - g.nodes[1].p).length();
        assert!((200.0..320.0).contains(&d), "{d}");
        assert!((curve(0.5187) - 0.1).abs() < 0.001 && (curve(1.0) - 1.0).abs() < 1e-5 && curve(0.0).abs() < 1e-6);
    }
}
