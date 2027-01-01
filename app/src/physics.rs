//! Kraftrechnung des Graphen, nach den Regeln des kompilierten Physik-Moduls (siehe MECHANICS.md).
use eframe::egui::Vec2;

const THETA2: f32 = 0.81;
/// gilt für das Quadrat des Abstands
const NEAR2: f32 = 30.0;
const RADIUS: f32 = 60.0;
const COLLIDE: f32 = 0.5;
pub const KEEP: f32 = 0.6;

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub p: Vec2,
    pub v: Vec2,
}

pub struct Forces {
    pub center: f32,
    pub link: f32,
    pub dist: f32,
    pub repel: f32,
}

/// Raster-Pyramide: grob nach fein, jede Zelle mit Summe und Anzahl
struct Grid {
    min: Vec2,
    size: Vec2,
    levels: Vec<(usize, Vec<(Vec2, f32)>)>,
    items: Vec<Vec<u32>>,
}

impl Grid {
    fn new(b: &[Body]) -> Grid {
        let (mut lo, mut hi) = (b[0].p, b[0].p);
        for x in b {
            lo = lo.min(x.p);
            hi = hi.max(x.p);
        }
        // Seitenlänge: halbe kleinste Zweierpotenz, deren Quadrat die Knotenzahl fasst
        let mut side = 1;
        while side * side < b.len() {
            side *= 2;
        }
        side = (side / 2).max(1);
        let size = hi - lo;
        let step = |s: f32| if s == 0.0 { 1.0 } else { s / side as f32 };
        let cell = |x: f32, s: f32| ((x / step(s)).floor().max(0.0) as usize).min(side - 1);
        let mut fine = vec![(Vec2::ZERO, 0.0); side * side];
        let mut items = vec![vec![]; side * side];
        for (i, x) in b.iter().enumerate() {
            let k = cell(x.p.x - lo.x, size.x) * side + cell(x.p.y - lo.y, size.y);
            fine[k].0 += x.p;
            fine[k].1 += 1.0;
            items[k].push(i as u32);
        }
        let mut levels = vec![(side, fine)];
        while levels[0].0 > 1 {
            let (s, f) = &levels[0];
            let h = s / 2;
            let mut up = vec![(Vec2::ZERO, 0.0); h * h];
            for (k, c) in f.iter().enumerate() {
                let u = &mut up[k / s / 2 * h + k % s / 2];
                u.0 += c.0;
                u.1 += c.1;
            }
            levels.insert(0, (h, up));
        }
        Grid { min: lo, size, levels, items }
    }

    /// Summe von Richtung × Anzahl / Abstand² über alle anderen Knoten
    fn pull(&self, b: &[Body], i: usize) -> Vec2 {
        let mut f = Vec2::ZERO;
        let p = b[i].p;
        let mut todo = vec![(0usize, 0usize, 0usize, self.size.max_elem())];
        while let Some((l, x, y, w)) = todo.pop() {
            let (side, cells) = &self.levels[l];
            let (sum, n) = cells[x * side + y];
            if n == 0.0 {
                continue;
            }
            let mut d = sum / n - p;
            let mut l2 = d.length_sq();
            if w * w / THETA2 < l2 {
                // weit weg: die ganze Zelle zählt als ein Punkt
                for a in [&mut d.x, &mut d.y] {
                    if *a == 0.0 {
                        *a = 0.5;
                        l2 += 0.25;
                    }
                }
                if l2 < NEAR2 {
                    l2 = (l2 * NEAR2).sqrt();
                }
                f += d * (n / l2);
            } else if l + 1 < self.levels.len() {
                todo.extend([(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, c)| (l + 1, x * 2 + a, y * 2 + c, w / 2.0)));
            } else {
                for j in self.items[x * side + y].iter().map(|j| *j as usize).filter(|j| *j != i) {
                    let mut d = b[j].p - p;
                    if d == Vec2::ZERO {
                        // deckungsgleich: das Original dreht sich hier endlos im Kreis
                        d = Vec2::angled((i + 2 * j) as f32);
                    }
                    // eigene Sicherung: unter 1 Punkt Abstand wächst die Kraft nicht weiter
                    f += d / d.length_sq().max(d.length());
                }
            }
        }
        f
    }

