//! Logs, Routinen und Fristen: alles steht lesbar in normalen Notizen und wird hier nur gelesen und ergänzt.
//! Ein Log ist eine Zeile in der Tagesnotiz unter „Log“: `- 18:40 #log/training Legday 60 min`
use crate::vault::{self, Vault};
use crate::{Cfg, daily_path, md, moment, template};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use egui_phosphor::regular as ico;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

pub struct Kind {
    /// steht als `#log/…` in der Notiz
    pub id: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    words: &'static [&'static str],
}
pub const TRAINING: usize = 0;
pub const WEIGHT: usize = 2;
pub const IDEA: usize = 5;
pub const TASK: usize = 6;
pub const NOTE: usize = 7;
pub const KINDS: [Kind; 8] = [
    Kind { id: "training", name: "Training", icon: ico::BARBELL, words: &["gym", "training", "trainiert", "oberkörper", "legday", "beine", "lauf", "run", "laufen", "gelaufen", "joggen", "krafttraining", "bankdrücken", "kniebeugen", "schwimmen", "geschwommen"] },
    Kind { id: "kajak", name: "Kajak", icon: ico::WAVES, words: &["kajak", "paddeln", "gepaddelt", "wildwasser", "kanupolo", "fluss", "rolle", "ww3", "ww4", "ww5"] },
    Kind { id: "gewicht", name: "Gewicht", icon: ico::SCALES, words: &["gewicht", "gewogen", "waage"] },
    Kind { id: "content", name: "Content", icon: ico::FILM_SLATE, words: &["content", "edit", "edits", "geschnitten", "schnitt", "gepostet", "posten", "video", "videos", "reel", "short", "shorts", "tiktok", "instagram", "youtube", "davinci", "resolve", "gefilmt", "gedreht", "footage", "shooting"] },
    Kind { id: "lernen", name: "Lernen", icon: ico::GRADUATION_CAP, words: &["gelernt", "lernen", "studium", "vorlesung", "mathe", "java", "programmierung", "wirtschaftsinformatik", "klausur", "seminararbeit", "projektarbeit", "karteikarten"] },
    Kind { id: "idee", name: "Idee", icon: ico::LIGHTBULB, words: &["idee"] },
    Kind { id: "aufgabe", name: "Aufgabe", icon: ico::CHECK_SQUARE, words: &["todo", "aufgabe"] },
    Kind { id: "notiz", name: "Notiz", icon: ico::NOTE_PENCIL, words: &["check"] },
];
pub fn kind(id: &str) -> Option<usize> {
    KINDS.iter().position(|k| k.id.eq_ignore_ascii_case(id) || k.name.eq_ignore_ascii_case(id))
}

macro_rules! re {
    ($n:ident, $s:expr) => {
        static $n: LazyLock<Regex> = LazyLock::new(|| Regex::new($s).unwrap());
    };
}
re!(KG, r"(?i)\b(\d{2,3}(?:[.,]\d{1,2})?)\s*kg\b");
re!(NUMBER, r"\b(\d{2,3}(?:[.,]\d{1,2})?)\b");
re!(CALL, r"(?i)^\s*log\b\s*:?\s*");
re!(PREFIX, r"(?i)^\s*(?:(idee|todo|aufgabe|notiz)\b\s*[:\-–]?|!|\[\s?\])\s*");
re!(LINE, r"^\s*[-*] (\d{2}:\d{2}) (?:#log/([\p{L}\d]+) )?(.+?)\s*$");
re!(DATED, r"(?i)^\W*(Mo|Di|Mi|Do|Fr|Sa|So)\.?,?\s+(\d{1,2})\.(\d{1,2})\.(\d{4})?\s*[:·–-]?\s*(.+)$");
re!(UNTIL, r"(?i)^bis\s+(\d{1,2})\.(\d{1,2})\.(\d{4})?\s*:?\s*(.+)$");
re!(FULL, r"\b(\d{1,2})\.(\d{1,2})\.(\d{4})\b");
re!(LIMIT, r"(?i)klausur|prüfung|abgabe|frist|fällig|termin|deadline|anmeldung");
re!(ROUTINE, r"^\s*[-*]\s+(?:\[.\]\s+)?(.+?)\s*$");
re!(CLOCK, r"^(\d{1,2}):(\d{2})\b\s*");
re!(HASH, r"\s*#([\p{L}\d/]+)\s*$");

/// Liest zusätzliche Stichwörter je Log-Art aus `settings.json` (`app.log_keywords`).
/// Unbekannte Arten, leere Einträge und Doppelte werden ignoriert.
pub fn parse_keywords(v: &Value) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    let Some(map) = v.as_object() else { return out };
    for (raw_id, list) in map {
        let Some(idx) = kind(raw_id.trim()) else { continue };
        let id = KINDS[idx].id.to_string();
        let Some(arr) = list.as_array() else { continue };
        let entry: &mut Vec<String> = out.entry(id).or_default();
        for w in arr.iter().filter_map(|x| x.as_str()).map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()) {
            if !entry.contains(&w) {
                entry.push(w);
            }
        }
        if entry.is_empty() {
            out.remove(KINDS[idx].id);
        }
    }
    out
}

/// Errät die Art anhand eingebauter Stichwörter.
#[cfg(test)]
pub fn detect(text: &str) -> usize {
    detect_with(text, &BTreeMap::new())
}

/// Errät die Art unter Berücksichtigung benutzerdefinierter Stichwörter aus `settings.json`.
/// Eine Zahl mit „kg“ ist nur dann das Körpergewicht, wenn sonst kaum etwas dasteht.
pub fn detect_with(text: &str, extra: &BTreeMap<String, Vec<String>>) -> usize {
    let t = text.trim().to_lowercase();
    if t.starts_with("idee") {
        return IDEA;
    }
    if ["todo", "aufgabe", "!", "[ ]", "[]"].iter().any(|p| t.starts_with(p)) {
        return TASK;
    }
    if t.starts_with("notiz") {
        return NOTE;
    }
    let extra_weight = extra.get(KINDS[WEIGHT].id).map_or(&[][..], Vec::as_slice);
    let has_weight_word = |s: &str| KINDS[WEIGHT].words.iter().any(|w| s.contains(w)) || extra_weight.iter().any(|w| s.contains(w.as_str()));
    if KG.find(&t).is_some_and(|m| (m.start() == 0 && t.len() < m.end() + 14) || has_weight_word(&t)) {
        return WEIGHT;
    }
    // „Gewicht 72,8“ geht auch ohne Einheit, „Gewicht“ allein fragt nach der Zahl
    let first = t.split_whitespace().next().unwrap_or("");
    if (KINDS[WEIGHT].words.contains(&first) || extra_weight.iter().any(|w| w == first)) && (t.split_whitespace().count() == 1 || NUMBER.is_match(&t)) {
        return WEIGHT;
    }
    // das früheste Stichwort entscheidet; eigene Stichwörter haben Vorrang vor den eingebauten
    for w in t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()) {
        if let Some(k) = (0..KINDS.len()).find(|k| *k != WEIGHT && extra.get(KINDS[*k].id).is_some_and(|ws| ws.iter().any(|x| x == w))) {
            return k;
        }
        if let Some(k) = (0..KINDS.len()).find(|k| *k != WEIGHT && *k != IDEA && *k != TASK && KINDS[*k].words.contains(&w)) {
            return k;
        }
    }
    NOTE
}

/// Fertige Zeile für die Tagesnotiz
fn line(text: &str, k: usize, now: NaiveDateTime) -> Option<String> {
    let t = text.split_whitespace().collect::<Vec<_>>().join(" ");
    // „idee: …“ und „todo …“ sagt schon die Art
    let t = PREFIX.replace(&t, "").trim().to_string();
    if t.is_empty() {
        return None;
    }
    Some(match k {
        TASK => format!("- [ ] {t}"),
        NOTE => format!("- {} {t}", now.format("%H:%M")),
        k => format!("- {} #log/{} {t}", now.format("%H:%M"), KINDS[k].id),
    })
}

fn bare(h: &str) -> String {
    h.trim_start_matches('#').trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase()
}

/// Fügt eine Zeile ans Ende des Abschnitts `head`; fehlt er, entsteht er am Schluss.
fn into_section(text: &str, head: &str, add: &str) -> String {
    let want = bare(head);
    let mut at = 0;
    let mut level = 0;
    let mut end = None;
    for l in text.split_inclusive('\n') {
        if let Some((n, _)) = md::heading(l.trim_end()) {
            if level > 0 && n <= level {
                break;
            }
            if level == 0 && bare(l) == want {
                level = n;
            }
        }
        at += l.len();
        if level > 0 && !l.trim().is_empty() {
            end = Some(at);
        }
    }
    let (mut a, b) = match end {
        Some(e) => (text[..e].to_string(), &text[e..]),
        None => {
            let mut t = text.trim_end().to_string();
            if !t.is_empty() {
                t += "\n\n";
            }
            t += &format!("## {}\n", head.trim());
            (t, "")
        }
    };
    if !a.ends_with('\n') {
        a.push('\n');
    }
    a + add.trim_end() + "\n" + b
}

fn save(v: &mut Vault, p: &str, text: String) -> Result<Option<String>, String> {
    let n = v.notes.get_mut(p).filter(|n| !n.locked).ok_or(format!("„{}“ lässt sich nicht ändern.", vault::title(p)))?;
    n.text = text;
    v.touch(p);
    v.save(p)
}

