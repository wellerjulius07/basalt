//! Handy: holt Einträge aus der Zwischenstation in die Notizen und schickt den Stand von heute zurück.
//! Alles ist verschlüsselt, den Schlüssel kennen nur dieser PC und das Handy. Läuft im Helfer, also auch ohne Fenster.
use crate::logs::{self, From, KINDS, Today};
use crate::mcp::Server;
use chrono::{Duration, Local};
use serde_json::{Value, json};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::NTSTATUS;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::core::{HSTRING, PCWSTR};

type Res<T> = Result<T, String>;

// ---------------------------------------------------------------- Verschlüsselung, Windows-eigen

fn ok(s: NTSTATUS) -> Res<()> {
    s.ok().map_err(|e| format!("Verschlüsselung: {e}"))
}
fn random<const N: usize>() -> Res<[u8; N]> {
    let mut b = [0; N];
    ok(unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) })?;
    Ok(b)
}
fn hash(key: Option<&[u8]>, data: &[u8]) -> Res<[u8; 32]> {
    let mut o = [0; 32];
    ok(unsafe { BCryptHash(if key.is_some() { BCRYPT_HMAC_SHA256_ALG_HANDLE } else { BCRYPT_SHA256_ALG_HANDLE }, key, data, &mut o) })?;
    Ok(o)
}
/// SHA-256 als 64-stelliger Kleinbuchstaben-Hexstring (für konfliktsicheres Bearbeiten vom Handy)
pub fn sha256_hex(data: &[u8]) -> Res<String> {
    Ok(hash(None, data)?.iter().map(|b| format!("{b:02x}")).collect())
}

const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
fn b64(d: &[u8]) -> String {
    let mut o = String::new();
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..=c.len()).for_each(|i| o.push(ABC[(n >> (18 - 6 * i)) as usize & 63] as char));
    }
    o
}
fn unb64(t: &str) -> Option<Vec<u8>> {
    let (mut o, mut n, mut bits) = (vec![], 0u32, 0);
    for c in t.bytes() {
        n = n << 6 | ABC.iter().position(|a| *a == c)? as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            o.push((n >> bits) as u8);
            n &= (1 << bits) - 1;
        }
    }
    Some(o)
}

/// AES-256-GCM: Zufallswert (12), Text, Prüfsumme (16). `about` bindet den Inhalt an seinen Platz.
fn gcm(key: &[u8; 32], about: &str, nonce: &mut [u8; 12], data: &[u8], tag: &mut [u8; 16], seal: bool) -> Res<Vec<u8>> {
    let mut out = vec![0; data.len()];
    let mut n = 0;
    let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO { cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32, dwInfoVersion: 1, pbNonce: nonce.as_mut_ptr(), cbNonce: 12, pbAuthData: about.as_ptr() as *mut u8, cbAuthData: about.len() as u32, pbTag: tag.as_mut_ptr(), cbTag: 16, ..Default::default() };
    let info = Some(&raw const info as *const c_void);
    // Sicher: alle Zeiger in `info` leben bis zum Ende dieser Funktion, `about` wird nur gelesen
    unsafe {
        let mut k = BCRYPT_KEY_HANDLE::default();
        ok(BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut k, None, key, 0))?;
        let r = if seal { BCryptEncrypt(k, Some(data), info, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0)) } else { BCryptDecrypt(k, Some(data), info, None, Some(&mut out), &mut n, BCRYPT_FLAGS(0)) };
        let _ = BCryptDestroyKey(k);
        ok(r)?;
    }
    Ok(out)
}
fn seal(key: &[u8; 32], about: &str, data: &[u8]) -> Res<String> {
    let (mut nonce, mut tag) = (random()?, [0; 16]);
    let c = gcm(key, about, &mut nonce, data, &mut tag, true)?;
    Ok(b64(&[&nonce[..], &c, &tag].concat()))
}
fn open(key: &[u8; 32], about: &str, blob: &str) -> Res<Vec<u8>> {
    let b = unb64(blob).filter(|b| b.len() >= 28).ok_or("Der Eintrag ist beschädigt.")?;
    let (mut nonce, mut tag) = (b[..12].try_into().unwrap(), b[b.len() - 16..].try_into().unwrap());
    gcm(key, about, &mut nonce, &b[12..b.len() - 16], &mut tag, false).map_err(|_| "Der Eintrag passt nicht zum Schlüssel.".into())
}

// ---------------------------------------------------------------- Verbindung

struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}
/// WinHTTP hat eigene Fehlernummern, zu denen Windows keinen Text kennt
fn offline(e: windows::core::Error) -> String {
    format!("Keine Verbindung zur Zwischenstation (Fehler {}).", e.code().0 & 0xFFFF)
}
fn handle(h: *mut c_void) -> Res<Handle> {
    if h.is_null() { Err(offline(windows::core::Error::from_thread())) } else { Ok(Handle(h)) }
}

/// Rechner, Port, verschlüsselt. Ohne TLS nur auf diesem PC, zum Testen.
fn split(base: &str) -> Res<(&str, u16, bool)> {
    let bad = || "Die Adresse muss mit https:// beginnen.".to_string();
    let (rest, tls) = match (base.strip_prefix("https://"), base.strip_prefix("http://")) {
        (Some(r), _) => (r, true),
        (_, Some(r)) => (r, false),
        _ => return Err(bad()),
    };
    let rest = rest.trim_end_matches('/');
    let (host, port) = match rest.split_once(':') {
        Some((h, p)) => (h, p.parse().map_err(|_| bad())?),
        None => (rest, if tls { 443 } else { 80 }),
    };
    let fine = !host.is_empty() && host.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
    if !fine || (!tls && host != "127.0.0.1" && host != "localhost") { Err(bad()) } else { Ok((host, port, tls)) }
}

