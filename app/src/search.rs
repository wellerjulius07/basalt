//! Schnellsuche (unscharf) und die Suchsprache für die ganze Sammlung.
use crate::md;
use crate::vault::{Note, name};
use std::ops::Range;

// ---------------------------------------------------------------- unscharfe Suche

fn is_punct(c: char) -> bool {
    c.is_ascii_punctuation() || matches!(c, '„' | '“' | '–' | '—' | '’')
}

fn run(parts: &[String], qlen: usize, text: &[char], low: &[char], fuzzy: bool) -> Option<(f32, Vec<Range<usize>>)> {
    let (mut at, mut mid) = (0, 0);
    let mut m: Vec<Range<usize>> = vec![];
    for p in parts {
        let p: Vec<char> = p.chars().collect();
        let h = (at..(low.len() + 1).saturating_sub(p.len())).find(|i| low[*i..i + p.len()] == p[..])?;
        if h > 0 && !is_punct(text[h]) {
            let (a, b) = (text[h - 1], text[h]);
            // Treffer mitten im Wort kosten etwas
            if (b.is_uppercase() && a.is_uppercase() || !b.is_uppercase() && !a.is_whitespace() && !is_punct(a)) && (!fuzzy || h != at) {
                mid += 1;
            }
        }
        match m.last_mut() {
            Some(l) if l.end >= h => l.end = h + p.len(),
            _ => m.push(h..h + p.len()),
        }
        at = h + p.len();
    }
    let (first, last) = (m.first()?.start as f32, m.last()?.end as f32);
    let s = -(m.len() as f32 - 1.0) - mid as f32 / 10.0 - (last - first + 1.0 - qlen as f32) / 100.0 - first / 1000.0 - low.len() as f32 / 10000.0;
    Some((s, m))
}

/// Punkte (höher ist besser) und Treffer als Zeichenbereiche
pub fn fuzzy(q: &str, text: &str) -> Option<(f32, Vec<Range<usize>>)> {
    if q.trim().is_empty() {
        return Some((0.0, vec![]));
    }
    let ql = q.to_lowercase();
    let t: Vec<char> = text.chars().collect();
    let low: Vec<char> = t.iter().map(|c| c.to_lowercase().next().unwrap_or(*c)).collect();
    let mut tok: Vec<String> = vec![];
    for w in ql.split_whitespace() {
        let mut cur = String::new();
        for c in w.chars() {
            if is_punct(c) {
                if !cur.is_empty() {
                    tok.push(std::mem::take(&mut cur));
                }
                tok.push(c.into());
            } else {
                cur.push(c);
            }
        }
        if !cur.is_empty() {
            tok.push(cur);
        }
    }
    let n = ql.chars().count();
    run(&tok, n, &t, &low, false).or_else(|| {
        let single: Vec<String> = ql.chars().filter(|c| !c.is_whitespace()).map(String::from).collect();
        run(&single, n, &t, &low, true)
    })
}

// ---------------------------------------------------------------- Suchsprache

#[derive(Debug, Clone)]
pub enum Q {
    Word(String),
    Re(regex::Regex),
    And(Vec<Q>),
    Or(Vec<Q>),
    Not(Box<Q>),
    Path(Box<Q>),
    File(Box<Q>),
    Content(Box<Q>),
    Tag(String),
    Line(Box<Q>),
    Block(Box<Q>),
    Section(Box<Q>),
    Task(Option<bool>, Box<Q>),
    Case(bool, Box<Q>),
    Prop(String, Option<String>),
}

struct P<'a> {
    s: &'a str,
    i: usize,
}

pub fn parse(s: &str) -> Result<Option<Q>, String> {
    let mut p = P { s, i: 0 };
    let q = p.or(0)?;
    Ok(q)
}

