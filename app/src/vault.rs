//! Ein Vault ist ein normaler Ordner mit Textdateien.
use crate::md::{self, Meta};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

pub const SAVE_DELAY: Duration = Duration::from_millis(2000);
const SNAP_EVERY: u64 = 5 * 60;
const SNAP_KEEP: u64 = 7 * 24 * 3600;

pub struct Note {
    pub text: String,
    pub meta: Meta,
    pub mtime: SystemTime,
    pub ctime: SystemTime,
    pub dirty: Option<Instant>,
    /// Datei benutzt Windows-Zeilenenden
    crlf: bool,
    /// Datei ist kein gültiges UTF-8 und wird nie überschrieben
    pub locked: bool,
    pub rev: u64,
}

#[derive(Default)]
pub struct Vault {
    pub root: PathBuf,
    pub notes: BTreeMap<String, Note>,
    /// Bilder, Canvas und andere Dateien → Änderungszeit
    pub files: BTreeMap<String, SystemTime>,
    pub folders: BTreeSet<String>,
    by_name: HashMap<String, Vec<String>>,
    /// Notiz → aufgelöste Ziele (ohne Doppelte)
    pub out: HashMap<String, Vec<String>>,
    /// Notiz → Namen, die es noch nicht gibt
    pub missing: HashMap<String, Vec<String>>,
    pub back: HashMap<String, Vec<String>>,
    /// Farbe des Bereichs, vom Kosmos gesetzt
    pub tone: HashMap<String, eframe::egui::Color32>,
    pub rev: u64,
    pub stale: Option<Instant>,
    /// Ordner für ältere Stände (None: keine anlegen)
    pub snaps: Option<PathBuf>,
}

pub fn name(p: &str) -> &str {
    p.rsplit('/').next().unwrap_or(p)
}
pub fn parent(p: &str) -> &str {
    p.rfind('/').map(|i| &p[..i]).unwrap_or("")
}
pub fn title(p: &str) -> &str {
    let n = name(p);
    n.strip_suffix(".md").or(n.strip_suffix(".canvas")).unwrap_or(n)
}
pub fn join(dir: &str, n: &str) -> String {
    if dir.is_empty() { n.into() } else { format!("{dir}/{n}") }
}
pub fn ext(p: &str) -> String {
    name(p).rsplit_once('.').map(|x| x.1.to_lowercase()).unwrap_or_default()
}
pub fn is_image(p: &str) -> bool {
    matches!(ext(p).as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
}

/// Prüft einen eingegebenen Pfad: kein Ausbruch aus dem Vault, keine verbotenen Zeichen.
pub fn clean(p: &str) -> Option<String> {
    let p = p.trim().trim_matches('/').replace('\\', "/");
    let parts: Vec<&str> = p.split('/').map(str::trim).collect();
    let ok = parts.iter().all(|x| {
        let stem = x.split('.').next().unwrap_or("").to_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.ends_with(|c: char| c.is_ascii_digit()));
        !x.is_empty() && !x.starts_with('.') && !x.ends_with('.') && !device && !x.contains(|c: char| ":*?\"<>|".contains(c) || c.is_control())
    });
    ok.then(|| parts.join("/"))
}

fn read(p: &Path) -> std::io::Result<(String, bool, bool)> {
    let b = std::fs::read(p)?;
    let (s, locked) = match String::from_utf8(b) {
        Ok(s) => (s, false),
        Err(e) => (String::from_utf8_lossy(e.as_bytes()).into_owned(), true),
    };
    let crlf = s.contains("\r\n");
    Ok((if crlf { s.replace("\r\n", "\n") } else { s }, crlf, locked))
}

fn times(p: &Path) -> (SystemTime, SystemTime) {
    let m = std::fs::metadata(p).ok();
    let mt = m.as_ref().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
    let ct = m.and_then(|m| m.created().ok()).unwrap_or(mt);
    (mt, ct.min(mt))
}

impl Vault {
    pub fn open(root: PathBuf, snaps: Option<PathBuf>) -> Self {
        let mut v = Vault { root, snaps, ..Default::default() };
        v.scan();
        v
    }

    pub fn abs(&self, p: &str) -> PathBuf {
        self.root.join(p)
    }