fn request(base: &str, token: &str, method: &str, path: &str, body: Option<&Value>) -> Res<(u32, Value)> {
    let (host, port, tls) = split(base)?;
    let body = body.map(Value::to_string).unwrap_or_default();
    let net = offline;
    unsafe {
        let s = handle(WinHttpOpen(&HSTRING::from("Basalt"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 10_000, 10_000, 20_000, 20_000).map_err(net)?;
        let c = handle(WinHttpConnect(s.0, &HSTRING::from(host), port, 0))?;
        let r = handle(WinHttpOpenRequest(c.0, &HSTRING::from(method), &HSTRING::from(path), None, None, std::ptr::null(), if tls { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) }))?;
        // der Zugang soll nie einer Umleitung folgen
        WinHttpSetOption(Some(r.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_le_bytes())).map_err(net)?;
        let head: Vec<u16> = format!("Authorization: Bearer {token}\r\nContent-Type: application/json\r\n").encode_utf16().collect();
        WinHttpSendRequest(r.0, Some(&head), (!body.is_empty()).then_some(body.as_ptr() as *const c_void), body.len() as u32, body.len() as u32, 0).map_err(net)?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(net)?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&raw mut code as *mut c_void), &mut n, std::ptr::null_mut()).map_err(net)?;
        let (mut all, mut buf) = (vec![], vec![0u8; 16384]);
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n).map_err(net)?;
            if n == 0 {
                break;
            }
            all.extend(&buf[..n as usize]);
            if all.len() > 4 << 20 {
                return Err("Die Antwort ist zu groß.".into());
            }
        }
        Ok((code, serde_json::from_slice(&all).unwrap_or(Value::Null)))
    }
}

// ---------------------------------------------------------------- Einrichtung

fn write(f: &Path, v: &Value) -> Res<()> {
    let _ = f.parent().map(std::fs::create_dir_all);
    let tmp = f.with_extension("neu");
    std::fs::write(&tmp, serde_json::to_vec_pretty(v).unwrap()).and_then(|_| std::fs::rename(&tmp, f)).map_err(|e| format!("{}: {e}", f.display()))
}
fn read(f: &Path) -> Value {
    std::fs::read(f).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}))
}

/// Was dieser PC über die Verbindung weiß. Der Schlüssel liegt bei den Einstellungen: wer die lesen kann, liest auch die Notizen.
pub struct Link {
    pub base: String,
    master: [u8; 32],
    token: String,
    key: [u8; 32],
    /// Wörter, deren Notizen und Aufgaben nicht in die Aufgabenliste am Handy gehen; `"ohne": [...]` in handy.json
    skip: Vec<String>,
    /// Bereiche, deren Notizen aufs Handy dürfen. Anfangs keiner: das schaltet nur der Mensch frei.
    pub areas: Vec<String>,
}
impl Link {
    fn new(base: &str, master: [u8; 32]) -> Res<Link> {
        Ok(Link { base: base.trim_end_matches('/').into(), token: b64(&hash(Some(&master), b"basalt zugang")?), key: hash(Some(&master), b"basalt inhalt")?, master, skip: vec![], areas: vec![] })
    }
    /// `None`: noch nicht eingerichtet
    pub fn load(home: &Path) -> Option<Link> {
        let j = read(&home.join("handy.json"));
        let master = unb64(j["schluessel"].as_str()?)?.try_into().ok()?;
        let mut l = Link::new(j["adresse"].as_str().filter(|a| split(a).is_ok())?, master).ok()?;
        if let Some(o) = j["ohne"].as_array() {
            l.skip = o.iter().filter_map(|w| w.as_str().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty())).collect();
        }
        l.areas = j["notizen"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).collect();
        l.areas.sort();
        Some(l)
    }
    /// Ob Filterwörter gesetzt sind, die nie ans Handy gehen
    pub fn has_skip(&self) -> bool {
        !self.skip.is_empty()
    }
    /// Die gesetzten Filterwörter in ihrer Reihenfolge
    pub fn skip_words(&self) -> &[String] {
        &self.skip
    }
    /// Was nie hinausgeht, für die Einstellungen
    pub fn words(&self) -> String {
        match &self.skip[..] {
            [] => "nichts davon".into(),
            [a] => format!("„{a}“"),
            [a @ .., b] => format!("„{}“ oder „{b}“", a.join("“, „")),
        }
    }
    /// Steht im QR-Code. Was hinter # steht, schickt ein Browser nie mit.
    pub fn url(&self) -> String {
        format!("{}/#{}", self.base, b64(&self.master))
    }
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Res<Value> {
        match request(&self.base, &self.token, method, path, body)? {
            (200..=299, j) => Ok(j),
            (401, _) => Err("Die Zwischenstation lehnt den Zugang ab. Richte sie neu ein.".into()),
            (c, _) => Err(format!("Die Zwischenstation antwortet mit Fehler {c}.")),
        }
    }
    /// Löscht alle verschlüsselten Einträge, Stände und Metadaten in der Zwischenstation.
    pub fn wipe(&self) -> Res<()> {
        self.call("DELETE", "/v1/all", None).map(|_| ())
    }
}

/// Für das Einrichten: legt bei Bedarf einen Schlüssel an und nennt den Prüfwert des Zugangs. Der Schlüssel selbst bleibt hier.
pub fn token_hash(home: &Path, fresh: bool) -> Res<String> {
    let f = home.join("handy.json");
    let mut j = read(&f);
    if fresh || j["schluessel"].as_str().and_then(unb64).is_none_or(|k| k.len() != 32) {
        if fresh {
            // Best-effort: alten Stand auf der Zwischenstation leeren, solange der alte Zugang noch gilt
            if let Some(old) = Link::load(home) {
                let _ = old.wipe();
            }
            let _ = std::fs::remove_file(home.join("handy-stand.json"));
        }
        j["schluessel"] = json!(b64(&random::<32>()?));
        write(&f, &j)?;
    }
    let master = unb64(j["schluessel"].as_str().unwrap_or("")).and_then(|k| k.try_into().ok()).ok_or("Schlüssel nicht lesbar")?;
    Ok(hash(None, Link::new("", master)?.token.as_bytes())?.iter().map(|b| format!("{b:02x}")).collect())
}
pub fn set_base(home: &Path, base: &str) -> Res<()> {
    split(base)?;
    let f = home.join("handy.json");
    let mut j = read(&f);
    j["adresse"] = json!(base.trim_end_matches('/'));
    write(&f, &j)
}
/// Zerlegt kommagetrennte Filterwörter, bereinigt und entfernt Doppelte
pub fn parse_skip(input: &str) -> Vec<String> {
    let mut out = vec![];
    for w in input.split([',', ';', '\n']).map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()) {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}