impl<'a> P<'a> {
    fn rest(&self) -> &'a str {
        &self.s[self.i..]
    }
    fn ws(&mut self) {
        self.i += self.rest().len() - self.rest().trim_start().len();
    }
    fn or(&mut self, depth: u8) -> Result<Option<Q>, String> {
        if depth > 40 {
            return Err("Zu viele Klammern".into());
        }
        let mut alts = vec![];
        let mut cur = vec![];
        loop {
            self.ws();
            let r = self.rest();
            if r.is_empty() || r.starts_with(')') {
                break;
            }
            if r.starts_with("OR") && r[2..].chars().next().is_none_or(char::is_whitespace) {
                self.i += 2;
                alts.push(std::mem::take(&mut cur));
                continue;
            }
            match self.atom(depth)? {
                Some(q) => cur.push(q),
                None => continue,
            }
        }
        alts.push(cur);
        let mut v: Vec<Q> = alts.into_iter().filter(|a| !a.is_empty()).map(|mut a| if a.len() == 1 { a.remove(0) } else { Q::And(a) }).collect();
        Ok(match v.len() {
            0 => None,
            1 => Some(v.remove(0)),
            _ => Some(Q::Or(v)),
        })
    }
    fn atom(&mut self, d: u8) -> Result<Option<Q>, String> {
        let r = self.rest();
        if let Some(x) = r.strip_prefix('-').filter(|x| !x.starts_with(char::is_whitespace) && !x.is_empty()) {
            let _ = x;
            self.i += 1;
            return Ok(self.atom(d)?.map(|q| Q::Not(Box::new(q))));
        }
        if r.starts_with('(') {
            self.i += 1;
            let q = self.or(d + 1)?;
            self.ws();
            if !self.rest().starts_with(')') {
                return Err("Eine Klammer ist noch offen".into());
            }
            self.i += 1;
            return Ok(q);
        }
        if r.starts_with('"') {
            let e = r[1..].find('"').ok_or("Ein Anführungszeichen ist noch offen")?;
            self.i += e + 2;
            return Ok((e > 0).then(|| Q::Word(r[1..1 + e].into())));
        }
        if let Some(x) = r.strip_prefix('/') {
            if let Some(e) = x.find('/').filter(|e| *e > 0) {
                self.i += e + 2;
                return regex::RegexBuilder::new(&x[..e]).multi_line(true).build().map(|r| Some(Q::Re(r))).map_err(|_| "Der reguläre Ausdruck ist ungültig".into());
            }
        }
        if let Some(x) = r.strip_prefix('[') {
            let e = x.find(']').ok_or("Eine eckige Klammer ist noch offen")?;
            self.i += e + 2;
            let (k, v) = x[..e].split_once(':').map(|(k, v)| (k, Some(v))).unwrap_or((&x[..e], None));
            let c = |s: &str| s.trim().trim_matches('"').to_lowercase();
            return Ok(Some(Q::Prop(c(k), v.map(c))));
        }
        for op in ["path", "file", "content", "tag", "line", "block", "section", "task-todo", "task-done", "task", "match-case", "ignore-case"] {
            let Some(x) = r.strip_prefix(op).and_then(|x| x.strip_prefix(':')) else { continue };
            self.i += op.len() + 1;
            let has = !x.is_empty() && !x.starts_with(char::is_whitespace);
            let q = if has { self.atom(d)? } else { None };
            let b = |q: Option<Q>| q.map(Box::new);
            return Ok(match op {
                "path" => b(q).map(Q::Path),
                "file" => b(q).map(Q::File),
                "content" => b(q).map(Q::Content),
                "line" => b(q).map(Q::Line),
                "block" => b(q).map(Q::Block),
                "section" => b(q).map(Q::Section),
                "match-case" => b(q).map(|q| Q::Case(true, q)),
                "ignore-case" => b(q).map(|q| Q::Case(false, q)),
                "tag" => match q {
                    Some(Q::Word(w)) => Some(Q::Tag(w.trim_start_matches('#').to_lowercase())),
                    None => None,
                    _ => return Err("Nach tag: muss ein Wort stehen".into()),
                },
                _ => {
                    let want = match op {
                        "task-todo" => Some(false),
                        "task-done" => Some(true),
                        _ => None,
                    };
                    Some(Q::Task(want, Box::new(q.unwrap_or(Q::And(vec![])))))
                }
            });
        }
        let e = r.find(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '"')).unwrap_or(r.len()).max(1);
        let e = (e..=r.len()).find(|i| r.is_char_boundary(*i)).unwrap_or(r.len());
        self.i += e;
        Ok(Some(Q::Word(r[..e].into())))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Any,
    Path,
    File,
    Content,
}