/// Tagesnotiz für heute; legt sie nach der Vorlage an, wenn es sie noch nicht gibt
fn today_note(v: &mut Vault, cfg: &Cfg, now: NaiveDateTime) -> Result<String, String> {
    let (name, p) = daily_path(cfg, now)?;
    // im Hintergrund gleicht Basalt nicht ab, Obsidian könnte die Datei geändert haben
    v.scan();
    if !v.notes.contains_key(&p) {
        let t = template(v, &cfg.daily_tpl, &name, now).unwrap_or_default();
        v.create(&p, &t)?;
    }
    Ok(p)
}

const HEAD: &str = "📓 Log";

/// Schreibt einen Log und speichert sofort. Ergebnis: die geschriebene Zeile
pub fn write(v: &mut Vault, cfg: &Cfg, text: &str, k: Option<usize>, now: NaiveDateTime) -> Result<String, String> {
    // vom Handy kommt „log 72,8 kg“
    let text = &*CALL.replace(text, "");
    let k = k.unwrap_or_else(|| detect_with(text, &cfg.log_keywords));
    let mut text = text.to_string();
    if k == WEIGHT && !KG.is_match(&text) {
        let Some(n) = NUMBER.find(&text).map(|m| m.end()) else { return Err("Zum Gewicht fehlt die Zahl, zum Beispiel „72,8 kg“.".into()) };
        text.insert_str(n, " kg");
    }
    let l = line(&text, k, now).ok_or("Da steht noch nichts.")?;
    let p = today_note(v, cfg, now)?;
    let t = into_section(&v.notes[&p].text, HEAD, &l);
    match save(v, &p, t)? {
        Some(conflict) => Ok(format!("{l}\n{conflict}")),
        None => Ok(l),
    }
}

/// Trägt einen Log mit seinem ursprünglichen Zeitpunkt nach. Derselbe Eintrag kommt nie zweimal hinein,
/// auch wenn ein Lauf nach dem Schreiben abbricht und es später noch einmal versucht.
pub fn late(v: &mut Vault, cfg: &Cfg, text: &str, k: Option<usize>, made: &str, now: NaiveDateTime) -> Result<String, String> {
    let at = chrono::DateTime::parse_from_rfc3339(made).map_err(|_| "„erstellt“ muss ein Zeitpunkt sein wie 2027-01-04T04:31:00Z.")?.with_timezone(&chrono::Local).naive_local();
    if at > now + Duration::hours(1) || at < now - Duration::days(60) {
        return Err(format!("Der Zeitpunkt {} passt nicht.", at.format("%d.%m.%Y %H:%M")));
    }
    let clean = CALL.replace(text, "").to_string();
    let want = line(&clean, k.unwrap_or_else(|| detect_with(&clean, &cfg.log_keywords)), at).ok_or("Da steht noch nichts.")?;
    let (_, p) = daily_path(cfg, at)?;
    // eine nachgetragene Aufgabe kann inzwischen schon abgehakt sein
    let same = |l: &str| l.replacen("- [x]", "- [ ]", 1) == want || l.replacen(" kg", "", 1) == want;
    if v.notes.get(&p).is_some_and(|n| n.text.lines().any(same)) {
        return Ok(format!("Steht schon da: {want}"));
    }
    write(v, cfg, text, k, at)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub day: NaiveDate,
    pub time: String,
    pub kind: usize,
    pub text: String,
}

/// Alle Logs aus den Tagesnotizen, neueste zuletzt
pub fn entries(v: &Vault, cfg: &Cfg) -> Vec<Entry> {
    let pre = format!("{}/", cfg.daily_dir.trim_matches('/'));
    let mut out = vec![];
    for (p, n) in v.notes.iter().filter(|(p, _)| pre == "/" || p.starts_with(&pre)) {
        let Some(day) = vault::title(p).get(..10).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) else { continue };
        for l in n.text.lines() {
            let Some(c) = LINE.captures(l) else { continue };
            let k = match c.get(2) {
                Some(id) => kind(id.as_str()).unwrap_or(NOTE),
                None => NOTE,
            };
            out.push(Entry { day, time: c[1].into(), kind: k, text: md::plain(&c[3]) });
        }
    }
    out.sort_by(|a, b| (a.day, &a.time).cmp(&(b.day, &b.time)));
    out
}

// ---------------------------------------------------------------- Routinen

#[derive(Clone, Debug, PartialEq)]
pub struct Routine {
    /// Montag = 0
    pub days: [bool; 7],
    pub time: Option<NaiveTime>,
    pub text: String,
    pub kind: usize,
}
impl Routine {
    /// So steht der Haken im Log; die Uhrzeit trennt gleiche Routinen am selben Tag
    pub fn key(&self) -> String {
        stamp(&self.text, self.time)
    }
    pub fn done(&self, e: &[Entry], day: NaiveDate) -> bool {
        let k = self.key();
        e.iter().any(|e| e.day == day && e.kind == self.kind && e.text == k)
    }
}
const WD: [&str; 7] = ["mo", "di", "mi", "do", "fr", "sa", "so"];

/// Zeilen der Notiz „Routinen“: `- Mo Do 17:00 Gym: Oberkörper #training`
#[cfg(test)]
pub fn routines(v: &Vault) -> Vec<Routine> {
    routines_with(v, &BTreeMap::new())
}

pub fn routines_with(v: &Vault, extra: &BTreeMap<String, Vec<String>>) -> Vec<Routine> {
    let Some(n) = v.notes.iter().find(|(p, _)| vault::title(p) == "Routinen").map(|x| x.1) else { return vec![] };
    let mut out = vec![];
    for l in n.text[n.meta.body..].lines() {
        let Some(c) = ROUTINE.captures(l) else { continue };
        let mut t = c[1].to_string();
        let mut days = [false; 7];
        loop {
            let w: String = t.chars().take_while(|c| c.is_alphabetic()).collect();
            match w.to_lowercase().as_str() {
                "täglich" => days = [true; 7],
                "werktags" => (0..5).for_each(|i| days[i] = true),
                "wochenende" => (5..7).for_each(|i| days[i] = true),
                x => match WD.iter().position(|d| *d == x) {
                    Some(i) => days[i] = true,
                    None => break,
                },
            }
            t = t[w.len()..].trim_start_matches([' ', ',', '/', '+', '.']).to_string();
        }
        if !days.contains(&true) {
            continue;
        }
        let time = CLOCK.captures(&t).and_then(|c| NaiveTime::from_hms_opt(c[1].parse().ok()?, c[2].parse().ok()?, 0));
        t = CLOCK.replace(&t, "").to_string();
        let k = HASH.captures(&t).and_then(|c| kind(c[1].trim_start_matches("log/")));
        t = md::plain(&HASH.replace(&t, "")).trim().to_string();
        if !t.is_empty() {
            out.push(Routine { days, time, kind: k.unwrap_or_else(|| detect_with(&t, extra)), text: t });
        }
    }
    out
}

/// Setzt eine Zeile ins heutige Log oder nimmt sie wieder heraus
fn mark(v: &mut Vault, cfg: &Cfg, k: usize, key: &str, on: Option<bool>, now: NaiveDateTime) -> Result<(), String> {
    let p = today_note(v, cfg, now)?;
    let t = v.notes[&p].text.clone();
    let hit = |l: &str| LINE.captures(l).is_some_and(|c| md::plain(&c[3]) == key && c.get(2).map_or(NOTE, |k| kind(k.as_str()).unwrap_or(NOTE)) == k);
    let there = t.lines().any(hit);
    let new = match (there, on.unwrap_or(!there)) {
        (true, false) => t.split_inclusive('\n').filter(|l| !hit(l.trim_end())).collect(),
        (false, true) => {
            let tag = if k >= TASK { String::new() } else { format!("#log/{} ", KINDS[k].id) };
            into_section(&t, HEAD, &format!("- {} {tag}{key}", now.format("%H:%M")))
        }
        _ => return Ok(()),
    };
    save(v, &p, new).map(|_| ())
}
/// So steht ein abgehakter Termin im Log
pub fn stamp(text: &str, time: Option<NaiveTime>) -> String {
    time.map_or(text.to_string(), |t| format!("{text} ({})", t.format("%H:%M")))
}
/// Haken an einem Termin aus dem Kalender
pub fn attend(v: &mut Vault, cfg: &Cfg, i: &Item, now: NaiveDateTime) -> Result<(), String> {
    mark(v, cfg, i.kind, &stamp(&i.text, i.time), None, now)
}
/// Haken an einer Routine setzen oder zurücknehmen
pub fn toggle(v: &mut Vault, cfg: &Cfg, r: &Routine, now: NaiveDateTime) -> Result<(), String> {
    mark(v, cfg, r.kind, &r.key(), None, now)
}
/// Erledigte Aufgaben stehen auch im Log, dann weiß später jeder, was an dem Tag geschafft wurde
pub fn finished(v: &mut Vault, cfg: &Cfg, task: &str, note: &str, on: bool, now: NaiveDateTime) -> Result<(), String> {
    let k = detect_with(&format!("{task} {}", vault::title(note)), &cfg.log_keywords);
    let k = if matches!(k, WEIGHT | IDEA | TASK) { NOTE } else { k };
    mark(v, cfg, k, &format!("Erledigt: {task}"), Some(on), now)
}