/// Speichert die Filterwörter (`"ohne"`) in `handy.json`; andere Einträge bleiben erhalten
pub fn set_skip(home: &Path, words: &[String]) -> Res<()> {
    let f = home.join("handy.json");
    let mut j = read(&f);
    let mut clean = vec![];
    for w in words.iter().map(|w| w.trim().to_lowercase()).filter(|w| !w.is_empty()) {
        if !clean.contains(&w) {
            clean.push(w);
        }
    }
    j["ohne"] = json!(clean);
    write(&f, &j)
}
/// Gibt die Notizen eines Bereichs fürs Handy frei oder nimmt sie zurück
pub fn share(home: &Path, area: &str, on: bool) -> Res<()> {
    let f = home.join("handy.json");
    let mut j = read(&f);
    let mut l: Vec<String> = j["notizen"].as_array().into_iter().flatten().filter_map(|a| a.as_str().map(String::from)).filter(|a| a != area).collect();
    if on {
        l.push(area.into());
    }
    j["notizen"] = json!(l);
    write(&f, &j)
}
/// Zeile für die Einstellungen
pub fn status(home: &Path) -> String {
    let j = read(&home.join("handy-stand.json"));
    match (j["fehler"].as_str(), j["zuletzt"].as_str()) {
        (Some(e), _) => e.into(),
        (_, Some(z)) => {
            let phone = j["handy"].as_i64().and_then(chrono::DateTime::from_timestamp_millis).map(|d| format!(" · Handy zuletzt da: {}", d.with_timezone(&Local).format("%d.%m. %H:%M")));
            format!("Zuletzt abgeglichen: {z}{}", phone.unwrap_or_default())
        }
        _ => "Noch nicht abgeglichen. Das macht der Helfer, der mit Windows startet.".into(),
    }
}

// ---------------------------------------------------------------- Abgleich

/// Offene Aufgaben nach Bereich. Steht ein Wort aus `skip` im Namen der Notiz oder in der Aufgabe, bleibt sie am PC.
fn tasks(s: &Server, day: chrono::NaiveDate, skip: &[String]) -> Vec<Value> {
    let mut out = vec![];
    for (p, n) in s.v.notes.iter().filter(|(p, _)| !crate::cosmos::skipped(p, &s.cfg.tpl_dir)) {
        let area = if s.c.by_path.contains_key(p) { s.area(p) } else { "Tagesnotizen" };
        let hidden = |t: &str| skip.iter().any(|w| t.to_lowercase().contains(w.as_str()));
        if n.meta.prop("status").first().is_some_and(|x| x == "erledigt") || hidden(p) {
            continue;
        }
        for (_, _, t) in logs::task_lines(n).into_iter().filter(|t| t.1 == ' ' && !t.2.is_empty() && !hidden(&t.2)) {
            let (d, short) = logs::task_day(&t, day).map_or((None, None), |(d, x)| (Some(d.to_string()), Some(x)));
            out.push(json!({"bereich": area, "notiz": p, "text": t, "tag": d, "kurz": short}));
        }
    }
    // ponytail: 600 reichen für den Alltag, mehr würde den Stand unnötig aufblähen
    out.truncate(600);
    out
}

/// Notizen der freigegebenen Bereiche. Kommt ein Wort aus `skip` darin vor, bleibt die Notiz am PC.
fn shared(s: &Server, areas: &[String], skip: &[String]) -> Value {
    let mut out = vec![];
    for (p, n) in s.v.notes.iter().filter(|(p, _)| s.c.by_path.contains_key(*p)) {
        let area = s.area(p);
        if !areas.iter().any(|a| a == area) {
            continue;
        }
        let low = format!("{p}\n{}", n.text).to_lowercase();
        if skip.iter().any(|w| low.contains(w.as_str())) {
            continue;
        }
        let m = n.mtime.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        out.push(json!({"p": p, "b": area, "m": m, "t": n.text[n.meta.body..]}));
    }
    json!(out)
}