struct Ctx<'a> {
    path: &'a str,
    note: &'a Note,
    low: &'a str,
}

/// Treffer im Text (leer: nur Name/Pfad passt) oder None
pub fn matches(q: &Q, path: &str, note: &Note) -> Option<Vec<Range<usize>>> {
    // Kleinschreibung darf die Byte-Lage nicht verschieben
    let low = lower(&note.text);
    let mut hits = vec![];
    let c = Ctx { path, note, low: &low };
    if !eval(q, &c, 0..note.text.len(), Scope::Any, false, &mut hits) {
        return None;
    }
    hits.sort_by_key(|r| (r.start, r.end));
    hits.dedup();
    Some(hits)
}

pub fn lower(s: &str) -> String {
    s.chars()
        .map(|c| {
            let l = c.to_lowercase().next().unwrap_or(c);
            if l.len_utf8() == c.len_utf8() { l } else { c }
        })
        .collect()
}

fn eval(q: &Q, c: &Ctx, r: Range<usize>, sc: Scope, cs: bool, hits: &mut Vec<Range<usize>>) -> bool {
    let split = |parts: Vec<Range<usize>>, q: &Q, hits: &mut Vec<Range<usize>>| {
        let mut any = false;
        for p in parts {
            let n = hits.len();
            if eval(q, c, p.clone(), Scope::Content, cs, hits) {
                any = true;
                if hits.len() == n {
                    hits.push(p);
                }
            } else {
                hits.truncate(n);
            }
        }
        any
    };
    let body = c.note.meta.body;
    let clip = |x: Range<usize>| x.start.max(r.start)..x.end.min(r.end);
    match q {
        Q::Word(w) => {
            let mut ok = false;
            let lw = lower(w);
            if sc != Scope::Content {
                let t = if sc == Scope::Path { c.path } else { name(c.path) };
                ok |= if cs { t.contains(w) } else { lower(t).contains(&lw) };
            }
            if matches!(sc, Scope::Any | Scope::Content) {
                let (h, n) = if cs { (&c.note.text[r.clone()], w) } else { (&c.low[r.clone()], &lw) };
                for (i, m) in h.match_indices(n.as_str()) {
                    hits.push(r.start + i..r.start + i + m.len());
                    ok = true;
                }
            }
            ok
        }
        Q::Re(re) => {
            let mut ok = sc != Scope::Content && re.is_match(if sc == Scope::Path { c.path } else { name(c.path) });
            if matches!(sc, Scope::Any | Scope::Content) {
                for m in re.find_iter(&c.note.text[r.clone()]).filter(|m| !m.is_empty()) {
                    hits.push(r.start + m.start()..r.start + m.end());
                    ok = true;
                }
            }
            ok
        }
        Q::And(v) => {
            let n = hits.len();
            let ok = v.iter().all(|x| eval(x, c, r.clone(), sc, cs, hits));
            if !ok {
                hits.truncate(n);
            }
            ok
        }
        Q::Or(v) => v.iter().fold(false, |a, x| eval(x, c, r.clone(), sc, cs, hits) | a),
        Q::Not(x) => !eval(x, c, r, sc, cs, &mut vec![]),
        Q::Path(x) => eval(x, c, r, Scope::Path, cs, hits),
        Q::File(x) => eval(x, c, r, Scope::File, cs, hits),
        Q::Content(x) => eval(x, c, r, Scope::Content, cs, hits),
        Q::Case(b, x) => eval(x, c, r, sc, *b, hits),
        Q::Tag(t) => {
            let mut ok = false;
            for (x, rg) in &c.note.meta.tags {
                let x = x.to_lowercase();
                if x == *t || x.strip_prefix(t.as_str()).is_some_and(|y| y.starts_with('/')) {
                    ok = true;
                    if !rg.is_empty() {
                        hits.push(rg.clone());
                    }
                }
            }
            ok
        }
        Q::Prop(k, v) => c.note.meta.props.iter().any(|(pk, pv)| pk.to_lowercase() == *k && v.as_ref().is_none_or(|v| pv.iter().any(|x| x.to_lowercase().contains(v)))),
        Q::Line(x) => {
            let mut p = r.start;
            let parts = c.note.text[r].split_inclusive('\n').map(|l| {
                p += l.len();
                p - l.len()..p - l.ends_with('\n') as usize
            });
            let parts = parts.collect();
            split(parts, x, hits)
        }
        Q::Block(x) => {
            let mut parts: Vec<Range<usize>> = vec![];
            let mut p = body.max(r.start);
            let mut open = false;
            for l in c.note.text[p..r.end.max(p)].split_inclusive('\n') {
                let t = l.trim();
                if t.is_empty() {
                    open = false;
                } else if !open || md::list_head(l).is_some() {
                    parts.push(p..p + t.len().max(l.trim_end().len()));
                    open = true;
                } else if let Some(x) = parts.last_mut() {
                    x.end = p + l.trim_end().len();
                }
                p += l.len();
            }
            split(parts, x, hits)
        }
        Q::Section(x) => {
            let mut s: Vec<usize> = vec![0];
            s.extend(c.note.meta.heads.iter().map(|h| h.2));
            s.push(c.note.text.len());
            let parts = s.windows(2).map(|w| clip(w[0]..w[1])).filter(|x| x.start < x.end).collect();
            split(parts, x, hits)
        }
        Q::Task(want, x) => {
            let parts = c.note.meta.tasks.iter().filter(|t| want.is_none_or(|w| w == (t.1 != ' '))).map(|t| clip(t.0.clone())).filter(|x| x.start < x.end).collect();
            split(parts, x, hits)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::Vault;
    #[test]
    fn fuzzy_order() {
        let best = |q: &str, v: &[&str]| v.iter().filter_map(|t| fuzzy(q, t).map(|m| (m.0, t.to_string()))).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
        assert_eq!(best("gra", &["Biografie", "Graph Ansicht", "Gartenrasen"]).unwrap(), "Graph Ansicht");
        assert_eq!(best("ga", &["Graph Ansicht"]).unwrap(), "Graph Ansicht");
        assert!(fuzzy("xyz", "Graph").is_none());
        assert_eq!(fuzzy("graph", "Graph").unwrap().1, vec![0..5]);
    }
    #[test]
    fn query_language() {
        let d = std::env::temp_dir().join(format!("basalt-test-q-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let mut v = Vault::open(d.clone(), None);
        v.create("Projekt/Boot.md", "---\nstatus: offen\n---\n# Bau\nHolz und Leim kaufen #werk/holz\n- [ ] Segel nähen\n- [x] Rumpf\n# Reise\nÜber den See").unwrap();
        let n = &v.notes["Projekt/Boot.md"];
        let t = |s: &str| matches(&parse(s).unwrap().unwrap(), "Projekt/Boot.md", n).is_some();
        for s in ["holz leim", "\"holz und\"", "fehlt OR segel", "holz -auto", "path:projekt", "file:boot", "tag:#werk", "line:(holz leim)", "task-todo:segel", "task-done:", "section:(bau rumpf)", "/Le[ia]m/", "[status:offen]", "über", "match-case:Holz", "block:(holz kaufen)", "(auto OR boot) see"] {
            assert!(t(s), "sollte passen: {s}");
        }
        for s in ["auto", "holz -leim", "path:garten", "content:boot", "tag:wer", "line:(holz segel)", "task-done:segel", "section:(bau see)", "[status:zu]", "match-case:HOLZ", "tag:kaufen"] {
            assert!(!t(s), "sollte nicht passen: {s}");
        }
        assert!(parse("(offen").is_err());
        assert!(parse("  ").unwrap().is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
}
