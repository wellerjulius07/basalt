//! Freie Pinnwand im offenen Format „JSON Canvas“ (.canvas).
use crate::editor::{self, Env};
use crate::theme::{self, Pal};
use crate::vault::{self, Vault};
use crate::{Act, Where};
use eframe::egui::{self, Align2, Color32, CursorIcon, Id, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Vec2, pos2, vec2};
use egui_phosphor::regular as ico;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::time::Instant;

const TEXT: Vec2 = vec2(250.0, 60.0);
const FILE: Vec2 = vec2(400.0, 400.0);
const MIN: f32 = 50.0;
const SNAP: f32 = 15.0;
const HISTORY: usize = 100;

#[derive(Clone, PartialEq)]
struct Node {
    id: String,
    r: Rect,
    /// Originalfelder bleiben erhalten, auch unbekannte
    raw: Map<String, Value>,
}
#[derive(Clone, PartialEq)]
struct Edge {
    from: String,
    to: String,
    raw: Map<String, Value>,
}
#[derive(Clone, PartialEq, Default)]
struct Doc {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    rest: Map<String, Value>,
}

pub struct Canvas {
    pub path: String,
    doc: Doc,
    pan: Vec2,
    zoom: f32,
    want: f32,
    at: Vec2,
    fit: bool,
    sel: HashSet<String>,
    edge_sel: Option<usize>,
    edit: Option<String>,
    link: Option<(String, &'static str)>,
    drag: Option<(Doc, Vec2)>,
    marquee: Option<Pos2>,
    undo: Vec<Doc>,
    redo: Vec<Doc>,
    pub dirty: Option<Instant>,
    /// Datei war nicht lesbar und wird nicht überschrieben
    pub broken: Option<String>,
    disk: Vec<u8>,
}

impl Node {
    fn s(&self, k: &str) -> &str {
        self.raw.get(k).and_then(Value::as_str).unwrap_or("")
    }
    fn group(&self) -> bool {
        self.s("type") == "group"
    }
    fn side(&self, s: &str) -> Pos2 {
        match s {
            "top" => self.r.center_top(),
            "bottom" => self.r.center_bottom(),
            "left" => self.r.left_center(),
            _ => self.r.right_center(),
        }
    }
}
fn out_dir(s: &str) -> Vec2 {
    match s {
        "top" => vec2(0.0, -1.0),
        "bottom" => vec2(0.0, 1.0),
        "left" => vec2(-1.0, 0.0),
        _ => vec2(1.0, 0.0),
    }
}
fn color(c: &str, p: &Pal) -> Option<Color32> {
    Some(match c {
        "1" => p.hue(1),
        "2" => p.hue(6),
        "3" => p.hue(2),
        "4" => p.hue(4),
        "5" => p.hue(0),
        "6" => p.hue(5),
        _ => return Color32::from_hex(c).ok(),
    })
}
fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    format!("{:016x}", t.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ N.fetch_add(1, Ordering::Relaxed))
}

impl Doc {
    fn parse(b: &[u8]) -> Result<Doc, String> {
        if b.iter().all(u8::is_ascii_whitespace) {
            return Ok(Doc::default());
        }
        let v: Value = serde_json::from_slice(b).map_err(|e| e.to_string())?;
        let Value::Object(mut rest) = v else { return Err("kein Canvas".into()) };
        let mut take = |k: &str| match rest.remove(k) {
            Some(Value::Array(a)) => a,
            _ => vec![],
        };
        let (n, e) = (take("nodes"), take("edges"));
        let f = |m: &Map<String, Value>, k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0) as f32;
        let nodes = n.into_iter().filter_map(|x| match x {
            Value::Object(raw) => Some(Node { id: raw.get("id")?.as_str()?.into(), r: Rect::from_min_size(pos2(f(&raw, "x"), f(&raw, "y")), vec2(f(&raw, "width").max(MIN), f(&raw, "height").max(20.0))), raw }),
            _ => None,
        });
        let nodes = nodes.collect();
        let edges = e.into_iter().filter_map(|x| match x {
            Value::Object(raw) => Some(Edge { from: raw.get("fromNode")?.as_str()?.into(), to: raw.get("toNode")?.as_str()?.into(), raw }),
            _ => None,
        });
        let edges = edges.collect();
        Ok(Doc { nodes, edges, rest })
    }
    fn json(&self) -> String {
        let nodes: Vec<Value> = self.nodes.iter().map(|n| {
            let mut m = n.raw.clone();
            for (k, v) in [("x", n.r.left()), ("y", n.r.top()), ("width", n.r.width()), ("height", n.r.height())] {
                m.insert(k.into(), json!(v.round() as i64));
            }
            Value::Object(m)
        }).collect();
        let mut o = Map::new();
        o.insert("nodes".into(), nodes.into());
        o.insert("edges".into(), self.edges.iter().map(|e| Value::Object(e.raw.clone())).collect::<Vec<_>>().into());
        o.extend(self.rest.clone());
        serde_json::to_string_pretty(&Value::Object(o)).unwrap_or_default()
    }
    fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