// ---------------------------------------------------------------- Tagesplan

#[derive(Clone, Debug, PartialEq)]
pub enum From {
    Calendar(String),
    Routine(usize),
    /// Notiz und Zeile der Aufgabe
    Task(String, usize),
    Due(String),
}
#[derive(Clone, Debug)]
pub struct Item {
    pub day: NaiveDate,
    pub time: Option<NaiveTime>,
    pub text: String,
    pub kind: usize,
    pub done: bool,
    /// mit Absicht ausgelassen; steht als „Ausgelassen: …“ im Log
    pub skip: bool,
    pub from: From,
}

/// Datum ohne Jahr: das Jahr, das zum Wochentag passt und am nächsten liegt
fn near(d: u32, m: u32, y: Option<i32>, wd: Option<usize>, today: NaiveDate) -> Option<NaiveDate> {
    if let Some(y) = y {
        return NaiveDate::from_ymd_opt(y, m, d);
    }
    (-1..=1).filter_map(|k| NaiveDate::from_ymd_opt(today.year() + k, m, d)).filter(|x| wd.is_none_or(|w| x.weekday().num_days_from_monday() as usize == w)).min_by_key(|x| (*x - today).num_days().abs())
}

/// Aufgabe mit Datum am Anfang: „So 03.01. Skyline“ oder „Bis 3.1.: schneiden“
fn dated(t: &str, today: NaiveDate) -> Option<(NaiveDate, String)> {
    let n = |c: &regex::Captures, i: usize| c.get(i).and_then(|x| x.as_str().parse::<u32>().ok());
    if let Some(c) = DATED.captures(t) {
        let w = WD.iter().position(|d| *d == c[1].to_lowercase());
        return Some((near(n(&c, 2)?, n(&c, 3)?, n(&c, 4).map(|y| y as i32), w, today)?, c[5].to_string()));
    }
    let c = UNTIL.captures(t)?;
    Some((near(n(&c, 1)?, n(&c, 2)?, n(&c, 3).map(|y| y as i32), None, today)?, c[4].to_string()))
}

#[derive(Default)]
pub struct Today {
    pub day: NaiveDate,
    pub entries: Vec<Entry>,
    pub routines: Vec<Routine>,
    /// heute und Liegengebliebenes, nach Uhrzeit
    pub now: Vec<Item>,
    pub next: Vec<Item>,
    /// Fristen: Tag, Text, Notiz
    pub limits: Vec<(NaiveDate, String, String)>,
    /// andere Fassungen derselben Frist, falls die gezeigte nicht gezeigt werden darf
    pub twins: Vec<(NaiveDate, String, String)>,
    /// Was der Wochentag laut „Wochenrhythmus“ bringt
    pub rhythm: Vec<String>,
    pub weight: Vec<(NaiveDate, f64)>,
    pub goal: Option<f64>,
    /// Was diese Woche geplant ist oder war: Tag und Art
    pub plan: Vec<(NaiveDate, usize)>,
    /// Wann der Kalender zuletzt abgeglichen wurde
    pub synced: Option<String>,
}

const SKIP: &str = "Ausgelassen: ";
fn left_out(e: &[Entry], day: NaiveDate, key: &str) -> bool {
    e.iter().any(|e| e.day == day && e.kind == NOTE && e.text.strip_prefix(SKIP) == Some(key))
}

pub fn kilos(t: &str) -> Option<f64> {
    KG.captures(t).and_then(|c| c[1].replace(',', ".").parse().ok()).filter(|k| (30.0..250.0).contains(k))
}

impl Today {
    pub fn build(v: &Vault, cfg: &Cfg, dates: Option<&Path>, day: NaiveDate) -> Today {
        let mut t = Today { day, entries: entries(v, cfg), routines: routines_with(v, &cfg.log_keywords), ..Default::default() };
        let far = day + Duration::days(8);
        let mut all: Vec<Item> = vec![];
        for (i, r) in t.routines.iter().enumerate().filter(|(_, r)| r.days[day.weekday().num_days_from_monday() as usize]) {
            all.push(Item { day, time: r.time, text: r.text.clone(), kind: r.kind, done: r.done(&t.entries, day), skip: left_out(&t.entries, day, &r.key()), from: From::Routine(i) });
        }
        for (p, n) in v.notes.iter().filter(|(p, _)| !crate::cosmos::skipped(p, &cfg.tpl_dir)) {
            if n.meta.prop("status").first().is_some_and(|s| s == "erledigt") {
                continue;
            }
            for (r, ch) in &n.meta.tasks {
                let l = &n.text[crate::editor::lines(&n.text, r)];
                let l = l.trim_start_matches(['>', ' ', '\t']);
                let s = md::plain(md::list_head(l).map_or(l, |h| &l[h.text..]));
                let Some((d, text)) = dated(&s, day) else { continue };
                let done = *ch != ' ';
                // Altes, das nie abgehakt wurde, soll nicht ewig mahnen
                if d >= far || d < day - Duration::days(14) || (done && d != day) {
                    continue;
                }
                all.push(Item { day: d, time: None, kind: detect_with(&format!("{text} {}", vault::title(p)), &cfg.log_keywords), text, done, skip: false, from: From::Task(p.clone(), n.text[..r.start].matches('\n').count()) });
            }
            let due = ["faellig", "fällig", "due"].iter().find_map(|k| n.meta.prop(k).first().cloned());
            if let Some(d) = due.as_deref().and_then(|d| NaiveDate::parse_from_str(d.get(..10)?, "%Y-%m-%d").ok()) {
                if d >= day {
                    t.limits.push((d, vault::title(p).into(), p.clone()));
                }
                if d < far && d >= day - Duration::days(14) {
                    all.push(Item { day: d, time: None, text: vault::title(p).into(), kind: TASK, done: false, skip: false, from: From::Due(p.clone()) });
                }
            }
            for l in n.text[n.meta.body..].lines().filter(|l| LIMIT.is_match(l) && !l.contains("[x]") && md::list_head(l).is_some()) {
                let Some(c) = FULL.captures(l) else { continue };
                let Some(d) = NaiveDate::from_ymd_opt(c[3].parse().unwrap_or(0), c[2].parse().unwrap_or(0), c[1].parse().unwrap_or(0)) else { continue };
                if d < day || d > day + Duration::days(120) {
                    continue;
                }
                let s = md::plain(l.trim_start().trim_start_matches(['-', '*', ' ']).trim_start_matches("[ ] "));
                static BRACKET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*\([^)]*\)").unwrap());
                let s = BRACKET.replace_all(&FULL.replace_all(&s, ""), "").trim_matches([' ', ',', ':', '–', '-', '.']).to_string();
                t.limits.push((d, s, p.clone()));
            }
        }
        if let Some(j) = dates.and_then(|f| std::fs::read(f).ok()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
            t.synced = j["stand"].as_str().map(String::from);
            for e in j["termine"].as_array().into_iter().flatten() {
                let (Some(d), Some(text)) = (e["tag"].as_str().and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()), e["text"].as_str()) else { continue };
                let (text, kind) = (md::plain(text), detect_with(text, &cfg.log_keywords));
                let time = e["zeit"].as_str().and_then(|z| NaiveTime::parse_from_str(z, "%H:%M").ok());
                t.plan.push((d, kind));
                if d >= day && d < far {
                    let key = stamp(&text, time);
                    let done = t.entries.iter().any(|x| x.day == d && x.text == key);
                    all.push(Item { day: d, time, text, kind, done, skip: left_out(&t.entries, d, &key), from: From::Calendar(e["quelle"].as_str().unwrap_or("Kalender").into()) });
                }
            }
        }
        // steht dasselbe schon im Kalender, tritt die Routine zurück
        let cal: Vec<(Option<NaiveTime>, usize)> = all.iter().filter(|i| i.day == day && matches!(i.from, From::Calendar(_))).map(|i| (i.time, i.kind)).collect();
        all.retain(|i| !matches!(i.from, From::Routine(_)) || i.done || !cal.iter().any(|c| c.1 == i.kind && c.1 != NOTE && match (c.0, i.time) { (Some(a), Some(b)) => (a - b).num_minutes().abs() <= 90, _ => i.time.is_none() }));
        let mo = day - Duration::days(day.weekday().num_days_from_monday() as i64);
        for k in 0..7 {
            t.plan.extend(t.routines.iter().filter(|r| r.days[k]).map(|r| (mo + Duration::days(k as i64), r.kind)));
        }
        t.limits.sort();
        // dieselbe Abgabe steht oft in mehreren Notizen: die kürzeste Fassung reicht
        let word = |t: &str| LIMIT.find(t).map(|m| m.as_str().to_lowercase());
        t.limits.sort_by_key(|l| (l.0, l.1.chars().count()));
        let mut seen: Vec<(NaiveDate, Option<String>, String)> = vec![];
        t.limits.retain(|l| {
            let w = word(&l.1);
            let twice = seen.iter().any(|s| s.0 == l.0 && (s.2 == l.2 || (w.is_some() && s.1 == w)));
            seen.push((l.0, w, l.2.clone()));
            if twice {
                t.twins.push(l.clone());
            }
            !twice
        });
        // Überfälliges zuerst, dann ganztägig, dann nach Uhrzeit
        all.sort_by(|a, b| (a.day, a.time, &a.text).cmp(&(b.day, b.time, &b.text)));
        (t.now, t.next) = all.into_iter().partition(|i| i.day <= day);
        t.weight = t.entries.iter().filter(|e| e.kind == WEIGHT).filter_map(|e| Some((e.day, kilos(&e.text)?))).collect();
        t.goal = v.notes.keys().filter(|p| vault::title(p).starts_with("Gewichtsziel")).find_map(|p| kilos(vault::title(p)));
        if let Some(n) = v.notes.iter().find(|(p, _)| vault::title(p) == "Wochenrhythmus").map(|x| x.1) {
            let w = WD[day.weekday().num_days_from_monday() as usize];
            t.rhythm = n.text.lines().map(md::cells).find(|c| c.first().is_some_and(|c| c.trim().to_lowercase() == w)).into_iter().flatten().skip(1).map(|c| md::plain(c.trim())).filter(|c| !matches!(c.as_str(), "" | "–" | "-")).collect();
        }
        t
    }
}