    fn collide(&self, b: &mut [Body], i: usize) {
        let r = RADIUS * 2.0;
        // die Lage von i bleibt während der Runde fest
        let q = b[i].p + b[i].v;
        let side = self.levels.last().map_or(1, |l| l.0);
        let step = self.size / side as f32;
        let span = |q: f32, lo: f32, s: f32| {
            let hit = move |k: &usize| q + r >= lo + *k as f32 * s && q - r <= lo + (*k + 1) as f32 * s;
            let from = if s > 0.0 { (((q - r - lo) / s).floor() - 1.0).clamp(0.0, side as f32) as usize } else { 0 };
            (from..side).skip_while(move |k| !hit(k)).take_while(move |k| hit(k))
        };
        for x in span(q.x, self.min.x, step.x) {
            for y in span(q.y, self.min.y, step.y) {
                for j in self.items[x * side + y].iter().map(|j| *j as usize).filter(|j| *j > i) {
                    let d = q - b[j].p - b[j].v;
                    let l = d.length();
                    if l < r && l > 0.0 {
                        let f = d * ((r - l) / l * COLLIDE * 0.5);
                        b[i].v += f;
                        b[j].v -= f;
                    }
                }
            }
        }
    }
}

/// Ein Takt: Mitte, Links, Abstoßung, Kollision, Bewegung – in dieser Reihenfolge.
pub fn step(b: &mut [Body], links: &[(usize, usize)], alpha: f32, f: &Forces) {
    for x in b.iter_mut() {
        x.v -= x.p * (alpha * f.center);
    }
    let mut deg = vec![0.0f32; b.len()];
    for (s, t) in links {
        deg[*s] += 1.0;
        deg[*t] += 1.0;
    }
    for &(s, t) in links {
        let mut d = b[t].p + b[t].v - b[s].p - b[s].v;
        for a in [&mut d.x, &mut d.y] {
            if *a == 0.0 {
                *a = 0.1;
            }
        }
        let l = d.length();
        d *= (l - f.dist) / l * alpha * f.link / deg[s].min(deg[t]);
        let bias = deg[s] / (deg[s] + deg[t]);
        b[t].v -= d * bias;
        b[s].v += d * (1.0 - bias);
    }
    if b.len() > 1 {
        let g = Grid::new(b);
        let pull: Vec<Vec2> = (0..b.len()).map(|i| g.pull(b, i)).collect();
        for (x, d) in b.iter_mut().zip(pull) {
            x.v -= d * (alpha * f.repel);
        }
        for i in 0..b.len() {
            g.collide(b, i);
        }
    }
    for x in b.iter_mut() {
        x.v *= KEEP;
        x.p += x.v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::vec2;

    /// Vergleicht mit Ergebnissen, die das Physik-Modul des Originals für dieselben Daten liefert.
    #[test]
    fn matches_original_module() {
        let j: serde_json::Value = serde_json::from_str(include_str!("../tests/physik.json")).unwrap();
        let pt = |v: &serde_json::Value| vec2(v[0].as_f64().unwrap() as f32, v[1].as_f64().unwrap() as f32);
        let list = |v: &serde_json::Value| v.as_array().unwrap().iter().map(pt).collect::<Vec<_>>();
        let mut b: Vec<Body> = list(&j["pos"]).into_iter().map(|p| Body { p, v: Vec2::ZERO }).collect();
        let links: Vec<(usize, usize)> = list(&j["links"]).into_iter().map(|p| (p.x as usize, p.y as usize)).collect();
        let f = Forces { center: 0.1, link: 1.0, dist: 250.0, repel: 1000.0 };
        let mut alpha = 0.3f32;
        for t in 1..=200 {
            alpha -= alpha * (1.0 - 0.001f32.powf(1.0 / 300.0));
            step(&mut b, &links, alpha, &f);
            if let Some(want) = j["ticks"].get(t.to_string()) {
                let worst = list(want).iter().zip(&b).map(|(w, x)| (*w - x.p).length()).fold(0.0, f32::max);
                println!("Takt {t}: größte Abweichung {worst}");
                assert!(worst < 0.5, "Takt {t}: {worst}");
            }
        }
    }

    #[test]
    fn stacked_nodes_come_apart() {
        let mut b = vec![Body { p: Vec2::ZERO, v: Vec2::ZERO }; 12];
        let f = Forces { center: 0.1, link: 1.0, dist: 250.0, repel: 1000.0 };
        for _ in 0..60 {
            step(&mut b, &[(0, 1)], 0.3, &f);
        }
        assert!(b.iter().all(|x| x.p.x.is_finite() && x.p.length() < 5000.0));
        assert!((0..12).all(|i| (0..i).all(|j| (b[i].p - b[j].p).length() > 20.0)));
    }
}