/// Was das Handy zeigt: 8 Tage, Fristen, Aufgaben, Routinen, Log der letzten acht Wochen, Gewicht
fn state(s: &Server, day: chrono::NaiveDate, skip: &[String]) -> Value {
    let build = |k: i64| Today::build(&s.v, &s.cfg, s.dates.as_deref(), day + Duration::days(k));
    let t = build(0);
    // gilt auch hier: was aus vertraulichen Notizen kommt, bleibt am PC. Kalender und eigene Logs gehen mit.
    let hidden = |t: &str| skip.iter().any(|w| t.to_lowercase().contains(w.as_str()));
    let mut items = vec![];
    for k in 0..8 {
        let d = day + Duration::days(k);
        // heute samt Liegengebliebenem
        for i in build(k).now.iter().filter(|i| k == 0 || i.day == d) {
            let (from, note, tick) = match &i.from {
                From::Calendar(_) => ("kalender", None, i.kind < logs::IDEA),
                From::Routine(_) => ("routine", None, true),
                From::Task(n, _) => ("aufgabe", Some(n), true),
                From::Due(_) => ("frist", None, false),
            };
            if let From::Task(n, _) | From::Due(n) = &i.from {
                if hidden(n) || hidden(&i.text) {
                    continue;
                }
            }
            items.push(json!({"tag": i.day.to_string(), "zeit": i.time.map(|z| z.format("%H:%M").to_string()), "text": i.text, "art": KINDS[i.kind].id, "fertig": i.done, "aus": i.skip, "von": from, "notiz": note, "haken": tick}));
        }
    }
    let free = |l: &&(chrono::NaiveDate, String, String)| !hidden(&l.1) && !hidden(&l.2);
    let mut limits: Vec<_> = t.limits.iter().filter(free).collect();
    // war die gezeigte Fassung vertraulich, tritt eine andere an ihre Stelle
    for l in t.twins.iter().filter(free) {
        if !limits.iter().any(|x| x.0 == l.0) {
            limits.push(l);
        }
    }
    limits.sort();
    let since = day - Duration::days(56);
    let log: Vec<_> = t.entries.iter().filter(|e| e.day >= since).collect();
    json!({
        "v": 1, "heute": day.to_string(), "posten": items, "rhythmus": t.rhythm.iter().filter(|r| !hidden(r)).collect::<Vec<_>>(), "kalender": t.synced, "ziel": t.goal,
        "fristen": limits.iter().take(30).map(|l| json!({"tag": l.0.to_string(), "text": l.1})).collect::<Vec<_>>(),
        "aufgaben": tasks(s, day, skip),
        "routinen": t.routines.iter().map(|r| json!({"text": r.text, "zeit": r.time.map(|z| z.format("%H:%M").to_string()), "art": KINDS[r.kind].id, "tage": r.days})).collect::<Vec<_>>(),
        "log": log[log.len().saturating_sub(800)..].iter().map(|e| json!({"tag": e.day.to_string(), "zeit": e.time, "art": KINDS[e.kind].id, "text": e.text})).collect::<Vec<_>>(),
        "gewicht": t.weight.iter().rev().take(200).rev().map(|w| json!([w.0.to_string(), w.1])).collect::<Vec<_>>(),
    })
}

pub struct Agent {
    home: PathBuf,
    server: Server,
    /// zuletzt geschickter Stand und wann
    sent: Option<(Value, chrono::DateTime<Local>)>,
    near: bool,
    seen: Option<i64>,
}
impl Agent {
    pub fn new(home: PathBuf) -> Agent {
        Agent { server: Server::new(home.clone()), home, sent: None, near: false, seen: None }
    }

    /// Einmal abgleichen. Erst wenn ein Eintrag in den Notizen steht, verschwindet er aus der Zwischenstation.
    pub fn tick(&mut self, l: &Link) -> Res<()> {
        let f = self.home.join("handy-stand.json");
        let mut mem = read(&f);
        let mut done: Vec<String> = mem["erledigt"].as_array().into_iter().flatten().filter_map(|i| i.as_str().map(String::from)).collect();
        let (mut after, mut now, mut stuck) = (0, vec![], vec![]);
        self.near = false;
        loop {
            let j = l.call("GET", &format!("/v1/ops?after={after}"), None)?;
            // das Handy ist gerade offen: dann lohnt schnelles Nachsehen
            self.near |= j["handy"].as_i64().is_some_and(|ms| Local::now().timestamp_millis() - ms < 90_000);
            mem["handy"] = j["handy"].clone();
            let Some(list) = j["items"].as_array().filter(|a| !a.is_empty()) else { break };
            for o in list {
                let (Some(seq), Some(id), Some(blob)) = (o["seq"].as_i64(), o["id"].as_str(), o["blob"].as_str()) else { return Err("Die Zwischenstation antwortet unverständlich.".into()) };
                after = after.max(seq);
                // schon eingetragen, nur die Bestätigung ging verloren
                let r = if done.iter().any(|d| d == id) { Ok(String::new()) } else { self.apply(l, id, blob) };
                match r {
                    Ok(_) => {
                        now.push(id.to_string());
                        // sofort merken: Anhängen und Anlegen darf nach einem Absturz nicht doppelt kommen
                        if !done.iter().any(|d| d == id) {
                            done.push(id.to_string());
                            mem["erledigt"] = json!(done);
                            write(&f, &mem)?;
                        }
                    }
                    Err(e) => stuck.push(json!({"id": id, "grund": e})),
                }
            }
            if list.len() < 50 {
                break;
            }
        }
        if now.is_empty() {
            self.seen = mem["handy"].as_i64();
        } else {
            done.retain(|d| !now.contains(d));
            done.extend(now.iter().cloned());
            done.drain(..done.len().saturating_sub(1000));
            mem["erledigt"] = json!(done);
            write(&f, &mem)?;
        }
        self.server.fresh()?;
        let t = Local::now();
        let mut s = state(&self.server, t.date_naive(), &l.skip);
        s["erledigt"] = json!(done);
        s["haengt"] = json!(stuck);
        s["notizen"] = json!(self.notes(l, &mut mem, &f)?);
        // alle 30 Minuten auch ohne Änderung, damit das Handy sieht, dass der PC noch da ist
        if self.sent.as_ref().is_none_or(|(old, at)| *old != s || t - *at > Duration::minutes(30)) {
            let mut full = s.clone();
            full["stand"] = json!(t.to_rfc3339_opts(chrono::SecondsFormat::Secs, false));
            l.call("PUT", "/v1/state", Some(&json!({"blob": seal(&l.key, "stand", full.to_string().as_bytes())?})))?;
            self.sent = Some((s, t));
        }
        for c in now.chunks(100) {
            l.call("POST", "/v1/ops/done", Some(&json!({"ids": c})))?;
        }
        Ok(())
    }