// ---------------------------------------------------------------- Änderungen, die auch Claude auslösen darf

/// Findet eine Notiz über Pfad oder Titel
pub fn find(v: &Vault, name: &str) -> Result<String, String> {
    let n = name.trim().trim_start_matches("[[").trim_end_matches("]]").replace('\\', "/");
    if v.notes.contains_key(&n) {
        return Ok(n);
    }
    let l = n.trim_end_matches(".md").to_lowercase();
    let hits: Vec<&String> = v.notes.keys().filter(|p| vault::title(p).to_lowercase() == l || p.trim_end_matches(".md").to_lowercase() == l).collect();
    match hits[..] {
        [p] => Ok(p.clone()),
        [] => {
            let near: Vec<&str> = v.notes.keys().map(|p| vault::title(p)).filter(|t| t.to_lowercase().contains(&l) || l.contains(&t.to_lowercase())).take(5).collect();
            Err(format!("Keine Notiz „{name}“.{}", if near.is_empty() { String::new() } else { format!(" Ähnlich: {}", near.join(", ")) }))
        }
        _ => Err(format!("„{name}“ gibt es mehrfach, nimm den Pfad: {}", hits.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(" | "))),
    }
}

fn day_of(t: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(t, "%Y-%m-%d").map_err(|_| "Der Tag muss JJJJ-MM-TT sein.".into())
}
/// Aufgaben einer Notiz: Zeile, Haken, Text ohne Auszeichnung
pub fn task_lines(n: &vault::Note) -> Vec<(std::ops::Range<usize>, char, String)> {
    n.meta.tasks.iter().map(|(r, c)| {
        let l = crate::editor::lines(&n.text, r);
        let t = n.text[l.clone()].trim_start_matches(['>', ' ', '\t']);
        let t = md::plain(md::list_head(t).map_or(t, |h| &t[h.text..])).trim().to_string();
        (l, *c, t)
    }).collect()
}
/// Tag einer Aufgabe, wenn sie mit einem Datum beginnt
pub fn task_day(t: &str, today: NaiveDate) -> Option<(NaiveDate, String)> {
    dated(t, today)
}
fn bare_task(t: &str, today: NaiveDate) -> String {
    dated(t, today).map_or(t.to_string(), |d| d.1)
}