impl Canvas {
    pub fn open(v: &Vault, path: &str) -> Self {
        let disk = std::fs::read(v.abs(path));
        let (doc, broken) = match disk.as_ref().map_err(|e| e.to_string()).and_then(|b| Doc::parse(b)) {
            Ok(d) => (d, None),
            Err(e) => (Doc::default(), Some(e)),
        };
        Canvas { path: path.into(), doc, pan: Vec2::ZERO, zoom: 1.0, want: 1.0, at: Vec2::ZERO, fit: true, sel: HashSet::new(), edge_sel: None, edit: None, link: None, drag: None, marquee: None, undo: vec![], redo: vec![], dirty: None, broken, disk: disk.unwrap_or_default() }
    }

    pub fn save(&mut self, v: &Vault) -> Result<Option<String>, String> {
        if self.dirty.take().is_none() || self.broken.is_some() {
            return Ok(None);
        }
        let p = v.abs(&self.path);
        let s = self.doc.json();
        // außerhalb geändert? Dann beide Fassungen behalten
        if std::fs::read(&p).is_ok_and(|b| b != self.disk && b != s.as_bytes()) {
            let stamp = chrono::Local::now().format("%H%M%S");
            let q = p.with_file_name(format!("{} (Konflikt {stamp}).canvas", vault::title(&self.path)));
            std::fs::write(q, &s).map_err(|e| e.to_string())?;
            self.broken = Some("Außerhalb geändert – bitte neu öffnen.".into());
            return Ok(Some(format!("„{}“ wurde außerhalb geändert. Deine Fassung liegt daneben als „Konflikt {stamp}“.", vault::title(&self.path))));
        }
        std::fs::write(&p, &s).map_err(|e| format!("Canvas konnte nicht gespeichert werden: {e}"))?;
        self.disk = s.into_bytes();
        Ok(None)
    }

    fn push(&mut self, old: Doc) {
        if old == self.doc {
            return;
        }
        self.undo.push(old);
        if self.undo.len() > HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty.get_or_insert_with(Instant::now);
    }
    pub fn step(&mut self, back: bool) {
        let (a, b) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        if let Some(d) = a.pop() {
            b.push(std::mem::replace(&mut self.doc, d));
            self.dirty.get_or_insert_with(Instant::now);
            self.edit = None;
        }
    }
    fn change(&mut self, f: impl FnOnce(&mut Doc)) {
        let old = self.doc.clone();
        f(&mut self.doc);
        self.push(old);
    }
    fn add(&mut self, c: Pos2, size: Vec2, kind: &str, key: &str, val: &str) -> String {
        let id = new_id();
        let r = Rect::from_center_size(c, size);
        let r = Rect::from_min_size((r.min / 20.0).round() * 20.0, size);
        let mut raw = Map::new();
        raw.insert("id".into(), json!(id));
        raw.insert("type".into(), json!(kind));
        raw.insert(key.into(), json!(val));
        let n = Node { id: id.clone(), r, raw };
        let group = kind == "group";
        self.change(|d| if group { d.nodes.insert(0, n) } else { d.nodes.push(n) });
        self.sel = HashSet::from([id.clone()]);
        id
    }
    pub fn add_file(&mut self, p: &str, at: Option<Pos2>) {
        let c = at.unwrap_or((-self.pan / self.zoom).to_pos2());
        self.add(c, if vault::is_image(p) { vec2(320.0, 240.0) } else { FILE }, "file", "file", p);
    }