    /// Schickt die freigegebenen Notizen, wenn sich etwas geändert hat. Nach dem Abschalten geht einmal eine leere Liste hinaus, damit nichts liegen bleibt.
    fn notes(&mut self, l: &Link, mem: &mut Value, f: &Path) -> Res<Option<i64>> {
        if l.areas.is_empty() && mem["notiz_nr"].is_null() {
            return Ok(None);
        }
        let all = shared(&self.server, &l.areas, &l.skip).to_string();
        let sum = b64(&hash(Some(&l.key), all.as_bytes())?);
        if mem["notiz_summe"] != json!(sum) {
            if all.len() > 1_200_000 {
                return Err("Die freigegebenen Notizen sind zu groß fürs Handy. Nimm einen Bereich heraus.".into());
            }
            let r = l.call("PUT", "/v1/notes", Some(&json!({"blob": seal(&l.key, "notizen", all.as_bytes())?})))?;
            mem["notiz_summe"] = json!(sum);
            mem["notiz_nr"] = r["nr"].clone();
            write(f, mem)?;
        }
        Ok(mem["notiz_nr"].as_i64())
    }

    fn apply(&mut self, l: &Link, id: &str, blob: &str) -> Res<String> {
        let op: Value = serde_json::from_slice(&open(&l.key, &format!("op:{id}"), blob)?).map_err(|_| "Der Eintrag ist beschädigt.")?;
        // das Handy darf loggen, Aufgaben pflegen, Notizen anlegen, ergänzen und konfliktsicher bearbeiten; löschen nicht
        if !matches!(op["op"].as_str(), Some("nachtragen" | "haken" | "verschieben" | "streichen" | "bessern" | "aufgabe" | "umbenennen" | "neu" | "anhaengen" | "ersetzen")) {
            return Err("Das darf das Handy nicht.".into());
        }
        self.server.fresh()?;
        // ein offenes Fenster aus einer älteren Fassung kennt Neues noch nicht
        self.server.change(op).map_err(|e| if e.starts_with("Unbekannte Änderung") { "Starte Basalt am PC einmal neu, dann klappt das.".into() } else { e })
    }
}

/// Läuft im Helfer mit, solange Windows läuft
pub fn run(home: PathBuf) {
    let f = home.join("handy-stand.json");
    let mut a = Agent::new(home.clone());
    let mut fails = 0;
    loop {
        if let Some(l) = Link::load(&home) {
            let r = a.tick(&l);
            fails = if r.is_err() { (fails + 1).min(10) } else { 0 };
            let mut j = read(&f);
            let old = j.clone();
            j["fehler"] = json!(r.err());
            if let Some(ms) = a.seen {
                // auf zehn Minuten genau
                j["handy"] = json!(ms / 600_000 * 600_000);
            }
            if fails == 0 {
                // auf zehn Minuten genau, damit nicht ständig geschrieben wird
                j["zuletzt"] = json!(Local::now().format("%d.%m. %H:%M").to_string().split_at(11).0.to_string() + "0");
            }
            if j != old {
                let _ = write(&f, &j);
            }
        }
        // ponytail: nachfragen statt Dauerverbindung; WebSocket, wenn es sofort sein muss
        std::thread::sleep(std::time::Duration::from_secs(if fails > 0 { 30 * (1 + fails) } else if a.near { 4 } else { 30 }));
    }
}

// ---------------------------------------------------------------- QR-Code