    /// Gleicht mit der Festplatte ab. Ungespeicherte Notizen bleiben unberührt.
    /// ponytail: alles im Speicher und im Hauptthread; ab ~20 000 Notizen in einen Thread verlegen
    pub fn scan(&mut self) -> bool {
        let mut seen = BTreeSet::new();
        let mut folders = BTreeSet::new();
        let mut changed = false;
        let mut todo = vec![String::new()];
        while let Some(d) = todo.pop() {
            let Ok(rd) = std::fs::read_dir(self.abs(&d)) else { continue };
            for e in rd.flatten() {
                let Ok(n) = e.file_name().into_string() else { continue };
                if n.starts_with('.') {
                    continue;
                }
                let p = join(&d, &n);
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    folders.insert(p.clone());
                    todo.push(p);
                } else if ft.is_file() {
                    let mt = e.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(SystemTime::UNIX_EPOCH);
                    if ext(&n) == "md" {
                        let known = self.notes.get(&p).is_some_and(|x| x.mtime == mt || x.dirty.is_some());
                        if !known {
                            if let Ok((text, crlf, locked)) = read(&self.abs(&p)) {
                                let ct = times(&self.abs(&p)).1;
                                let rev = self.notes.get(&p).map_or(0, |n| n.rev + 1);
                                self.notes.insert(p.clone(), Note { meta: md::meta(&text), text, mtime: mt, ctime: ct, dirty: None, crlf, locked, rev });
                                changed = true;
                            }
                        }
                    } else {
                        changed |= self.files.insert(p.clone(), mt) != Some(mt);
                    }
                    seen.insert(p);
                }
            }
        }
        let n = self.notes.len() + self.files.len();
        self.notes.retain(|k, x| seen.contains(k) || x.dirty.is_some());
        self.files.retain(|k, _| seen.contains(k));
        changed |= n != self.notes.len() + self.files.len() || folders != self.folders;
        self.folders = folders;
        if changed {
            self.relink();
        }
        changed
    }

    /// Nach jeder Textänderung aufrufen
    pub fn touch(&mut self, p: &str) {
        if let Some(n) = self.notes.get_mut(p) {
            n.meta = md::meta(&n.text);
            n.rev += 1;
            n.dirty.get_or_insert_with(Instant::now);
            self.stale = Some(Instant::now());
        }
    }

    pub fn relink(&mut self) {
        self.stale = None;
        self.rev += 1;
        self.by_name.clear();
        for p in self.notes.keys().chain(self.files.keys()) {
            self.by_name.entry(name(p).to_lowercase()).or_default().push(p.clone());
        }
        let (mut out, mut miss, mut back) = (HashMap::new(), HashMap::new(), HashMap::<String, Vec<String>>::new());
        for (p, n) in &self.notes {
            let (mut o, mut m) = (vec![], vec![]);
            for l in &n.meta.links {
                let t = l.target.split('#').next().unwrap_or("").trim();
                if t.is_empty() {
                    continue;
                }
                match self.resolve(t, p) {
                    Some(x) if !o.contains(&x) => o.push(x),
                    None if !m.iter().any(|y: &String| y.eq_ignore_ascii_case(t)) => m.push(t.to_string()),
                    _ => {}
                }
            }
            for x in &o {
                back.entry(x.clone()).or_default().push(p.clone());
            }
            out.insert(p.clone(), o);
            miss.insert(p.clone(), m);
        }
        self.out = out;
        self.missing = miss;
        self.back = back;
    }

    /// Findet die Datei zu einem Linkziel, von der Notiz `from` aus gesehen.
    pub fn resolve(&self, target: &str, from: &str) -> Option<String> {
        let t = target.split('#').next().unwrap_or("").trim();
        if t.is_empty() {
            return (!from.is_empty()).then(|| from.to_string());
        }
        let mut r = t.to_lowercase();
        let mut hit = if name(&r).contains('.') { self.by_name.get(name(&r)) } else { None };
        if hit.is_none() {
            r += ".md";
            hit = self.by_name.get(name(&r));
        }
        let hit = hit?;
        if name(&r) == r && hit.len() == 1 {
            return Some(hit[0].clone());
        }
        let mut dir = parent(from).to_lowercase();
        if r.starts_with("./") || r.starts_with("../") {
            let mut x = r.strip_prefix("./").unwrap_or(&r).to_string();
            while let Some(y) = x.strip_prefix("../") {
                dir = parent(&dir).to_string();
                x = y.to_string();
            }
            r = join(&dir, &x);
            return hit.iter().find(|h| h.to_lowercase() == r).cloned();
        }
        let abs = r.starts_with('/');
        let r = r.trim_start_matches('/');
        if let Some(h) = hit.iter().find(|h| h.to_lowercase() == r) {
            return Some(h.clone());
        }
        if abs {
            return None;
        }
        let mut c: Vec<&String> = hit
            .iter()
            .filter(|h| {
                let hl = h.to_lowercase();
                hl == r || hl.strip_suffix(r).is_some_and(|pre| pre.ends_with('/'))
            })
            .collect();
        let in_dir = |h: &str| {
            let hl = h.to_lowercase();
            if dir.is_empty() {
                !hl.contains('/')
            } else {
                hl.strip_prefix(&dir).is_some_and(|rest| rest.starts_with('/'))
            }
        };
        c.sort_by_key(|h| (!in_dir(h), h.len()));
        c.first().map(|h| h.to_string())
    }

    /// Kürzeste Schreibweise, die eindeutig auf `p` zeigt
    pub fn link_text(&self, p: &str) -> String {
        let short = if ext(p) == "md" { title(p) } else { name(p) };
        if self.by_name.get(&name(p).to_lowercase()).map_or(0, Vec::len) <= 1 {
            short.into()
        } else {
            p.strip_suffix(".md").unwrap_or(p).into()
        }
    }

    /// Farbton des Hauptordners
    pub fn hue(&self, p: &str) -> Option<usize> {
        let top = p.split('/').next()?;
        self.folders.iter().filter(|f| !f.contains('/')).position(|f| f == top)
    }

    pub fn exists(&self, p: &str) -> bool {
        let l = p.to_lowercase();
        self.notes.keys().chain(self.files.keys()).chain(self.folders.iter()).any(|k| k.to_lowercase() == l)
    }

    pub fn free(&self, dir: &str, stem: &str, ext: &str) -> String {
        let mut p = join(dir, &format!("{stem}{ext}"));
        let mut i = 1;
        while self.exists(&p) || self.abs(&p).exists() {
            p = join(dir, &format!("{stem} {i}{ext}"));
            i += 1;
        }
        p
    }

    pub fn create(&mut self, p: &str, text: &str) -> Result<(), String> {
        let a = self.abs(p);
        if a.exists() {
            return Err(format!("„{}“ gibt es schon.", name(p)));
        }
        if let Some(d) = a.parent() {
            std::fs::create_dir_all(d).map_err(|e| format!("Ordner konnte nicht angelegt werden: {e}"))?;
        }
        std::fs::write(&a, text).map_err(|e| format!("Datei konnte nicht angelegt werden: {e}"))?;
        self.scan();
        Ok(())
    }

    /// Speichert eine Notiz. Wurde die Datei außerhalb geändert, bleiben beide Fassungen erhalten.
    pub fn save(&mut self, p: &str) -> Result<Option<String>, String> {
        let a = self.abs(p);
        let snaps = self.snaps.clone();
        let Some(n) = self.notes.get_mut(p) else { return Ok(None) };
        if n.dirty.is_none() {
            return Ok(None);
        }
        if n.locked {
            n.dirty = None;
            return Err(format!("„{}“ ist keine UTF-8-Datei und wird nicht überschrieben.", name(p)));
        }
        let data = if n.crlf { n.text.replace('\n', "\r\n") } else { n.text.clone() };
        let mut note = None;
        let mut target = a.clone();
        if a.exists() && times(&a).0 != n.mtime {
            if std::fs::read(&a).ok().as_deref() != Some(data.as_bytes()) {
                let stamp = chrono::Local::now().format("%H%M%S");
                target = a.with_file_name(format!("{} (Konflikt {stamp}).md", title(p)));
                note = Some(format!("„{}“ wurde außerhalb geändert. Deine Fassung liegt daneben als „Konflikt {stamp}“.", title(p)));
            }
        } else if let Some(s) = &snaps {
            snapshot(s, p, &a);
        }
        if let Some(d) = target.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        std::fs::write(&target, data).map_err(|e| format!("„{}“ konnte nicht gespeichert werden: {e}", title(p)))?;
        n.dirty = None;
        n.mtime = if note.is_some() { SystemTime::UNIX_EPOCH } else { times(&a).0 };
        if note.is_some() {
            self.scan();
        }
        Ok(note)
    }

    pub fn dirty(&self) -> Vec<String> {
        self.notes.iter().filter(|n| n.1.dirty.is_some()).map(|n| n.0.clone()).collect()
    }

    /// Ältere Stände einer Notiz, neueste zuerst
    pub fn history(&self, p: &str) -> Vec<(u64, PathBuf)> {
        let Some(s) = &self.snaps else { return vec![] };
        let mut v: Vec<_> = std::fs::read_dir(s.join(p)).into_iter().flatten().flatten().filter_map(|e| Some((e.path().file_stem()?.to_str()?.parse().ok()?, e.path()))).collect();
        v.sort_by(|a, b| b.cmp(a));
        v
    }

    /// Verschiebt oder benennt um und passt auf Wunsch alle Links an. Gibt die Zahl geänderter Notizen zurück.
    pub fn rename(&mut self, from: &str, to: &str, fix: bool) -> Result<usize, String> {
        if from == to {
            return Ok(0);
        }
        for p in self.dirty() {
            self.save(&p)?;
        }
        let (a, b) = (self.abs(from), self.abs(to));
        if b.exists() && from.to_lowercase() != to.to_lowercase() {
            return Err(format!("„{}“ gibt es schon.", name(to)));
        }
        let folder = self.folders.contains(from);
        let moved = |p: &str| -> Option<String> {
            if p == from {
                Some(to.into())
            } else if folder {
                p.strip_prefix(from).filter(|r| r.starts_with('/')).map(|r| format!("{to}{r}"))
            } else {
                None
            }
        };
        // Welche Links zeigen auf verschobene Dateien? Vor dem Verschieben merken.
        let mut edits: Vec<(String, Vec<(std::ops::Range<usize>, String, String, bool)>)> = vec![];
        if fix {
            for (p, n) in &self.notes {
                let v: Vec<_> = n.meta.links.iter().filter(|l| !l.target.starts_with('#')).filter_map(|l| Some((l.r.clone(), l.target.clone(), moved(&self.resolve(&l.target, p)?)?, l.wiki))).collect();
                if !v.is_empty() {
                    edits.push((p.clone(), v));
                }
            }
        }
        if let Some(d) = b.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&a, &b).map_err(|e| format!("Umbenennen ging nicht: {e}"))?;
        self.scan();
        let mut count = 0;
        for (p, v) in edits {
            let p = moved(&p).unwrap_or(p);
            let new: Vec<_> = v.iter().map(|x| self.link_text(&x.2)).collect();
            let mut did = false;
            let Some(n) = self.notes.get_mut(&p) else { continue };
            for ((r, old, path, wiki), short) in v.into_iter().zip(new).rev() {
                let sub = old.find('#').map(|i| &old[i..]).unwrap_or("");
                let src = n.text[r.clone()].to_string();
                let rep = if wiki {
                    // Pfadangaben bleiben Pfadangaben
                    let t = if old.contains('/') { path.strip_suffix(".md").unwrap_or(&path).to_string() } else { short };
                    src.replacen(&old, &format!("{t}{sub}"), 1)
                } else {
                    let i = src.rfind("](").map(|i| i + 2).unwrap_or(0);
                    format!("{}{}{})", &src[..i], path.replace(' ', "%20"), sub)
                };
                if rep != src {
                    n.text.replace_range(r, &rep);
                    did = true;
                }
            }
            if did {
                self.touch(&p);
                self.save(&p)?;
                count += 1;
            }
        }
        self.relink();
        Ok(count)
    }

    /// Legt eine Datei oder einen Ordner in den Papierkorb.
    pub fn delete(&mut self, p: &str) -> Result<(), String> {
        trash::delete(self.abs(p)).map_err(|e| format!("Löschen ging nicht: {e}"))?;
        self.notes.retain(|k, _| k != p && !k.starts_with(&format!("{p}/")));
        self.scan();
        self.relink();
        Ok(())
    }

    /// Alle Schlagwörter mit Anzahl, übergeordnete zählen mit
    pub fn tags(&self) -> BTreeMap<String, usize> {
        let mut m: BTreeMap<String, usize> = BTreeMap::new();
        for n in self.notes.values() {
            let mut s = BTreeSet::new();
            for (t, _) in &n.meta.tags {
                let t = t.to_lowercase();
                for (i, _) in t.match_indices('/') {
                    s.insert(t[..i].to_string());
                }
                s.insert(t);
            }
            for t in s {
                *m.entry(t).or_default() += 1;
            }
        }
        m
    }
}