/// Führt eine Änderung aus. Löschen und Überschreiben ganzer Notizen gibt es mit Absicht nicht.
pub fn apply(v: &mut Vault, cfg: &Cfg, op: &Value, now: NaiveDateTime) -> Result<String, String> {
    let s = |k: &str| op[k].as_str().unwrap_or("").trim().to_string();
    let need = |k: &str| Some(s(k)).filter(|x| !x.is_empty()).ok_or(format!("Es fehlt „{k}“."));
    v.scan();
    match op["op"].as_str().unwrap_or("") {
        "log" => {
            let k = match s("art").as_str() {
                "" => None,
                a => Some(kind(a).ok_or(format!("Unbekannte Art „{a}“. Möglich: {}", KINDS.map(|k| k.id).join(", ")))?),
            };
            write(v, cfg, &need("text")?, k, now)
        }
        // eigener Name: eine ältere offene Fassung lehnt ihn ab, statt die falsche Uhrzeit zu nehmen
        "nachtragen" => late(v, cfg, &need("text")?, Some(s("art")).filter(|a| !a.is_empty()).and_then(|a| kind(&a)), &need("erstellt")?, now),
        // vom Handy: der Haken sagt „an“ oder „aus“, zweimal dasselbe ändert also nichts
        "haken" => {
            let at = chrono::DateTime::parse_from_rfc3339(&need("erstellt")?).map_err(|_| "„erstellt“ ist kein Zeitpunkt.")?.with_timezone(&chrono::Local).naive_local();
            let full = s("aufgabe");
            let day = if full.is_empty() { day_of(&need("tag")?)? } else { at.date() };
            let (text, on) = (need("text")?, op["an"].as_bool().ok_or("Es fehlt „an“.")?);
            if at > now + Duration::hours(1) || at < now - Duration::days(60) || (day - at.date()).num_days().abs() > 60 {
                return Err("Der Zeitpunkt passt nicht.".into());
            }
            let Some(p) = Some(s("notiz")).filter(|p| !p.is_empty()) else {
                let k = kind(&need("art")?).ok_or("Unbekannte Art.")?;
                let time = NaiveTime::parse_from_str(&s("zeit"), "%H:%M").ok();
                let (key, when, skip) = (stamp(&text, time), day.and_time(at.time()), op["aus"] == true);
                // geschafft und ausgelassen schließen sich aus
                mark(v, cfg, k, &key, Some(on && !skip), when)?;
                mark(v, cfg, NOTE, &format!("{SKIP}{key}"), Some(on && skip), when)?;
                return Ok(format!("{}: {text}", if !on { "Wieder offen" } else if skip { "Ausgelassen" } else { "Abgehakt" }));
            };
            let n = v.notes.get(&p).ok_or(format!("Die Notiz „{p}“ gibt es nicht mehr."))?;
            let all = task_lines(n);
            let fits = |t: &str| if full.is_empty() { dated(t, day) == Some((day, text.clone())) } else { t == full };
            // steht dieselbe Aufgabe zweimal da, zählt die, an der sich etwas ändert
            let hit = all.iter().find(|x| fits(&x.2) && (x.1 != ' ') != on).or_else(|| all.iter().find(|x| fits(&x.2)));
            let (l, c, task) = hit.cloned().ok_or("Die Aufgabe steht so nicht mehr in der Notiz.")?;
            if (c != ' ') != on {
                let new = n.text[l.clone()].replacen(&format!("[{c}]"), if on { "[x]" } else { "[ ]" }, 1);
                let t = format!("{}{new}{}", &n.text[..l.start], &n.text[l.end..]);
                save(v, &p, t)?;
            }
            finished(v, cfg, &task, &p, on, at)?;
            Ok(format!("{}: {task}", if on { "Abgehakt" } else { "Wieder offen" }))
        }
        // Aufgabe auf einen anderen Tag legen: nur das Datum am Anfang ändert sich
        "verschieben" => {
            let (p, want, to) = (s("notiz"), need("aufgabe")?, Some(s("auf")).filter(|a| !a.is_empty()).map(|a| day_of(&a)).transpose()?);
            let n = v.notes.get(&p).ok_or(format!("Die Notiz „{p}“ gibt es nicht mehr."))?;
            let all = task_lines(n);
            let Some((l, ..)) = all.iter().find(|x| x.2 == want && x.1 == ' ') else {
                // schon verschoben, nur die Bestätigung ging verloren
                let bare = bare_task(&want, now.date());
                let moved = all.iter().any(|x| x.1 == ' ' && match to { Some(to) => dated(&x.2, to).is_some_and(|d| d.0 == to && bare == d.1), None => x.2 == bare });
                return if moved { Ok("Steht schon auf diesem Tag.".into()) } else { Err("Die Aufgabe steht so nicht mehr in der Notiz.".into()) };
            };
            let raw = &n.text[l.clone()];
            let cut = raw.len() - raw.trim_start_matches(['>', ' ', '\t']).len();
            let at = cut + md::list_head(&raw[cut..]).map_or(0, |h| h.text);
            let (head, body) = raw.split_at(at);
            let Some(to) = to else {
                let Some(c) = DATED.captures(body) else { return Err("Das Datum dieser Aufgabe lässt sich hier nicht entfernen.".into()) };
                let t = format!("{}{head}{}{}{}", &n.text[..l.start], &body[..c.get(1).unwrap().start()], &c[5], &n.text[l.end..]);
                save(v, &p, t)?;
                return Ok(format!("Ohne Datum: {}", bare_task(&want, now.date())));
            };
            let wd = WD[to.weekday().num_days_from_monday() as usize];
            let date = format!("{}{} {}", wd[..1].to_uppercase(), &wd[1..], to.format("%d.%m."));
            let new = if let Some(c) = DATED.captures(body) {
                let (a, e) = (c.get(1).unwrap().start(), c.get(4).map_or(c.get(3).unwrap().end() + 1, |y| y.end()));
                format!("{}{date}{}", &body[..a], &body[e..])
            } else if let Some(c) = UNTIL.captures(body) {
                let (a, e) = (c.get(1).unwrap().start(), c.get(3).map_or(c.get(2).unwrap().end() + 1, |y| y.end()));
                format!("{}{}{}", &body[..a], to.format("%-d.%-m."), &body[e..])
            } else if bare_task(&want, now.date()) != want {
                return Err("Das Datum dieser Aufgabe lässt sich hier nicht ändern.".into());
            } else {
                format!("{date} {body}")
            };
            let t = format!("{}{head}{new}{}", &n.text[..l.start], &n.text[l.end..]);
            save(v, &p, t)?;
            Ok(format!("Verschoben auf {}: {}", to.format("%d.%m."), bare_task(&want, now.date())))
        }
        // neue Aufgabe zu den anderen in einer bestimmten Notiz
        "aufgabe" => {
            let (p, text) = (s("notiz"), need("text")?);
            let n = v.notes.get(&p).ok_or(format!("Die Notiz „{p}“ gibt es nicht mehr."))?;
            let all = task_lines(n);
            if all.iter().any(|x| x.1 == ' ' && x.2 == text) {
                return Ok(format!("Steht schon da: {text}"));
            }
            let t = match all.last() {
                Some((l, ..)) => {
                    // gleiche Einrückung und gleiches Zitat wie die letzte Aufgabe
                    let raw = &n.text[l.clone()];
                    let lead = &raw[..raw.len() - raw.trim_start_matches(['>', ' ', '\t']).len()];
                    format!("{}\n{lead}- [ ] {text}{}", &n.text[..l.end], &n.text[l.end..])
                }
                None => into_section(&n.text, "Aufgaben", &format!("- [ ] {text}")),
            };
            save(v, &p, t)?;
            Ok(format!("Aufgabe in „{}“: {text}", vault::title(&p)))
        }
        // Wortlaut einer offenen Aufgabe ändern
        "umbenennen" => {
            let (p, want, new) = (s("notiz"), need("aufgabe")?, need("neu")?.split_whitespace().collect::<Vec<_>>().join(" "));
            let n = v.notes.get(&p).ok_or(format!("Die Notiz „{p}“ gibt es nicht mehr."))?;
            let all = task_lines(n);
            let Some((l, ..)) = all.iter().find(|x| x.2 == want && x.1 == ' ') else {
                return if all.iter().any(|x| x.2 == new) { Ok("Heißt schon so.".into()) } else { Err("Die Aufgabe steht so nicht mehr in der Notiz.".into()) };
            };
            let raw = &n.text[l.clone()];
            // Verknüpfungen und Auszeichnungen sieht das Handy nicht, also würde es sie löschen
            let Some(at) = raw.trim_end().strip_suffix(want.as_str()).map(str::len) else { return Err("Diese Aufgabe enthält Verknüpfungen oder Fettes. Ändere sie am PC.".into()) };
            let t = format!("{}{}{new}{}", &n.text[..l.start], &raw[..at], &n.text[l.end..]);
            save(v, &p, t)?;
            Ok(format!("Geändert: {new}"))
        }
        // eine eigene Logzeile entfernen oder verbessern
        "streichen" | "bessern" => {
            let (day, time, text) = (day_of(&need("tag")?)?, need("zeit")?, need("text")?);
            let k = kind(&need("art")?).ok_or("Unbekannte Art.")?;
            let (_, p) = daily_path(cfg, day.and_time(NaiveTime::MIN))?;
            let hit = |l: &str| LINE.captures(l).is_some_and(|c| c[1] == time && md::plain(&c[3]) == text && c.get(2).map_or(NOTE, |k| kind(k.as_str()).unwrap_or(NOTE)) == k);
            let new = match op.get("neu") {
                Some(n) if op["op"] == "bessern" => {
                    let t = n["text"].as_str().unwrap_or("").trim();
                    let z = NaiveTime::parse_from_str(n["zeit"].as_str().unwrap_or(&time), "%H:%M").map_err(|_| "Die Uhrzeit passt nicht.")?;
                    let nk = n["art"].as_str().and_then(kind).unwrap_or(k);
                    if nk == TASK {
                        return Err("Aus einem Log wird hier keine Aufgabe.".into());
                    }
                    Some(line(t, nk, day.and_time(z)).ok_or("Da steht noch nichts.")?)
                }
                _ if op["op"] == "bessern" => return Err("Es fehlt „neu“.".into()),
                _ => None,
            };
            let old = v.notes.get(&p).map(|n| n.text.clone()).unwrap_or_default();
            let Some(l) = old.split_inclusive('\n').find(|l| hit(l.trim_end())) else {
                // beim zweiten Mal ist die Arbeit schon getan
                return if new.as_ref().is_none_or(|n| old.lines().any(|l| l == n)) { Ok("War schon erledigt.".into()) } else { Err("Der Log steht so nicht mehr in der Notiz.".into()) };
            };
            let at = l.as_ptr() as usize - old.as_ptr() as usize;
            let t = format!("{}{}{}", &old[..at], new.as_ref().map_or(String::new(), |n| format!("{n}\n")), &old[at + l.len()..]);
            save(v, &p, t)?;
            Ok(new.map_or(format!("Gestrichen: {text}"), |n| format!("Geändert: {n}")))
        }
        "neu" => {
            let title = need("titel")?;
            let inbox = v.folders.iter().find(|f| f.ends_with("Inbox")).cloned().unwrap_or_default();
            let dir = Some(s("ablage")).filter(|d| !d.is_empty()).unwrap_or(inbox);
            let p = vault::clean(&vault::join(dir.trim_matches('/'), &format!("{title}.md"))).ok_or("Das ist kein gültiger Name für eine Notiz.")?;
            if let Ok(old) = find(v, &title) {
                return Err(format!("„{title}“ gibt es schon: {old}. Nimm „anhaengen“ oder einen anderen Titel."));
            }
            let mut t = format!("---\ntyp: {}\n", Some(s("typ")).filter(|x| !x.is_empty()).unwrap_or("wissen".into()));
            if !s("bereich").is_empty() {
                t += &format!("bereich: \"[[{}]]\"\n", s("bereich").trim_matches(['[', ']', '"']));
            }
            t += &format!("erstellt: {}\n---\n# {title}\n\n{}\n", moment("YYYY-MM-DD", now), s("text"));
            v.create(&p, &t)?;
            Ok(format!("Angelegt: {p}"))
        }
        "anhaengen" => {
            let (p, add) = (find(v, &need("notiz")?)?, need("text")?);
            let old = &v.notes[&p].text;
            let t = if s("abschnitt").is_empty() { format!("{}\n\n{add}\n", old.trim_end()) } else { into_section(old, &s("abschnitt"), &add) };
            Ok(save(v, &p, t)?.unwrap_or(format!("Ergänzt: {p}")))
        }
        "ersetzen" => {
            let p = find(v, &need("notiz")?)?;
            let want = need("basis")?.to_lowercase();
            if want.len() != 64 || !want.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("Der Prüfwert „basis“ ist ungültig.".into());
            }
            let new_body = op["text"].as_str().ok_or("Es fehlt „text“.")?;
            let n = &v.notes[&p];
            let front = &n.text[..n.meta.body];
            let cur_body = &n.text[n.meta.body..];
            let cur_hash = crate::sync::sha256_hex(cur_body.as_bytes())?;
            let target_hash = crate::sync::sha256_hex(new_body.as_bytes())?;
            if cur_hash == target_hash {
                return Ok(format!("Schon aktuell: {p}"));
            }
            if cur_hash != want {
                return Err("Die Notiz wurde am PC inzwischen geändert. Öffne sie neu, bevor du sie bearbeitest.".into());
            }
            let full = format!("{front}{new_body}");
            Ok(save(v, &p, full)?.unwrap_or(format!("Bearbeitet: {p}")))
        }
        "aendern" => {
            let (p, a) = (find(v, &need("notiz")?)?, op["alt"].as_str().filter(|a| !a.trim().is_empty()).ok_or("Es fehlt „alt“.")?);
            let old = &v.notes[&p].text;
            match old.matches(a).count() {
                1 => {
                    let t = old.replacen(a, op["neu"].as_str().ok_or("Es fehlt „neu“.")?, 1);
                    Ok(save(v, &p, t)?.unwrap_or(format!("Geändert: {p}")))
                }
                0 => Err("Der alte Text steht so nicht in der Notiz.".into()),
                n => Err(format!("Der alte Text steht {n}-mal in der Notiz. Nimm mehr Umgebung dazu.")),
            }
        }
        "abhaken" => {
            let (p, want) = (find(v, &need("notiz")?)?, need("aufgabe")?.to_lowercase());
            let n = &v.notes[&p];
            let hits: Vec<_> = n.meta.tasks.iter().filter(|(r, c)| *c == ' ' && md::plain(&n.text[crate::editor::lines(&n.text, r)]).to_lowercase().contains(&want)).collect();
            let [(r, _)] = hits[..] else {
                return Err(if hits.is_empty() { "Keine offene Aufgabe mit diesem Text.".into() } else { format!("{} Aufgaben passen, nimm mehr vom Text.", hits.len()) });
            };
            let l = crate::editor::lines(&n.text, r);
            let new = n.text[l.clone()].replacen("[ ]", "[x]", 1);
            let t = format!("{}{new}{}", &n.text[..l.start], &n.text[l.end..]);
            save(v, &p, t)?;
            let task = md::plain(new.trim_start_matches([' ', '-', '*']).trim_start_matches("[x] "));
            finished(v, cfg, &task, &p, true, now)?;
            Ok(format!("Abgehakt und geloggt: {task}"))
        }
        o => Err(format!("Unbekannte Änderung „{o}“.")),
    }
}