const N: usize = 37;
/// QR-Code fester Größe (Version 5, Stufe L): reicht für 106 Zeichen, also für jede übliche Adresse samt Schlüssel
pub fn qr(text: &str) -> Option<[[bool; N]; N]> {
    let b = text.as_bytes();
    if b.len() > 106 {
        return None;
    }
    // Kopf (Art 4, Länge), Daten um ein halbes Byte verschoben, Füllbytes
    let mut w = vec![0x40 | (b.len() >> 4) as u8];
    let mut rest = (b.len() & 15) as u8;
    for c in b {
        w.push(rest << 4 | c >> 4);
        rest = c & 15;
    }
    w.push(rest << 4);
    (0..108 - w.len()).for_each(|i| w.push([0xEC, 0x11][i % 2]));
    // Reed-Solomon, 26 Prüfbytes
    let mul = |a: u8, b: u8| (0..8).rev().fold(0u8, |z, i| (z << 1) ^ if z & 128 > 0 { 0x1D } else { 0 } ^ if b >> i & 1 > 0 { a } else { 0 });
    let mut poly = [0u8; 26];
    poly[25] = 1;
    let mut root = 1;
    for _ in 0..26 {
        for j in 0..26 {
            poly[j] = mul(poly[j], root) ^ if j < 25 { poly[j + 1] } else { 0 };
        }
        root = mul(root, 2);
    }
    let mut ecc = [0u8; 26];
    for c in &w {
        let f = c ^ ecc[0];
        ecc.copy_within(1.., 0);
        ecc[25] = 0;
        ecc.iter_mut().zip(poly).for_each(|(e, p)| *e ^= mul(p, f));
    }
    w.extend(ecc);

    // m[y][x], None: noch frei
    let mut m = [[None; N]; N];
    for i in 0..N {
        m[6][i] = Some(i % 2 == 0);
        m[i][6] = Some(i % 2 == 0);
    }
    for (cx, cy) in [(3i32, 3i32), (N as i32 - 4, 3), (3, N as i32 - 4)] {
        for dy in -4..=4i32 {
            for dx in -4..=4i32 {
                let (x, y, d) = (cx + dx, cy + dy, dx.abs().max(dy.abs()));
                if (0..N as i32).contains(&x) && (0..N as i32).contains(&y) {
                    m[y as usize][x as usize] = Some(d != 2 && d != 4);
                }
            }
        }
    }
    for y in 28..33usize {
        for x in 28..33usize {
            m[y][x] = Some(x.abs_diff(30).max(y.abs_diff(30)) != 1);
        }
    }
    // Stufe L, Muster 0
    let bit = |i: usize| Some(0x77C4 >> i & 1 == 1);
    for i in 0..15 {
        let (x, y) = match i { 0..=5 => (8, i), 6 => (8, 7), 7 => (8, 8), 8 => (7, 8), _ => (14 - i, 8) };
        m[y][x] = bit(i);
        let (x, y) = if i < 8 { (N - 1 - i, 8) } else { (8, N - 15 + i) };
        m[y][x] = bit(i);
    }
    m[N - 8][8] = Some(true);

    let mut out = [[false; N]; N];
    let (mut i, mut up, mut right) = (0, true, N - 1);
    while right >= 1 {
        for v in 0..N {
            let y = if up { N - 1 - v } else { v };
            for x in [right, right - 1] {
                out[y][x] = m[y][x].unwrap_or_else(|| {
                    let d = w.get(i / 8).is_some_and(|c| c >> (7 - i % 8) & 1 == 1);
                    i += 1;
                    d ^ ((x + y) % 2 == 0)
                });
            }
        }
        up = !up;
        // die Taktspalte 6 zählt nicht mit
        right = if right == 8 { 5 } else { right.saturating_sub(2) };
    }
    (0..N).for_each(|y| out[y][6] = m[y][6].unwrap());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seals_and_opens() {
        for n in 0..20u8 {
            let d: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(unb64(&b64(&d)), Some(d));
        }
        assert_eq!(b64(b"Basalt?>"), "QmFzYWx0Pz4");
        assert!(unb64("a b").is_none());
        // bekannter Wert: SHA-256 und HMAC (RFC 4231, Fall 2)
        assert_eq!(b64(&hash(None, b"abc").unwrap()), "ungWv48Bz-pBQUDeXa4iI7ADYaOWF3qctBD_YfIAFa0");
        assert_eq!(hash(Some(b"Jefe"), b"what do ya want for nothing?").unwrap()[..4], [0x5b, 0xdc, 0xc1, 0x46]);
        let l = Link::new("https://x.de/", [7; 32]).unwrap();
        // dieselben Werte prüft die App in Kotlin: beide Seiten müssen zueinander passen
        assert_eq!((l.token.as_str(), b64(&l.key).as_str()), (TOKEN, KEY));
        assert_eq!(open(&l.key, "op:1", BLOB).unwrap(), "Größe".as_bytes());
        let s = seal(&l.key, "op:1", "Größe".as_bytes()).unwrap();
        assert_eq!(open(&l.key, "op:1", &s).unwrap(), "Größe".as_bytes());
        // falscher Platz, falscher Schlüssel, verändert
        assert!(open(&l.key, "op:2", &s).is_err() && open(&[8; 32], "op:1", &s).is_err() && open(&l.key, "op:1", &s[1..]).is_err() && open(&l.key, "op:1", "").is_err());
        assert_eq!(l.url(), format!("https://x.de/#{}", b64(&[7; 32])));
    }
    const TOKEN: &str = "x-hw0j9ndCYcnOLr_ypLwagaplMBsra9iaUCbs5LsKs";
    const KEY: &str = "YiBcH4-OFd3XVdhCDcuD0sOo_5YtzWBVEKxXUj7ieUY";
    const BLOB: &str = "CQkJCQkJCQkJCQkJYIDygfJWzNthcnDH5db9t4vc2fxqy9A";

    #[test]
    fn sha256_hex_matches_standard_vector() {
        assert_eq!(sha256_hex(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(sha256_hex(b"").unwrap(), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    #[test]
    fn agent_apply_allows_ersetzen_and_rejects_stale_hash() {
        let d = std::env::temp_dir().join(format!("basalt-sync-ersetzen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (home, notes) = (d.join("heim"), d.join("notizen"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&notes).unwrap();
        let front = "---\ntyp: wissen\n---\n";
        let body = "# Idee\nAlter Text\n";
        std::fs::write(notes.join("Idee.md"), format!("{front}{body}")).unwrap();
        std::fs::write(home.join("settings.json"), json!({"last": notes}).to_string()).unwrap();

        let l = Link::new("https://example.workers.dev", [7; 32]).unwrap();
        let mut a = Agent::new(home.clone());
        let basis = sha256_hex(body.as_bytes()).unwrap();
        let op1 = json!({"op": "ersetzen", "notiz": "Idee.md", "basis": basis, "text": "# Idee\nVom Handy bearbeitet\n"});
        let blob1 = seal(&l.key, "op:op1", op1.to_string().as_bytes()).unwrap();
        assert!(a.apply(&l, "op1", &blob1).unwrap().contains("Idee.md"));
        assert_eq!(std::fs::read_to_string(notes.join("Idee.md")).unwrap(), format!("{front}# Idee\nVom Handy bearbeitet\n"));

        // PC ändert die Notiz: alter Basis-Hash wird von Agent::apply abgewiesen (wird zu stuck)
        std::fs::write(notes.join("Idee.md"), format!("{front}# Idee\nNeu vom PC geschrieben\n")).unwrap();
        let mut a2 = Agent::new(home);
        let op2 = json!({"op": "ersetzen", "notiz": "Idee.md", "basis": basis, "text": "# Idee\nVeraltet\n"});
        let blob2 = seal(&l.key, "op:op2", op2.to_string().as_bytes()).unwrap();
        assert!(a2.apply(&l, "op2", &blob2).unwrap_err().contains("inzwischen geändert"));
        assert_eq!(std::fs::read_to_string(notes.join("Idee.md")).unwrap(), format!("{front}# Idee\nNeu vom PC geschrieben\n"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn only_safe_addresses() {
        assert_eq!(split("https://a.b.workers.dev/"), Ok(("a.b.workers.dev", 443, true)));
        assert_eq!(split("http://127.0.0.1:5173"), Ok(("127.0.0.1", 5173, false)));
        for b in ["http://a.de", "ftp://a", "https://", "https://a.de/pfad", "https://a@b.de", "a.de", "http://localhost.evil.de"] {
            assert!(split(b).is_err(), "{b}");
        }
    }

    #[test]
    fn skip_words_round_trip_and_preserve_link() {
        assert_eq!(parse_skip(" Privat, vertraulich ; PRIVAT ,, Arzt \n "), ["privat", "vertraulich", "arzt"]);
        assert!(parse_skip(" , ; ").is_empty());

        let d = std::env::temp_dir().join(format!("basalt-sync-skip-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let _ = token_hash(&d, true).unwrap();
        set_base(&d, "https://example.workers.dev").unwrap();
        share(&d, "Kanu", true).unwrap();

        set_skip(&d, &parse_skip("Privat, Vertraulich, privat,  ")).unwrap();
        let l = Link::load(&d).unwrap();
        assert_eq!(l.base, "https://example.workers.dev");
        assert_eq!(l.areas, ["Kanu"]);
        assert!(l.has_skip());
        assert_eq!(l.skip_words().to_vec(), ["privat", "vertraulich"]);
        assert_eq!(l.words(), "„privat“ oder „vertraulich“");

        set_skip(&d, &[]).unwrap();
        let l = Link::load(&d).unwrap();
        assert!(!l.has_skip());
        assert_eq!(l.areas, ["Kanu"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn reset_wipes_relay_and_clears_local_sync_state() {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let spawn_once = |status: &'static str, body: &'static str| -> (u16, std::thread::JoinHandle<String>) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();
            let handle = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).into_owned();
                let resp = format!("HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                let _ = stream.write_all(resp.as_bytes());
                req
            });
            (port, handle)
        };

        let d = std::env::temp_dir().join(format!("basalt-sync-reset-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let old_hash = token_hash(&d, true).unwrap();
        let (port, handle) = spawn_once("200 OK", r#"{"ok":true}"#);
        let base = format!("http://127.0.0.1:{port}");
        set_base(&d, &base).unwrap();
        share(&d, "Kanu", true).unwrap();
        set_skip(&d, &["privat".into()]).unwrap();
        let old_token = Link::load(&d).unwrap().token;
        std::fs::write(d.join("handy-stand.json"), r#"{"erledigt":["x"],"handy":123}"#).unwrap();

        let new_hash = token_hash(&d, true).unwrap();
        let got = handle.join().unwrap();
        assert!(got.starts_with("DELETE /v1/all "), "{got}");
        assert!(got.contains(&format!("Authorization: Bearer {old_token}")), "{got}");
        assert_ne!(old_hash, new_hash);
        assert!(!d.join("handy-stand.json").exists());
        let l = Link::load(&d).unwrap();
        assert_eq!(l.base, base);
        assert_eq!(l.areas, ["Kanu"]);
        assert_eq!(l.skip_words().to_vec(), ["privat"]);

        // Auch wenn die Zwischenstation mit Fehler antwortet, klappt der Wechsel
        let (port2, handle2) = spawn_once("500 Internal Server Error", r#"{"error":"boom"}"#);
        set_base(&d, &format!("http://127.0.0.1:{port2}")).unwrap();
        std::fs::write(d.join("handy-stand.json"), r#"{"fehler":"alt"}"#).unwrap();
        let rotated = token_hash(&d, true).unwrap();
        let _ = handle2.join().unwrap();
        assert_ne!(rotated, new_hash);
        assert!(!d.join("handy-stand.json").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Prüft ein anderes Programm: BASALT_QR=datei.pbm cargo test qr_picture
    #[test]
    fn qr_picture() {
        let t = format!("https://basalt-sync.beispiel-name.workers.dev/#{}", b64(&[7; 32]));
        let q = qr(&t).unwrap();
        assert!(qr(&"x".repeat(106)).is_some() && qr(&"x".repeat(107)).is_none());
        // Sucher, Takt und fester Punkt
        assert!(q[0][..7].iter().all(|b| *b) && !q[7][7] && q[6][8] && !q[6][9] && q[29][8] && q[30][30] && !q[29][30]);
        if let Some(f) = std::env::var_os("BASALT_QR") {
            let w = (N + 8) * 8;
            let px: String = (0..w * w).map(|i| { let (x, y) = (i % w / 8, i / w / 8); if (4..N + 4).contains(&x) && (4..N + 4).contains(&y) && q[y - 4][x - 4] { "1 " } else { "0 " } }).collect();
            std::fs::write(f, format!("P1\n{w} {w}\n{px}\n")).unwrap();
        }
    }

    /// Mit laufender Zwischenstation: BASALT_RELAY=http://127.0.0.1:5173, Zugang aus dem Schlüssel [7; 32]
    #[test]
    #[ignore]
    fn phone_to_notes_and_back() {
        let d = std::env::temp_dir().join(format!("basalt-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (home, notes) = (d.join("heim"), d.join("notizen"));
        std::fs::create_dir_all(&notes).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(notes.join("Routinen.md"), "- täglich 17:00 Gym: Legday #training").unwrap();
        std::fs::write(home.join("settings.json"), json!({"last": notes}).to_string()).unwrap();
        let base = std::env::var("BASALT_RELAY").unwrap();
        write(&home.join("handy.json"), &json!({"schluessel": b64(&[7; 32]), "adresse": base, "ohne": ["privat", "vertraulich"]})).unwrap();
        let l = Link::load(&home).unwrap();
        let mut a = Agent::new(home.clone());
        let now = Local::now();
        let (made, today) = (now.to_utc().to_rfc3339(), now.date_naive().to_string());
        let push = |id: &str, op: Value| l.call("POST", "/v1/ops", Some(&json!({"items": [{"id": id, "blob": seal(&l.key, &format!("op:{id}"), op.to_string().as_bytes()).unwrap()}]}))).unwrap();
        let waiting = || l.call("GET", "/v1/ops", None).unwrap()["items"].as_array().unwrap().iter().map(|i| i["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let look = || -> Value { serde_json::from_slice(&open(&l.key, "stand", l.call("GET", "/v1/state", None).unwrap()["blob"].as_str().unwrap()).unwrap()).unwrap() };
        push("e2e-1", json!({"op": "nachtragen", "text": "72,8 kg", "erstellt": made}));
        push("e2e-2", json!({"op": "haken", "tag": today, "zeit": "17:00", "text": "Gym: Legday", "art": "training", "an": true, "erstellt": made}));
        push("e2e-3", json!({"op": "aendern", "notiz": "Routinen", "alt": "Gym", "neu": "x"}));
        push("e2e-4", json!({"op": "nachtragen", "text": "Gewicht", "erstellt": made}));
        a.tick(&l).unwrap();
        assert_eq!(waiting(), ["e2e-3", "e2e-4"]);
        let s = look();
        assert_eq!((s["erledigt"].clone(), s["haengt"].as_array().unwrap().len()), (json!(["e2e-1", "e2e-2"]), 2));
        assert!(s["posten"].as_array().unwrap().len() == 8 && s["posten"][0]["fertig"] == true && s["posten"][1]["fertig"] == false, "{s}");
        assert_eq!(s["gewicht"], json!([[today, 72.8]]));
        std::fs::write(notes.join("Plan.md"), "- [ ] Reifen holen\n").unwrap();
        std::fs::create_dir_all(notes.join("Privat")).unwrap();
        std::fs::write(notes.join("Privat/Geheim.md"), format!("- [ ] bleibt am PC\n- [ ] Bis {}: geheim heute\n- Abgabe {} geheim\n", now.format("%-d.%-m."), (now + Duration::days(9)).format("%d.%m.%Y"))).unwrap();
        std::fs::write(notes.join("Uni.md"), format!("- Abgabe Bericht {}\n- Privat-Abgabe {}\n", (now + Duration::days(9)).format("%d.%m.%Y"), (now + Duration::days(8)).format("%d.%m.%Y"))).unwrap();
        push("e2e-5", json!({"op": "verschieben", "notiz": "Plan.md", "aufgabe": "Reifen holen", "auf": (now.date_naive() + Duration::days(3)).to_string()}));
        push("e2e-6", json!({"op": "bessern", "tag": today, "zeit": now.format("%H:%M").to_string(), "text": "72,8 kg", "art": "gewicht", "neu": {"text": "72,9 kg"}}));
        a.tick(&l).unwrap();
        let s = look();
        assert!(s["aufgaben"].as_array().unwrap().len() == 1 && s["aufgaben"][0]["kurz"] == "Reifen holen" && s["routinen"][0]["tage"] == json!(vec![true; 7]) && s["gewicht"][0][1] == 72.9, "{s}");
        assert!(s["notizen"].is_null());
        assert!(!s.to_string().contains("geheim") && !s.to_string().contains("Privat") && s["fristen"].as_array().unwrap().len() == 1, "{s}");
        // Notizen erst nach Freigabe, ohne Vertrauliches; nach dem Abschalten ist die Station wieder leer
        std::fs::write(notes.join("Boot.md"), "---\nbereich: \"[[Kanu]]\"\n---\n# Boot\nText").unwrap();
        std::fs::write(notes.join("Kanu.md"), "---\ntyp: bereich\n---\n# Kanu\n").unwrap();
        std::fs::write(notes.join("Chef.md"), "---\nbereich: \"[[Kanu]]\"\n---\nPrivat intern").unwrap();
        share(&home, "Kanu", true).unwrap();
        let on = Link::load(&home).unwrap();
        a.tick(&on).unwrap();
        let fetch = || -> Value { serde_json::from_slice(&open(&l.key, "notizen", l.call("GET", "/v1/notes?nr=0", None).unwrap()["blob"].as_str().unwrap()).unwrap()).unwrap() };
        let names: Vec<String> = fetch().as_array().unwrap().iter().map(|n| n["p"].as_str().unwrap().into()).collect();
        assert!(names.contains(&"Boot.md".into()) && !names.contains(&"Chef.md".into()), "{names:?}");
        assert!(look()["notizen"].is_i64());
        push("e2e-8", json!({"op": "anhaengen", "notiz": "Boot.md", "text": "vom Handy"}));
        a.tick(&on).unwrap();
        assert!(std::fs::read_to_string(notes.join("Boot.md")).unwrap().ends_with("vom Handy\n"));
        share(&home, "Kanu", false).unwrap();
        a.tick(&Link::load(&home).unwrap()).unwrap();
        assert_eq!(fetch(), json!([]));
        push("e2e-7", json!({"op": "bessern", "tag": today, "zeit": now.format("%H:%M").to_string(), "text": "72,9 kg", "art": "gewicht", "neu": {"text": "72,8 kg"}}));
        // Wiederholung ändert nichts, falscher Zugang kommt nicht hinein
        push("e2e-1", json!({"op": "nachtragen", "text": "72,8 kg", "erstellt": made}));
        a.tick(&l).unwrap();
        assert_eq!(look()["log"].as_array().unwrap().len(), 2);
        assert!(Link::new(&base, [8; 32]).unwrap().call("GET", "/v1/ops", None).unwrap_err().contains("lehnt den Zugang ab"));
        l.call("POST", "/v1/ops/done", Some(&json!({"ids": ["e2e-3", "e2e-4"]}))).unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Messung, nur lesend: BASALT_ORDNER=… cargo test --release cost_of_a_round -- --ignored --nocapture
    #[test]
    #[ignore]
    fn cost_of_a_round() {
        let d = std::env::temp_dir().join(format!("basalt-messung-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("settings.json"), json!({"last": std::env::var("BASALT_ORDNER").unwrap(), "cortex": {"termine": std::env::var("BASALT_TERMINE").ok()}}).to_string()).unwrap();
        let mut s = Server::new(d.clone());
        for _ in 0..4 {
            let t = std::time::Instant::now();
            s.fresh().unwrap();
            let a = t.elapsed();
            let n = state(&s, Local::now().date_naive(), &["privat".into()]).to_string().len();
            println!("einlesen {a:?}, zusammen {:?}, {n} Bytes", t.elapsed());
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