fn snapshot(dir: &Path, p: &str, file: &Path) {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let d = dir.join(p);
    let old: Vec<(u64, PathBuf)> = std::fs::read_dir(&d).into_iter().flatten().flatten().filter_map(|e| Some((e.path().file_stem()?.to_str()?.parse().ok()?, e.path()))).collect();
    if old.iter().all(|x| x.0 + SNAP_EVERY <= now) && file.exists() && std::fs::create_dir_all(&d).is_ok() {
        let _ = std::fs::copy(file, d.join(format!("{now}.md")));
    }
    for (t, f) in old {
        if t + SNAP_KEEP < now {
            let _ = std::fs::remove_file(f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("basalt-test-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn resolve_rename_save() {
        let d = tmp("a");
        let mut v = Vault::open(d.clone(), None);
        v.create("a/Ziel.md", "x").unwrap();
        v.create("b/c/Ziel.md", "y").unwrap();
        v.create("b/Q.md", "[[ziel]] [[a/Ziel#s|n]] [t](../a/Ziel.md) [[Neu]]").unwrap();
        v.create("Solo.md", "[[Q]]\r\nzwei").unwrap();
        assert_eq!(v.resolve("ziel", "b/Q.md").unwrap(), "b/c/Ziel.md");
        assert_eq!(v.resolve("../a/Ziel.md", "b/Q.md").unwrap(), "a/Ziel.md");
        assert_eq!(v.missing["b/Q.md"], ["Neu"]);
        assert_eq!(v.rename("a/Ziel.md", "a/Anders Neu.md", true).unwrap(), 1);
        assert_eq!(v.notes["b/Q.md"].text, "[[ziel]] [[a/Anders Neu#s|n]] [t](a/Anders%20Neu.md) [[Neu]]");
        assert_eq!(v.out["b/Q.md"], ["b/c/Ziel.md", "a/Anders Neu.md"]);
        v.rename("b", "z", true).unwrap();
        assert!(v.notes.contains_key("z/c/Ziel.md"));
        // Zeilenenden bleiben erhalten
        v.notes.get_mut("Solo.md").unwrap().text.push('!');
        v.touch("Solo.md");
        v.save("Solo.md").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("Solo.md")).unwrap(), "[[Q]]\r\nzwei!");
        // Änderung von außen geht nicht verloren
        std::thread::sleep(Duration::from_millis(20));
        std::fs::write(d.join("Solo.md"), "außen").unwrap();
        v.notes.get_mut("Solo.md").unwrap().text.push('?');
        v.touch("Solo.md");
        assert!(v.save("Solo.md").unwrap().is_some());
        assert_eq!(std::fs::read_to_string(d.join("Solo.md")).unwrap(), "außen");
        assert!(v.notes.keys().any(|k| k.contains("Konflikt")));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn paths_stay_inside() {
        assert_eq!(clean(" a/b "), Some("a/b".into()));
        for p in ["../x", "a/../b", "c:x", "", "a//b", ".git/x", "nul", "a?"] {
            assert_eq!(clean(p), None, "{p}");
        }
    }
    #[test]
    fn resolve_respects_path_boundaries() {
        let d = tmp("boundary");
        let mut v = Vault::open(d.clone(), None);
        v.create("my-work/Notes.md", "a").unwrap();
        v.create("proj/work/Notes.md", "b").unwrap();
        v.create("ab/Item.md", "c").unwrap();
        v.create("a/sub/Item.md", "d").unwrap();
        v.create("a/Home.md", "e").unwrap();
        v.create("my-only/Solo.md", "f").unwrap();
        // `work/Notes` must not match `my-work/Notes.md` even when called from `my-work/`
        assert_eq!(v.resolve("work/Notes", "my-work/Notes.md").as_deref(), Some("proj/work/Notes.md"));
        assert_eq!(v.resolve("only/Solo", "a/Home.md"), None);
        assert_eq!(v.resolve("other/Notes", "my-work/Notes.md"), None);
        // Same-folder preference for `a/` must prefer `a/sub/Item.md`, not sibling `ab/Item.md`
        assert_eq!(v.resolve("Item", "a/Home.md").as_deref(), Some("a/sub/Item.md"));
        // Relative `./` and `../` links must not fall through to suffix matching on miss
        v.create("proj/a/Item.md", "g").unwrap();
        v.create("proj/a/Rel.md", "h").unwrap();
        assert_eq!(v.resolve("./Item.md", "a/Home.md"), None);
        assert_eq!(v.resolve("./Rel.md", "a/Home.md"), None);
        assert_eq!(v.resolve("../Rel.md", "a/sub/Item.md"), None);
        assert_eq!(v.resolve("./Item.md", "a/sub/Item.md").as_deref(), Some("a/sub/Item.md"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