/// Termine für die Heute-Seite, von Claude aus Kalender und Todoist geholt
pub fn set_dates(file: &Path, list: &Value, now: NaiveDateTime) -> Result<usize, String> {
    let mut out = vec![];
    for e in list.as_array().ok_or("„termine“ muss eine Liste sein.")? {
        let day = e["tag"].as_str().filter(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").is_ok()).ok_or("Jeder Termin braucht „tag“ als JJJJ-MM-TT.")?;
        let text = e["text"].as_str().map(str::trim).filter(|t| !t.is_empty()).ok_or("Jeder Termin braucht „text“.")?;
        let time = e["zeit"].as_str().filter(|z| NaiveTime::parse_from_str(z, "%H:%M").is_ok());
        out.push(json!({"tag": day, "zeit": time, "text": text, "quelle": e["quelle"].as_str().unwrap_or("Kalender")}));
    }
    let n = out.len();
    // Vergangenes bleibt zwei Wochen stehen, die Wochenübersicht braucht es
    let (old, today) = ((now.date() - Duration::days(14)).to_string(), now.date().to_string());
    let before: Vec<Value> = std::fs::read(file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).and_then(|j| j["termine"].as_array().cloned()).unwrap_or_default();
    out.splice(0..0, before.into_iter().filter(|e| e["tag"].as_str().is_some_and(|d| d >= old.as_str() && d < today.as_str())));
    let b = serde_json::to_vec_pretty(&json!({"stand": now.format("%Y-%m-%dT%H:%M").to_string(), "termine": out})).unwrap();
    std::fs::write(file, b).map_err(|e| format!("Termine konnten nicht gespeichert werden: {e}"))?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }
    fn vault(name: &str, notes: &[(&str, &str)]) -> Vault {
        let d = std::env::temp_dir().join(format!("basalt-test-logs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for (p, t) in notes {
            let f = d.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, t).unwrap();
        }
        Vault::open(d, None)
    }

    #[test]
    fn guesses_the_kind() {
        for (t, k) in [
            ("72,8 kg", "gewicht"), ("72.4kg morgens", "gewicht"), ("Gewicht heute 73 kg", "gewicht"),
            ("Bankdrücken 80 kg 3x5", "training"), ("80 kg Bankdrücken geschafft heute", "training"),
            ("Legday 60 min", "training"), ("🏃 Long Run (Zone 2)", "training"), ("Wöchentlicher Check-in: Training & Studium", "notiz"), ("Konzepte der Programmierung", "lernen"), ("2h auf dem Fluss gepaddelt", "kajak"), ("Edit für den Kanal geschnitten", "content"),
            ("Mathe gelernt 45 min", "lernen"), ("Idee: Edit nur mit Rücklichtern", "idee"), ("todo Reifen bestellen", "aufgabe"),
            ("! Mail an Uni", "aufgabe"), ("Gewicht", "gewicht"), ("Gewicht 72,8", "gewicht"), ("Gewicht halten fällt schwer", "notiz"), ("Mit Alex telefoniert", "notiz"), ("", "notiz"), ("Jahr geplant", "notiz"),
        ] {
            assert_eq!(KINDS[detect(t)].id, k, "{t}");
        }
    }

    #[test]
    fn custom_keywords_extend_and_override_detection() {
        let parsed = parse_keywords(&json!({
            "Training": [" Bouldering ", "yoga", "bouldering", ""],
            "lernen": ["Rust", "Algorithms"],
            "gewicht": ["scale"],
            "content": ["run"],
            "unknown_kind": ["ignored"],
            "idee": ["   "]
        }));
        assert_eq!(parsed["training"], ["bouldering", "yoga"]);
        assert_eq!(parsed["lernen"], ["rust", "algorithms"]);
        assert_eq!(parsed["gewicht"], ["scale"]);
        assert_eq!(parsed["content"], ["run"]);
        assert!(!parsed.contains_key("unknown_kind"));
        assert!(!parsed.contains_key("idee"));

        for (t, k) in [
            ("Bouldering 90 min", "training"),
            ("Morning yoga", "training"),
            ("Studied Rust borrow checker", "lernen"),
            ("Scale 73.2", "gewicht"),
            // custom keyword takes precedence over built-in keyword
            ("Run podcast export", "content"),
            // built-in keywords still work
            ("2h gepaddelt", "kajak"),
        ] {
            assert_eq!(KINDS[detect_with(t, &parsed)].id, k, "{t}");
        }

        // end-to-end via Cfg::read and logs::write
        let cfg = Cfg::read(&json!({
            "app": {
                "daily_dir": "Tage",
                "log_keywords": { "training": ["bouldering"], "lernen": ["rust"] }
            }
        }));
        let mut v = vault("custom-kw", &[("x.md", "")]);
        let at = day("2027-01-05").and_hms_opt(19, 15, 0).unwrap();
        assert_eq!(write(&mut v, &cfg, "Bouldering 60 min", None, at), Ok("- 19:15 #log/training Bouldering 60 min".into()));
        assert_eq!(write(&mut v, &cfg, "Rust traits", None, at), Ok("- 19:15 #log/lernen Rust traits".into()));
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn logs_go_into_their_section() {
        let mut v = vault("schreiben", &[("V/T.md", "# {{title}}\n\n## Fokus\n- \n\n## Rückblick\nWas lief gut?")]);
        let cfg = Cfg { daily_tpl: "V/T".into(), daily_dir: "Tage".into(), tpl_dir: "V".into(), ..Default::default() };
        let at = |h, m| day("2027-01-05").and_hms_opt(h, m, 0).unwrap();
        write(&mut v, &cfg, "72,8 kg", None, at(6, 1)).unwrap();
        write(&mut v, &cfg, "Legday\n60 min", None, at(17, 30)).unwrap();
        write(&mut v, &cfg, "todo: Reifen bestellen", None, at(18, 0)).unwrap();
        assert!(write(&mut v, &cfg, " ", None, at(18, 0)).is_err() && write(&mut v, &cfg, "Gewicht", Some(WEIGHT), at(18, 0)).is_err());
        assert_eq!(write(&mut v, &cfg, "73", Some(WEIGHT), at(18, 0)), Ok("- 18:00 #log/gewicht 73 kg".into()));
        mark(&mut v, &cfg, WEIGHT, "73 kg", Some(false), at(18, 0)).unwrap();
        let t = std::fs::read_to_string(v.abs("Tage/2027-01-05.md")).unwrap();
        assert_eq!(t, "# 2027-01-05\n\n## Fokus\n- \n\n## Rückblick\nWas lief gut?\n\n## 📓 Log\n- 06:01 #log/gewicht 72,8 kg\n- 17:30 #log/training Legday 60 min\n- [ ] Reifen bestellen\n");
        let e = entries(&v, &cfg);
        assert_eq!(e.iter().map(|e| (KINDS[e.kind].id, e.text.as_str())).collect::<Vec<_>>(), [("gewicht", "72,8 kg"), ("training", "Legday 60 min")]);
        // steht hinter dem Log noch etwas, bleibt es dahinter
        assert_eq!(into_section("## Log\n- a\n\n## Ende\nx\n", "📓 Log", "- b"), "## Log\n- a\n- b\n\n## Ende\nx\n");
        assert_eq!(into_section("", "Log", "- b"), "## Log\n- b\n");
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn phone_logs_keep_their_time() {
        let mut v = vault("handy", &[("x.md", "")]);
        let cfg = Cfg { daily_dir: "Tage".into(), ..Default::default() };
        let now = chrono::Local::now().naive_local();
        // gestern 05:31 Ortszeit, geliefert wie von Todoist in UTC
        let at = (now.date() - Duration::days(1)).and_hms_opt(5, 31, 7).unwrap();
        let made = at.and_local_timezone(chrono::Local).unwrap().to_utc().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let mut op = |t: &str, m: &str| apply(&mut v, &cfg, &json!({"op": "nachtragen", "text": t, "erstellt": m}), now);
        assert_eq!(op("log 72,8 kg", &made), Ok("- 05:31 #log/gewicht 72,8 kg".into()));
        assert_eq!(op("Log: Gewicht 73", &made), Ok("- 05:31 #log/gewicht Gewicht 73 kg".into()));
        assert_eq!(op("log todo Reifen bestellen", &made), Ok("- [ ] Reifen bestellen".into()));
        // zweiter Anlauf: nichts doppelt
        for t in ["log 72,8 kg", "Log: Gewicht 73", "log todo Reifen bestellen"] {
            assert!(op(t, &made).unwrap().starts_with("Steht schon da"), "{t}");
        }
        assert!(op("log", &made).is_err() && op("log Gewicht", &made).is_err());
        assert!(op("log x", "gestern").is_err() && op("log x", "2020-01-01T00:00:00Z").is_err() && op("log x", "2099-01-01T00:00:00Z").is_err());
        let t = std::fs::read_to_string(v.abs(&format!("Tage/{}.md", at.format("%Y-%m-%d")))).unwrap();
        assert_eq!(t.matches("- ").count(), 3, "{t}");
        // „login“ ist kein „log“
        assert_eq!(CALL.replace("login geht nicht", ""), "login geht nicht");
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn phone_ticks_say_on_or_off() {
        let now = chrono::Local::now();
        let (d, made) = (now.date_naive(), now.to_rfc3339());
        let mut v = vault("haken", &[("Routinen.md", "- täglich 17:00 Gym #training"), ("P/Drehs.md", &format!("- [ ] Bis {}: Ferrari schneiden\n- [ ] Bis {}: Porsche", d.format("%d.%m."), d.format("%d.%m.")))]);
        let cfg = Cfg { daily_dir: "Tage".into(), ..Default::default() };
        let n = now.naive_local();
        let mut op = |x: Value, on: bool| {
            let mut j = json!({"op": "haken", "tag": d.to_string(), "erstellt": made, "an": on});
            x.as_object().unwrap().iter().for_each(|(k, w)| j[k] = w.clone());
            apply(&mut v, &cfg, &j, n).map(|_| (std::fs::read_to_string(v.abs("P/Drehs.md")).unwrap().matches("[x]").count(), Today::build(&v, &cfg, None, d).now.iter().filter(|i| i.done).count()))
        };
        let (gym, cut) = (json!({"zeit": "17:00", "text": "Gym", "art": "training"}), json!({"notiz": "P/Drehs.md", "text": "Ferrari schneiden"}));
        // zweimal derselbe Haken bleibt ein Haken
        for (x, on, want) in [(&gym, true, (0, 1)), (&gym, true, (0, 1)), (&cut, true, (1, 2)), (&cut, true, (1, 2)), (&gym, false, (1, 1)), (&cut, false, (0, 0)), (&cut, false, (0, 0))] {
            assert_eq!(op(x.clone(), on), Ok(want), "{x} {on}");
        }
        // nachtragen landet in der Notiz des vergangenen Tages und lässt heute in Ruhe
        let back = d - Duration::days(3);
        assert_eq!(op(json!({"zeit": "17:00", "text": "Gym", "art": "training", "tag": back.to_string()}), true), Ok((0, 0)));
        // auslassen ist nicht geschafft; danach doch noch geschafft ersetzt es
        let off = json!({"zeit": "17:00", "text": "Gym", "art": "training", "aus": true});
        assert_eq!(op(off.clone(), true), Ok((0, 0)));
        assert_eq!(op(gym.clone(), true), Ok((0, 1)));
        assert_eq!(op(off.clone(), true), Ok((0, 0)));
        assert_eq!(op(off, false), Ok((0, 0)));
        assert!(op(json!({"notiz": "P/Drehs.md", "text": "Opel"}), true).is_err() && op(json!({"notiz": "weg.md", "text": "x"}), true).is_err() && op(json!({"text": "x", "art": "quatsch"}), true).is_err() && op(json!({"text": "x", "art": "training", "tag": "morgen"}), true).is_err());
        assert!(std::fs::read_to_string(v.abs(&format!("Tage/{back}.md"))).unwrap().contains("#log/training Gym (17:00)"));
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn phone_adds_and_renames_tasks() {
        let mut v = vault("anlegen", &[("A.md", "# A\n> - [x] alt\n> - [ ] eins\n\nText danach\n"), ("B.md", "nur Text"), ("C.md", "- [ ] siehe [[A|dort]]\n- [ ] schlicht  ")]);
        let now = chrono::Local::now().naive_local();
        let cfg = Cfg::default();
        let mut op = |j: Value| apply(&mut v, &cfg, &j, now);
        for _ in 0..2 {
            assert!(op(json!({"op": "aufgabe", "notiz": "A.md", "text": "zwei"})).is_ok());
            assert!(op(json!({"op": "aufgabe", "notiz": "B.md", "text": "drei"})).is_ok());
            assert!(op(json!({"op": "umbenennen", "notiz": "C.md", "aufgabe": "schlicht", "neu": "neu  gefasst"})).is_ok());
        }
        assert!(op(json!({"op": "aufgabe", "notiz": "weg.md", "text": "x"})).is_err());
        assert!(op(json!({"op": "umbenennen", "notiz": "C.md", "aufgabe": "siehe dort", "neu": "x"})).unwrap_err().contains("am PC"));
        let t = |f: &str| std::fs::read_to_string(v.abs(f)).unwrap();
        assert_eq!(t("A.md"), "# A\n> - [x] alt\n> - [ ] eins\n> - [ ] zwei\n\nText danach\n");
        assert_eq!(t("B.md"), "nur Text\n\n## Aufgaben\n- [ ] drei\n");
        assert_eq!(t("C.md"), "- [ ] siehe [[A|dort]]\n- [ ] neu gefasst");
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn phone_moves_tasks_and_corrects_logs() {
        let now = chrono::Local::now().naive_local();
        let d = now.date();
        let day_note = format!("Tage/{d}.md");
        let mut v = vault("bessern", &[("P/A.md", "- [ ] So 03.01. Skyline (Nr. 8)\n  - [ ] Bis 3.1.: Köln **schneiden**\n> - [ ] Reifen [[Lager|holen]]\n- [ ] **So 03.01.** Fett\n- [x] Fertig"), (&day_note, "# x\n## Log\n- 06:01 #log/gewicht 72,8 kg\n- 06:01 #log/gewicht 72,8 kg\n- 07:00 gelesen")]);
        let cfg = Cfg { daily_dir: "Tage".into(), ..Default::default() };
        let mut op = |j: Value| apply(&mut v, &cfg, &j, now);
        let to = NaiveDate::from_ymd_opt(2027, 1, 6).unwrap();
        for (t, _) in [("So 03.01. Skyline (Nr. 8)", 0), ("Bis 3.1.: Köln schneiden", 0), ("Reifen holen", 0)] {
            let j = json!({"op": "verschieben", "notiz": "P/A.md", "aufgabe": t, "auf": to.to_string()});
            assert!(op(j.clone()).unwrap().starts_with("Verschoben"), "{t}");
            // zweiter Anlauf ändert nichts
            assert_eq!(op(j), Ok("Steht schon auf diesem Tag.".into()), "{t}");
        }
        for _ in 0..2 {
            assert!(op(json!({"op": "verschieben", "notiz": "P/A.md", "aufgabe": "Mi 06.01. Skyline (Nr. 8)", "auf": ""})).is_ok());
        }
        assert!(op(json!({"op": "verschieben", "notiz": "P/A.md", "aufgabe": "Skyline (Nr. 8)", "auf": "2027-01-06"})).is_ok());
        assert!(op(json!({"op": "verschieben", "notiz": "P/A.md", "aufgabe": "Opel", "auf": "2027-01-06"})).is_err());
        assert!(op(json!({"op": "verschieben", "notiz": "P/A.md", "aufgabe": "Reifen holen", "auf": "morgen"})).is_err());
        let full = json!({"op": "haken", "notiz": "P/A.md", "text": "x", "aufgabe": "Mi 06.01. Reifen holen", "an": true, "erstellt": chrono::Local::now().to_rfc3339()});
        assert!(op(full.clone()).is_ok() && op(full).is_ok());
        let log = |neu: Value| json!({"op": if neu.is_null() { "streichen" } else { "bessern" }, "tag": d.to_string(), "zeit": "06:01", "text": "72,8 kg", "art": "gewicht", "neu": neu});
        assert_eq!(op(log(json!({"text": "73,1 kg", "zeit": "06:10"}))), Ok("Geändert: - 06:10 #log/gewicht 73,1 kg".into()));
        assert!(op(log(json!({"text": " "}))).is_err() && op(log(json!({"text": "x", "art": "aufgabe"}))).is_err());
        assert!(op(log(Value::Null)).unwrap().starts_with("Gestrichen"));
        assert_eq!(op(log(Value::Null)), Ok("War schon erledigt.".into()));
        assert_eq!(std::fs::read_to_string(v.abs("P/A.md")).unwrap(), "- [ ] Mi 06.01. Skyline (Nr. 8)\n  - [ ] Bis 6.1.: Köln **schneiden**\n> - [x] Mi 06.01. Reifen [[Lager|holen]]\n- [ ] **So 03.01.** Fett\n- [x] Fertig");
        let t = std::fs::read_to_string(v.abs(&day_note)).unwrap();
        assert!(t.starts_with("# x\n## Log\n- 06:10 #log/gewicht 73,1 kg\n- 07:00 gelesen\n- "), "{t}");
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn routines_toggle_and_count() {
        let mut v = vault("routinen", &[("Routinen.md", "# Routinen\nText\n- Mo Do 17:00 Gym: Oberkörper #training\n- täglich 15:00 Clip posten #content\n- täglich 20:00 Clip posten #content\n- Mi, So 18:00 Studio: Edit posten\n- Kein Tag\n- wochenende Wochen-Check-in #notiz")]);
        let cfg = Cfg::default();
        let r = routines(&v);
        assert_eq!(r.len(), 5);
        assert_eq!((r[0].days[0], r[0].days[3], r[0].days[1], KINDS[r[3].kind].id, r[4].days), (true, true, false, "content", [false, false, false, false, false, true, true]));
        let now = day("2027-01-04").and_hms_opt(15, 4, 0).unwrap();
        toggle(&mut v, &cfg, &r[1], now).unwrap();
        let t = Today::build(&v, &cfg, None, now.date());
        let list: Vec<_> = t.now.iter().map(|i| (i.text.as_str(), i.done)).collect();
        assert_eq!(list, [("Clip posten", true), ("Gym: Oberkörper", false), ("Clip posten", false)]);
        toggle(&mut v, &cfg, &r[1], now).unwrap();
        assert!(!Today::build(&v, &cfg, None, now.date()).now[0].done);
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn day_collects_dates_from_notes() {
        let v = vault(
            "plan",
            &[
                ("Kalender.md", "- [ ] So 27.12. Ferrari 360\n- [x] Mi 30.12. Raten\n- [ ] So 03.01. Skyline R34 (Nr. 8)\n- [ ] Mi 07.04. Aston\n- [ ] Bis 3.1.: Köln schneiden\n- [ ] ohne Datum"),
                ("Semester.md", "- [[Mathe]]: Abschlussklausur 27.01.2027 (laut Kalender)\n- Java-Projektarbeit, Abgabe 27.02.2027\n- Klausur 01.01.2020\n- am 28.01.2027 nichts Besonderes"),
                ("Steuer.md", "---\nfaellig: 2027-01-05\n---\n"),
                ("06 Archiv/Alt.md", "- [ ] So 03.01. Altes"),
                ("Gewichtsziel 78 kg.md", ""),
                ("Wochenrhythmus.md", "| Tag | Arbeit | Training |\n|---|---|---|\n| Fr | Uni | – |\n| Sa | – | Lauf |"),
            ],
        );
        let f = v.root.join("termine.json");
        let now = day("2027-01-01").and_hms_opt(6, 0, 0).unwrap();
        assert_eq!(set_dates(&f, &json!([{"tag": "2027-01-01", "zeit": "10:30", "text": "Zahnarzt"}, {"tag": "2027-01-01", "text": "Neujahr"}]), now), Ok(2));
        assert!(set_dates(&f, &json!([{"tag": "morgen", "text": "x"}]), now).is_err());
        // Gestriges bleibt für die Wochenübersicht, Heutiges wird ersetzt
        let later = now + Duration::days(1);
        set_dates(&f, &json!([{"tag": "2027-01-02", "zeit": "17:00", "text": "Gym: Leg Day"}]), later).unwrap();
        let mut w = vault("plan2", &[("Routinen.md", "- Sa 16:30 Gym: Legday #training\n- Sa 20:00 Dehnen #training")]);
        let t = Today::build(&w, &Cfg::default(), Some(&f), later.date());
        assert_eq!(t.now.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), ["Gym: Leg Day", "Dehnen"]);
        assert!(t.plan.iter().any(|p| p.0 == now.date()));
        attend(&mut w, &Cfg::default(), &t.now[0], later).unwrap();
        assert!(Today::build(&w, &Cfg::default(), Some(&f), later.date()).now[0].done);
        let _ = std::fs::remove_dir_all(&w.root);
        set_dates(&f, &json!([{"tag": "2027-01-01", "zeit": "10:30", "text": "Zahnarzt"}, {"tag": "2027-01-01", "text": "Neujahr"}]), now).unwrap();
        let t = Today::build(&v, &Cfg::default(), Some(&f), now.date());
        assert_eq!(t.now.iter().map(|i| i.text.as_str()).collect::<Vec<_>>(), ["Ferrari 360", "Neujahr", "Zahnarzt"]);
        assert_eq!(t.next.iter().map(|i| (i.day, i.text.as_str())).collect::<Vec<_>>(), [(day("2027-01-03"), "Köln schneiden"), (day("2027-01-03"), "Skyline R34 (Nr. 8)"), (day("2027-01-05"), "Steuer")]);
        assert_eq!(t.limits.iter().map(|l| l.1.as_str()).collect::<Vec<_>>(), ["Steuer", "Mathe: Abschlussklausur", "Java-Projektarbeit, Abgabe"]);
        assert_eq!((t.goal, t.rhythm, t.synced.as_deref()), (Some(78.0), vec!["Uni".to_string()], Some("2027-01-01T06:00")));
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn changes_are_careful() {
        let mut v = vault("aendern", &[("00 Inbox/x.md", ""), ("A.md", "eins zwei eins\n- [ ] Holz kaufen\n- [ ] Holz sägen\n- [x] Leim"), ("a/Doppelt.md", ""), ("b/Doppelt.md", "")]);
        let (cfg, now) = (Cfg::default(), day("2027-01-01").and_hms_opt(9, 0, 0).unwrap());
        let mut op = |j: Value| apply(&mut v, &cfg, &j, now);
        assert!(op(json!({"op": "neu", "titel": "Idee Rampe", "text": "Text", "bereich": "[[Kanu]]"})).unwrap().contains("00 Inbox/Idee Rampe.md"));
        assert!(op(json!({"op": "neu", "titel": "A", "text": ""})).unwrap_err().contains("gibt es schon"));
        assert!(op(json!({"op": "neu", "titel": "../../böse", "text": ""})).is_err());
        assert!(op(json!({"op": "aendern", "notiz": "A", "alt": "eins", "neu": "x"})).unwrap_err().contains("2-mal"));
        op(json!({"op": "aendern", "notiz": "A", "alt": "eins zwei", "neu": "drei"})).unwrap();
        assert!(op(json!({"op": "abhaken", "notiz": "A", "aufgabe": "holz"})).unwrap_err().starts_with('2'));
        op(json!({"op": "abhaken", "notiz": "a", "aufgabe": "holz kaufen"})).unwrap();
        op(json!({"op": "anhaengen", "notiz": "A", "text": "Schluss"})).unwrap();
        assert!(op(json!({"op": "anhaengen", "notiz": "Doppelt", "text": "x"})).unwrap_err().contains("mehrfach"));
        assert!(op(json!({"op": "loeschen", "notiz": "A"})).is_err());
        assert_eq!(std::fs::read_to_string(v.abs("A.md")).unwrap(), "drei eins\n- [x] Holz kaufen\n- [ ] Holz sägen\n- [x] Leim\n\nSchluss\n");
        assert!(entries(&v, &cfg).iter().any(|e| e.text == "Erledigt: Holz kaufen"));
        assert!(std::fs::read_to_string(v.abs("00 Inbox/Idee Rampe.md")).unwrap().contains("bereich: \"[[Kanu]]\""));
        let _ = std::fs::remove_dir_all(&v.root);
    }

    #[test]
    fn phone_replace_checks_base_hash_and_preserves_frontmatter() {
        let front = "---\ntyp: wissen\nbereich: \"[[Studio]]\"\n---\n";
        let orig_body = "# Blende\n\nOffene Blende macht den Hintergrund weich.\n";
        let mut v = vault("ersetzen", &[("04 Wissen/Blende.md", &format!("{front}{orig_body}"))]);
        let (cfg, now) = (Cfg::default(), day("2027-01-01").and_hms_opt(10, 0, 0).unwrap());
        let orig_hash = crate::sync::sha256_hex(orig_body.as_bytes()).unwrap();

        // Ungültiger oder fehlender basis-Hash wird abgewiesen
        assert!(apply(&mut v, &cfg, &json!({"op": "ersetzen", "notiz": "04 Wissen/Blende.md", "basis": "kurz", "text": "x"}), now).unwrap_err().contains("ungültig"));
        assert!(apply(&mut v, &cfg, &json!({"op": "ersetzen", "notiz": "04 Wissen/Blende.md", "text": "x"}), now).is_err());

        // Passender Hash ersetzt nur den Body und lässt das Frontmatter unberührt
        let edited_body = "# Blende\n\nOffene Blende (f/1.8) trennt Motiv und Hintergrund.\n";
        let edit_op = json!({"op": "ersetzen", "notiz": "04 Wissen/Blende.md", "basis": orig_hash.to_uppercase(), "text": edited_body});
        assert_eq!(apply(&mut v, &cfg, &edit_op, now), Ok("Bearbeitet: 04 Wissen/Blende.md".into()));
        assert_eq!(std::fs::read_to_string(v.abs("04 Wissen/Blende.md")).unwrap(), format!("{front}{edited_body}"));

        // Idempotente Wiederholung derselben Operation liefert Ok
        assert_eq!(apply(&mut v, &cfg, &edit_op, now), Ok("Schon aktuell: 04 Wissen/Blende.md".into()));

        // Veralteter Basis-Hash nach zwischenzeitlicher PC-Änderung wird sicher abgelehnt (kein Überschreiben)
        let pc_body = "# Blende\n\nAm PC aktualisiert: f/1.4 für Portraits.\n";
        save(&mut v, "04 Wissen/Blende.md", format!("{front}{pc_body}")).unwrap();
        let stale_op = json!({"op": "ersetzen", "notiz": "04 Wissen/Blende.md", "basis": orig_hash, "text": "# Blende\n\nVeraltete Handy-Fassung.\n"});
        let err = apply(&mut v, &cfg, &stale_op, now).unwrap_err();
        assert!(err.contains("inzwischen geändert"), "{err}");
        assert_eq!(std::fs::read_to_string(v.abs("04 Wissen/Blende.md")).unwrap(), format!("{front}{pc_body}"));
        let _ = std::fs::remove_dir_all(&v.root);
    }
}