    fn raster(&self) -> f32 {
        let z = self.zoom.log2();
        if z < -3.3 { 160.0 } else if z < -2.16 { 80.0 } else if z < -0.91 { 40.0 } else { 20.0 }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, rect: Rect, v: &Vault, p: &Pal, size: f32, acts: &mut Vec<Act>) {
        let id = Id::unique(("canvas", &self.path));
        let bg = ui.interact(rect, id, Sense::click_and_drag());
        let ctx = ui.ctx().clone();
        let mid = rect.center();
        if self.fit && rect.width() > 50.0 {
            self.fit = false;
            let mut b = Rect::NOTHING;
            for n in &self.doc.nodes {
                b = b.union(n.r);
            }
            if b.is_positive() {
                self.zoom = (rect.width() / (b.width() + 120.0)).min(rect.height() / (b.height() + 180.0)).clamp(0.0625, 1.0);
                self.pan = -b.center().to_vec2() * self.zoom;
            } else {
                (self.zoom, self.pan) = (1.0, Vec2::ZERO);
            }
            self.want = self.zoom;
        }
        // Rad zoomt zum Zeiger, zwei Finger bzw. Umschalt schieben
        let over = ctx.input(|i| i.pointer.hover_pos()).filter(|q| rect.contains(*q) && ctx.layer_id_at(*q) == Some(ui.layer_id()));
        if let Some(q) = over {
            let (w, pinch, sh, d) = ui.input(|i| {
                let w: f32 = i.events.iter().map(|e| if let egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta, .. } = e { delta.y } else { 0.0 }).sum();
                (w, i.zoom_delta(), i.modifiers.shift, i.smooth_scroll_delta())
            });
            if pinch != 1.0 || w != 0.0 && !sh {
                self.want = (self.want * if pinch != 1.0 { pinch } else { 2f32.powf(w * 0.25) }).clamp(0.0625, 2.0);
                self.at = q - mid;
            } else if d != Vec2::ZERO && (w == 0.0 && (self.want - self.zoom).abs() < 1e-3 || sh) {
                self.pan += d;
            }
        }
        if (self.want - self.zoom).abs() > 1e-3 {
            let g = (self.at - self.pan) / self.zoom;
            self.zoom += (self.want - self.zoom) * 0.3;
            self.pan = self.at - g * self.zoom;
            ctx.request_repaint();
        }
        let (z, pan) = (self.zoom, self.pan);
        let to = |q: Pos2| mid + pan + q.to_vec2() * z;
        let from = |q: Pos2| ((q - mid - pan) / z).to_pos2();
        let tr = |r: Rect| Rect::from_min_max(to(r.min), to(r.max));
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(rect).id_salt(id));
        ui.set_clip_rect(rect.intersect(ui.clip_rect()));
        let ui = &mut ui;

        // Punktraster
        let g = self.raster() * z;
        if g > 7.0 {
            let o = mid + pan;
            let (x0, y0) = (((rect.left() - o.x) / g).ceil() as i32, ((rect.top() - o.y) / g).ceil() as i32);
            let mut dots = vec![];
            for i in 0..(rect.width() / g) as i32 + 1 {
                for j in 0..(rect.height() / g) as i32 + 1 {
                    dots.push(Shape::circle_filled(pos2(o.x + (x0 + i) as f32 * g, o.y + (y0 + j) as f32 * g), 1.0, p.line));
                }
            }
            ui.painter().extend(dots);
        }

        // Pfeile
        let mut hit_edge = None;
        let ptr = over.filter(|_| self.drag.is_none());
        let draw = |q: &egui::Painter, a: Pos2, sa: &str, b: Pos2, sb: &str, st: Stroke, tip: bool| -> Vec<Pos2> {
            let k = ((b - a).length() * 0.45).clamp(30.0 * z, 260.0 * z);
            let bez = egui::epaint::CubicBezierShape::from_points_stroke([a, a + out_dir(sa) * k, b + out_dir(sb) * k, b], false, Color32::TRANSPARENT, st);
            let pts = bez.flatten(Some(0.5));
            q.add(bez);
            if tip {
                let (d, s) = (-out_dir(sb), 9.0 * z.max(0.5));
                let n = vec2(-d.y, d.x) * s * 0.55;
                q.add(Shape::convex_polygon(vec![b, b - d * s + n, b - d * s - n], st.color, Stroke::NONE));
            }
            pts
        };
        for (i, e) in self.doc.edges.iter().enumerate() {
            let (Some(a), Some(b)) = (self.doc.node(&e.from), self.doc.node(&e.to)) else { continue };
            let g = |k: &str, d: &'static str| e.raw.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
            let (sa, sb) = (g("fromSide", "right"), g("toSide", "left"));
            let on = self.edge_sel == Some(i);
            let c = color(&g("color", ""), p).unwrap_or(p.muted);
            let pts = draw(ui.painter(), to(a.side(&sa)), &sa, to(b.side(&sb)), &sb, Stroke::new(if on { 3.0 } else { 2.0 }, if on { p.accent } else { c }), g("toEnd", "arrow") == "arrow");
            if let Some(q) = ptr {
                if pts.iter().any(|x| (*x - q).length() < 9.0) || pts.windows(2).any(|w| seg(q, w[0], w[1]) < 7.0) {
                    hit_edge = Some(i);
                }
            }
            let label = g("label", "");
            if !label.is_empty() {
                let m = pts[pts.len() / 2];
                let gl = ui.painter().layout_no_wrap(label, theme::sans(13.0 * z.max(0.6)), p.text);
                let r = Rect::from_center_size(m, gl.size() + vec2(12.0, 6.0));
                ui.painter().rect_filled(r, 6, p.island);
                ui.painter().galley(r.min + vec2(6.0, 3.0), gl, p.text);
            }
        }

        // Karten
        let mods = ui.input(|i| i.modifiers);
        let ids: Vec<String> = self.doc.nodes.iter().map(|n| n.id.clone()).collect();
        let mut hovered = None;
        for nid in &ids {
            let Some(n) = self.doc.node(nid).cloned() else { continue };
            let r = tr(n.r);
            if !r.expand(30.0).intersects(rect) {
                continue;
            }
            let sel = self.sel.contains(nid);
            let col = color(n.s("color"), p);
            let grab = if n.group() { Rect::from_min_size(r.min - vec2(0.0, 26.0 * z), vec2(r.width(), 34.0 * z)) } else { r };
            let editing = self.edit.as_ref() == Some(nid);
            let rs = ui.interact(grab, id.with(nid), if editing { Sense::hover() } else { Sense::click_and_drag() });
            if ptr.is_some_and(|q| r.expand(10.0).contains(q)) && !n.group() {
                hovered = Some(n.clone());
            }
            let q = ui.painter();
            let edge = Stroke::new(if sel { 2.0 } else { 1.0 }, if sel { p.accent } else { col.map(|c| c.gamma_multiply(0.7)).unwrap_or(p.line) });
            if n.group() {
                let c = col.unwrap_or(p.muted);
                q.rect(r, 12.0 * z, c.gamma_multiply(0.06), if sel { edge } else { Stroke::new(1.0, c.gamma_multiply(0.5)) }, StrokeKind::Inside);
                if !editing {
                    q.text(r.min + vec2(4.0, -5.0) * z, Align2::LEFT_BOTTOM, n.s("label"), theme::disp((16.0 * z).max(9.0)), c);
                }
            } else {
                let fill = col.map(|c| p.tint(c, 0.14)).unwrap_or(p.island);
                q.rect(r, 10.0 * z, fill, edge, StrokeKind::Inside);
            }
            let pad = 14.0 * z;
            let inner = r.shrink(pad);
            if editing {
                let key = if n.group() { "label" } else { "text" };
                let mut t = n.s(key).to_string();
                let tid = id.with((nid, "edit"));
                let er = if n.group() { grab } else { inner };
                let mut c = ui.new_child(egui::UiBuilder::new().max_rect(er).id_salt(nid));
                c.set_clip_rect(er.expand(4.0).intersect(ui.clip_rect()));
                let te = if n.group() { egui::TextEdit::singleline(&mut t).font(theme::disp(16.0 * z)) } else { egui::TextEdit::multiline(&mut t).font(theme::sans(size * z)) };
                let o = te.id(tid).frame(egui::Frame::NONE).desired_width(er.width()).margin(egui::Margin::ZERO).show(&mut c);
                if o.response.response.changed() {
                    let need = o.galley.size().y / z + 30.0;
                    if let Some(m) = self.doc.nodes.iter_mut().find(|m| m.id == *nid) {
                        m.raw.insert(key.into(), json!(t));
                        if !m.group() && m.r.height() < need {
                            m.r.max.y = m.r.min.y + need;
                        }
                    }
                    self.dirty.get_or_insert_with(Instant::now);
                }
                if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || bg.clicked() {
                    self.edit = None;
                    if let Some((old, _)) = self.drag.take() {
                        self.push(old);
                    }
                } else {
                    ctx.memory_mut(|m| m.request_focus(tid));
                }
                continue;
            }
            if !n.group() {
                self.content(ui, &n, r, inner, z, v, p, size);
            }
            if rs.hovered() {
                ctx.set_cursor_icon(if rs.dragged() { CursorIcon::Grabbing } else { CursorIcon::Grab });
            }
            if rs.clicked() || rs.drag_started() && !sel {
                if self.edit.take().is_some() {
                    if let Some((old, _)) = self.drag.take() {
                        self.push(old);
                    }
                }
                if !mods.shift && !(mods.command && rs.clicked()) {
                    self.sel.clear();
                }
                if mods.shift && sel {
                    self.sel.remove(nid);
                } else {
                    self.sel.insert(nid.clone());
                }
                self.edge_sel = None;
                if mods.command && n.s("type") == "file" {
                    acts.push(Act::Open(n.s("file").into(), Where::Tab));
                }
            }
            if rs.double_clicked() {
                match n.s("type") {
                    "file" => acts.push(Act::Open(n.s("file").into(), Where::Tab)),
                    "link" => acts.push(Act::Url(n.s("url").into())),
                    _ => {
                        self.edit = Some(nid.clone());
                        self.drag = Some((self.doc.clone(), Vec2::ZERO));
                    }
                }
            }
            if rs.drag_started() {
                self.drag = Some((self.doc.clone(), Vec2::ZERO));
            }
            if rs.dragged() {
                self.move_sel(nid, rs.drag_delta() / z, mods.shift, ui, &tr, p);
            }
            if rs.drag_stopped() {
                if let Some((old, _)) = self.drag.take() {
                    self.push(old);
                }
            }
            // Größe ändern
            if sel {
                let h = Rect::from_center_size(r.right_bottom(), Vec2::splat(18.0));
                let rz = ui.interact(h, id.with((nid, "ecke")), Sense::drag()).on_hover_cursor(CursorIcon::ResizeNwSe);
                ui.painter().circle(r.right_bottom() - Vec2::splat(4.0), 4.0, p.accent, Stroke::new(1.5, p.island));
                if rz.drag_started() {
                    self.drag = Some((self.doc.clone(), Vec2::ZERO));
                }
                if let (true, Some(q), Some((old, _))) = (rz.dragged(), rz.interact_pointer_pos(), &self.drag) {
                    let _ = old;
                    let s = self.raster();
                    let q = from(q);
                    if let Some(m) = self.doc.nodes.iter_mut().find(|m| m.id == *nid) {
                        m.r.max = pos2((q.x / s).round() * s, (q.y / s).round() * s).max(m.r.min + Vec2::splat(MIN));
                    }
                }
                if rz.drag_stopped() {
                    if let Some((old, _)) = self.drag.take() {
                        self.push(old);
                    }
                }
            }
        }

        // Verbindung ziehen
        if let Some(n) = hovered.filter(|_| self.link.is_none() && self.edit.is_none() && self.drag.is_none()) {
            for s in ["top", "right", "bottom", "left"] {
                let c = to(n.side(s));
                let rs = ui.interact(Rect::from_center_size(c, Vec2::splat(20.0)), id.with((&n.id, s)), Sense::drag()).on_hover_cursor(CursorIcon::Crosshair);
                ui.painter().circle(c, if rs.hovered() { 7.0 } else { 4.5 }, p.accent, Stroke::new(2.0, p.island));
                if rs.drag_started() {
                    self.link = Some((n.id.clone(), s));
                }
            }
        }
        if let Some((a, s)) = self.link.clone() {
            let q = ctx.input(|i| i.pointer.latest_pos()).unwrap_or(mid);
            let goal = self.doc.nodes.iter().rev().find(|n| !n.group() && n.id != a && tr(n.r).expand(14.0).contains(q)).cloned();
            let near = |n: &Node| ["top", "right", "bottom", "left"].into_iter().min_by(|x, y| (to(n.side(x)) - q).length().total_cmp(&(to(n.side(y)) - q).length())).unwrap();
            if let Some(n) = self.doc.node(&a) {
                let (b, sb) = goal.as_ref().map_or((q, if s == "left" { "right" } else { "left" }), |g| (to(g.side(near(g))), near(g)));
                draw(ui.painter(), to(n.side(s)), s, b, sb, Stroke::new(2.5, p.accent), true);
            }
            ctx.request_repaint();
            if !ctx.input(|i| i.pointer.any_down()) {
                self.link = None;
                let (b, sb) = match goal {
                    Some(g) => (g.id.clone(), near(&g)),
                    None => (self.add(from(q), TEXT, "text", "text", ""), if s == "left" { "right" } else { "left" }),
                };
                let raw = json!({"id": new_id(), "fromNode": a, "fromSide": s, "toNode": b, "toSide": sb});
                if let Value::Object(raw) = raw {
                    self.change(|d| d.edges.push(Edge { from: a, to: b, raw }));
                }
            }
        }

        // Hintergrund: schieben, Rahmen ziehen, Karte anlegen
        if bg.drag_started() && mods.shift {
            self.marquee = bg.interact_pointer_pos();
        }
        if let Some(a) = self.marquee {
            if let Some(q) = bg.interact_pointer_pos() {
                let r = Rect::from_two_pos(a, q);
                ui.painter().rect(r, 4, p.accent.gamma_multiply(0.1), Stroke::new(1.0, p.accent), StrokeKind::Inside);
                self.sel = self.doc.nodes.iter().filter(|n| r.intersects(tr(n.r))).map(|n| n.id.clone()).collect();
            }
            if bg.drag_stopped() {
                self.marquee = None;
            }
        } else if bg.dragged() {
            self.pan += bg.drag_delta();
        }
        if bg.clicked() {
            self.edit = None;
            self.sel.clear();
            self.edge_sel = hit_edge;
        }
        if bg.double_clicked() {
            if let Some(q) = bg.interact_pointer_pos() {
                let n = self.add(from(q), TEXT, "text", "text", "");
                self.edit = Some(n);
                self.drag = Some((self.doc.clone(), Vec2::ZERO));
            }
        }
        if let Some(f) = bg.dnd_release_payload::<String>() {
            if !v.folders.contains(&*f) {
                self.add_file(&f, over.map(from));
            }
        }
        let typing = ctx.memory(|m| m.focused().is_some());
        if !typing && self.edit.is_none() && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            self.remove();
        }
        if self.doc.nodes.is_empty() {
            let t = self.broken.as_ref().map(|e| format!("Diese Datei lässt sich nicht lesen und bleibt unverändert.\n{e}")).unwrap_or("Doppelklick legt eine Karte an. Notizen kannst du aus der Leiste hierher ziehen.".into());
            ui.painter().text(mid, Align2::CENTER_CENTER, t, theme::sans(14.0), p.muted);
        }
        self.bar(ui, rect, p);
    }

    fn remove(&mut self) {
        let (s, e) = (std::mem::take(&mut self.sel), self.edge_sel.take());
        self.change(|d| {
            if let Some(e) = e.filter(|e| *e < d.edges.len()) {
                d.edges.remove(e);
            }
            d.nodes.retain(|n| !s.contains(&n.id));
            d.edges.retain(|x| !s.contains(&x.from) && !s.contains(&x.to));
        });
    }

    fn move_sel(&mut self, lead: &str, d: Vec2, free: bool, ui: &egui::Ui, tr: &dyn Fn(Rect) -> Rect, p: &Pal) {
        let Some((old, sum)) = &mut self.drag else { return };
        *sum += d;
        // Gruppen nehmen ihren Inhalt mit
        let mut mv = self.sel.clone();
        for g in old.nodes.iter().filter(|n| n.group() && self.sel.contains(&n.id)) {
            mv.extend(old.nodes.iter().filter(|n| g.r.contains_rect(n.r)).map(|n| n.id.clone()));
        }
        let Some(l) = old.node(lead).map(|n| n.r) else { return };
        let z = self.zoom;
        let step = if z.log2() < -3.3 { 160.0 } else if z.log2() < -2.16 { 80.0 } else if z.log2() < -0.91 { 40.0 } else { 20.0 };
        let mut goal = l.min + *sum;
        if !free {
            goal = pos2((goal.x / step).round() * step, (goal.y / step).round() * step);
            // an Kanten anderer Karten einrasten
            for o in old.nodes.iter().filter(|n| !mv.contains(&n.id)) {
                for (a, b) in [(o.r.left(), 0.0), (o.r.center().x, l.width() / 2.0), (o.r.right(), l.width())] {
                    if (l.left() + sum.x + b - a).abs() < SNAP.min(step / 2.0) / z.max(0.5) {
                        goal.x = a - b;
                        let q = tr(Rect::from_min_max(pos2(a, o.r.top().min(goal.y)), pos2(a, o.r.bottom().max(goal.y + l.height()))));
                        ui.painter().vline(q.left(), q.y_range(), Stroke::new(1.0, p.accent));
                    }
                }
                for (a, b) in [(o.r.top(), 0.0), (o.r.center().y, l.height() / 2.0), (o.r.bottom(), l.height())] {
                    if (l.top() + sum.y + b - a).abs() < SNAP.min(step / 2.0) / z.max(0.5) {
                        goal.y = a - b;
                        let q = tr(Rect::from_min_max(pos2(o.r.left().min(goal.x), a), pos2(o.r.right().max(goal.x + l.width()), a)));
                        ui.painter().hline(q.x_range(), q.top(), Stroke::new(1.0, p.accent));
                    }
                }
            }
        }
        let d = goal - l.min;
        for n in &mut self.doc.nodes {
            if mv.contains(&n.id) {
                if let Some(o) = old.node(&n.id) {
                    n.r = o.r.translate(d);
                }
            }
        }
    }

    fn content(&self, ui: &mut egui::Ui, n: &Node, r: Rect, inner: Rect, z: f32, v: &Vault, p: &Pal, size: f32) {
        let file = n.s("file");
        let mut c = ui.new_child(egui::UiBuilder::new().max_rect(inner).id_salt((&n.id, "inhalt")));
        c.set_clip_rect(r.shrink(2.0).intersect(ui.clip_rect()));
        // sehr klein: nur der Titel, wie im Original unterhalb der Zoomgrenze
        let tiny = z.log2() < -1.7;
        match n.s("type") {
            "text" if tiny => {
                c.painter().rect_filled(Rect::from_center_size(inner.center(), vec2(inner.width() * 0.8, 3.0)), 1, p.faint);
            }
            "text" => {
                editor::paint_text(&c, inner.min, inner.width(), n.s("text"), &Env { pal: p, size: size * z, vault: v, path: &self.path });
            }
            "file" if vault::is_image(file) => editor::image(v, file).corner_radius(10.0 * z).paint_at(&c, r.shrink(1.0)),
            "file" => {
                let col = v.hue(file).map(|h| p.hue(h)).unwrap_or(p.muted);
                let q = c.painter();
                q.circle_filled(inner.min + vec2(5.0, 11.0) * z, 4.5 * z, col);
                q.text(inner.min + vec2(17.0, 11.0) * z, Align2::LEFT_CENTER, vault::title(file), theme::disp((if tiny { 46.0 } else { 17.0 }) * z), p.text);
                match v.notes.get(file) {
                    Some(note) if !tiny => {
                        let t: String = note.text[note.meta.body..].trim_start().chars().take(1500).collect();
                        editor::paint_text(&c, inner.min + vec2(0.0, 32.0) * z, inner.width(), &t, &Env { pal: p, size: size * z * 0.92, vault: v, path: file });
                    }
                    None => {
                        q.text(inner.min + vec2(0.0, 34.0) * z, Align2::LEFT_TOP, "Diese Datei gibt es nicht mehr.", theme::sans(13.0 * z), p.faint);
                    }
                    _ => {}
                }
            }
            "link" => {
                c.painter().text(inner.min, Align2::LEFT_TOP, format!("{}  {}", ico::LINK, n.s("url")), theme::sans(size * z), p.accent);
            }
            _ => {}
        }
    }

    fn bar(&mut self, ui: &mut egui::Ui, rect: Rect, p: &Pal) {
        let id = Id::unique(("canvasleiste", &self.path));
        egui::Area::new(id).order(egui::Order::Middle).pivot(Align2::CENTER_BOTTOM).fixed_pos(rect.center_bottom() - vec2(0.0, 16.0)).show(ui.ctx(), |ui| {
            egui::Frame::new().fill(p.island).stroke(Stroke::new(1.0, p.line)).corner_radius(12).shadow(p.shadow()).inner_margin(6).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let c = (-self.pan / self.zoom).to_pos2();
                    if ui.button(format!("{} Karte", ico::NOTE_PENCIL)).on_hover_text("Textkarte in die Mitte legen").clicked() {
                        let n = self.add(c, TEXT, "text", "text", "");
                        self.edit = Some(n);
                        self.drag = Some((self.doc.clone(), Vec2::ZERO));
                    }
                    if ui.button(format!("{} Gruppe", ico::BOUNDING_BOX)).on_hover_text("Rahmen um die Auswahl oder in die Mitte").clicked() {
                        let mut b = Rect::NOTHING;
                        for n in self.doc.nodes.iter().filter(|n| self.sel.contains(&n.id)) {
                            b = b.union(n.r);
                        }
                        let (c, s) = if b.is_positive() { (b.center(), b.size() + Vec2::splat(60.0)) } else { (c, vec2(420.0, 300.0)) };
                        self.add(c, s, "group", "label", "Gruppe");
                    }
                    if ui.button(ico::CORNERS_OUT).on_hover_text("Alles zeigen").clicked() {
                        self.fit = true;
                    }
                    if ui.add_enabled(!self.undo.is_empty(), egui::Button::new(ico::ARROW_LEFT)).on_hover_text("Rückgängig (Strg+Z)").clicked() {
                        self.step(true);
                    }
                    if ui.add_enabled(!self.redo.is_empty(), egui::Button::new(ico::ARROW_RIGHT)).on_hover_text("Wiederholen (Strg+Y)").clicked() {
                        self.step(false);
                    }
                    if !self.sel.is_empty() || self.edge_sel.is_some() {
                        ui.separator();
                        for k in ["", "1", "2", "3", "4", "5", "6"] {
                            let (r, rs) = ui.allocate_exact_size(Vec2::splat(22.0), Sense::click());
                            let c = color(k, p);
                            ui.painter().circle(r.center(), if rs.hovered() { 8.5 } else { 7.0 }, c.unwrap_or(Color32::TRANSPARENT), Stroke::new(1.5, c.unwrap_or(p.faint)));
                            if rs.on_hover_text(if k.is_empty() { "Ohne Farbe" } else { "Färben" }).clicked() {
                                let (s, e) = (self.sel.clone(), self.edge_sel);
                                self.change(|d| {
                                    let set = |m: &mut Map<String, Value>| if k.is_empty() { m.remove("color"); } else { m.insert("color".into(), json!(k)); };
                                    d.nodes.iter_mut().filter(|n| s.contains(&n.id)).for_each(|n| set(&mut n.raw));
                                    if let Some(x) = e.and_then(|e| d.edges.get_mut(e)) {
                                        set(&mut x.raw);
                                    }
                                });
                            }
                        }
                        if ui.button(ico::TRASH).on_hover_text("Entfernen (Entf)").clicked() {
                            self.remove();
                        }
                    }
                });
            });
        });
    }
}

fn seg(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let d = b - a;
    let t = ((p - a).dot(d) / d.length_sq().max(1e-6)).clamp(0.0, 1.0);
    (a + d * t - p).length()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_unknown_fields() {
        let s = r#"{"nodes":[{"id":"a","type":"text","text":"x","x":10,"y":-20,"width":250,"height":60,"neu":{"k":1}},{"id":"b","type":"file","file":"N.md","x":0,"y":0,"width":400,"height":400}],"edges":[{"id":"e","fromNode":"a","toNode":"b","toEnd":"none"}],"meta":7}"#;
        let d = Doc::parse(s.as_bytes()).unwrap();
        let back: Value = serde_json::from_str(&d.json()).unwrap();
        assert_eq!(back, serde_json::from_str::<Value>(s).unwrap());
        assert!(Doc::parse(b"").unwrap().nodes.is_empty());
        assert!(Doc::parse(b"[1]").is_err());
    }
}
