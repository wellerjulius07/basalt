//! Bedient die App wie ein Mensch: tippen, klicken, ziehen – ohne Fenster.
use super::*;
use eframe::egui::{Event, PointerButton, Pos2, RawInput, Rect, Shape, pos2};

struct Bot {
    ctx: egui::Context,
    app: App,
    out: Vec<egui::epaint::ClippedShape>,
    cursor: egui::CursorIcon,
    t: f64,
    mods: Modifiers,
    size: Vec2,
}

impl Bot {
    fn new(name: &str) -> Bot {
        let dir = std::env::temp_dir().join(format!("basalt-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        demo::write(&dir, true).unwrap();
        let ctx = egui::Context::default();
        let a = Args { shot: Some("unbenutzt.png".into()), vault: Some(dir), ..Default::default() };
        let app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), a);
        let mut b = Bot { ctx, app, out: vec![], cursor: Default::default(), t: 0.0, mods: NO, size: vec2(1440.0, 900.0) };
        b.wait(4);
        b
    }
    fn frame(&mut self, mut events: Vec<Event>) {
        self.t += 1.0 / 60.0;
        events.insert(0, Event::ModifiersChanged(self.mods));
        let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)), time: Some(self.t), events, focused: true, ..Default::default() };
        let (ctx, app) = (self.ctx.clone(), &mut self.app);
        let mut o = self.ctx.run_ui(raw, |ui| {
            app.shortcuts(&ctx);
            app.frame_ui(ui);
            app.upkeep(&ctx);
        });
        o.textures_delta.clear();
        self.cursor = o.platform_output.cursor_icon;
        self.out = std::mem::take(&mut o.shapes);
    }
    fn wait(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(vec![]);
        }
    }
    fn key(&mut self, m: Modifiers, k: Key) {
        // so meldet Windows die Strg-Taste
        self.mods = Modifiers { ctrl: m.command, ..m };
        for pressed in [true, false] {
            self.frame(vec![Event::Key { key: k, physical_key: None, pressed, repeat: false, modifiers: self.mods }]);
        }
        self.mods = NO;
        self.wait(2);
    }
    fn typ(&mut self, s: &str) {
        for c in s.chars() {
            if c == '\n' {
                self.key(NO, Key::Enter);
            } else {
                self.frame(vec![Event::Text(c.into())]);
            }
        }
        self.wait(2);
    }
    fn button(&self, p: Pos2, pressed: bool) -> Event {
        Event::PointerButton { pos: p, button: PointerButton::Primary, pressed, modifiers: self.mods }
    }
    fn click(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
        self.wait(1);
        let (a, b) = (self.button(p, true), self.button(p, false));
        self.frame(vec![a]);
        self.frame(vec![b]);
        self.wait(3);
        // damit der nächste Klick kein Doppelklick wird
        self.t += 1.0;
    }
    fn double(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
        for _ in 0..2 {
            let (a, b) = (self.button(p, true), self.button(p, false));
            self.frame(vec![a]);
            self.frame(vec![b]);
        }
        self.wait(3);
        self.t += 1.0;
    }
    /// Rechtsklick und dann ein Punkt im Menü
    fn menu(&mut self, at: &str, item: &str) {
        let p = self.seek(at, self.all()).unwrap_or_else(|| panic!("„{at}“ ist nicht zu sehen"));
        self.frame(vec![Event::PointerMoved(p)]);
        self.wait(1);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton { pos: p, button: PointerButton::Secondary, pressed, modifiers: NO }]);
        }
        self.wait(5);
        self.press(item);
        self.wait(5);
    }
    fn drag(&mut self, a: Pos2, b: Pos2) {
        self.frame(vec![Event::PointerMoved(a)]);
        self.wait(1);
        let e = self.button(a, true);
        self.frame(vec![e]);
        for i in 1..=8 {
            self.frame(vec![Event::PointerMoved(a + (b - a) * (i as f32 / 8.0))]);
        }
        let e = self.button(b, false);
        self.frame(vec![e]);
        self.wait(3);
        self.t += 1.0;
    }
    /// Mitte eines sichtbaren Textes
    fn seek(&self, s: &str, area: Rect) -> Option<Pos2> {
        fn walk(x: &Shape, s: &str, area: Rect, clip: Rect, hit: &mut Option<Pos2>) {
            match x {
                Shape::Vec(v) => v.iter().for_each(|x| walk(x, s, area, clip, hit)),
                Shape::Text(t) => {
                    if let Some(i) = t.galley.text().find(s) {
                        let c = t.galley.text()[..i].chars().count() + s.chars().count() / 2;
                        let p = t.pos + t.galley.pos_from_cursor(egui::text::CCursor::new(c)).center().to_vec2();
                        if area.contains(p) && clip.contains(p) {
                            *hit = Some(p);
                        }
                    }
                }
                _ => {}
            }
        }
        let mut hit = None;
        self.out.iter().for_each(|c| walk(&c.shape, s, area, c.clip_rect, &mut hit));
        hit
    }
    fn all(&self) -> Rect {
        Rect::from_min_size(Pos2::ZERO, self.size)
    }
    fn press(&mut self, s: &str) {
        let p = self.seek(s, self.all()).unwrap_or_else(|| panic!("„{s}“ ist nicht zu sehen"));
        self.click(p);
    }
    fn text(&self) -> &str {
        &self.app.v.notes[&self.app.note().unwrap()].text
    }
    fn disk(&self, p: &str) -> String {
        std::fs::read_to_string(self.app.v.abs(p)).unwrap_or_default()
    }
    fn end(self) {
        let _ = std::fs::remove_dir_all(&self.app.v.root);
    }
}

#[test]
fn write_link_and_save() {
    let mut b = Bot::new("schreiben");
    b.key(CT, Key::N);
    assert_eq!(b.app.note().as_deref(), Some("Unbenannt.md"));
    b.typ("# Plan\n- eins\nzwei");
    assert_eq!(b.text(), "# Plan\n- eins\n- zwei");
    // zweimal Enter beendet die Liste
    b.typ("\n\n");
    assert_eq!(b.text(), "# Plan\n- eins\n- zwei\n");
    b.typ("Siehe [[Tomat");
    b.key(NO, Key::Enter);
    assert!(b.text().ends_with("Siehe [[Tomaten]]"), "{}", b.text());
    b.typ(" wort");
    b.key(CT, Key::B);
    assert!(b.text().ends_with("**wort**"), "{}", b.text());
    b.key(CT, Key::S);
    assert_eq!(b.disk("Unbenannt.md"), b.text());
    std::thread::sleep(Duration::from_millis(450));
    b.wait(2);
    assert!(b.app.v.back["Garten/Tomaten.md"].contains(&"Unbenannt.md".to_string()));
    // rückgängig
    b.key(CT, Key::Z);
    assert!(!b.text().ends_with("**wort**"), "{}", b.text());
    // umbenennen
    b.key(NO, Key::F2);
    b.key(CT, Key::A);
    b.typ("Gartenplan");
    b.key(NO, Key::Enter);
    assert_eq!(b.app.note().as_deref(), Some("Gartenplan.md"));
    assert!(!b.app.v.abs("Unbenannt.md").exists() && b.app.v.abs("Gartenplan.md").exists());
    b.end();
}

#[test]
fn autosave_waits_two_seconds() {
    let mut b = Bot::new("speichern");
    b.key(CT, Key::N);
    b.typ("abc");
    assert_eq!(b.disk("Unbenannt.md"), "");
    std::thread::sleep(Duration::from_millis(2050));
    b.wait(2);
    assert_eq!(b.disk("Unbenannt.md"), "abc");
    b.end();
}

#[test]
fn links_tasks_tabs_and_history() {
    let mut b = Bot::new("links");
    let mid = Rect::from_min_max(pos2(290.0, 95.0), pos2(1120.0, 860.0));
    // Klick auf einen Link in der Live-Vorschau
    let p = b.seek("Dachgarten", mid).unwrap();
    b.click(p);
    assert_eq!(b.app.note().as_deref(), Some("Projekte/Dachgarten.md"));
    b.key(CA, Key::ArrowLeft);
    assert_eq!(b.app.note().as_deref(), Some("Willkommen.md"));
    b.key(CA, Key::ArrowRight);
    // Aufgabe abhaken in der Leseansicht
    b.key(CT, Key::E);
    let p = b.seek("Erde bestellen", mid).unwrap();
    let r = b.seek("Aus zwölf", mid).unwrap();
    assert!(p.y > r.y);
    b.click(pos2(363.0, p.y));
    assert!(b.text().contains("- [x] Erde bestellen"), "{}", b.text());
    // Link mit Strg in neuem Tab
    let n = b.app.tabs.len();
    let p = b.seek("Statik Dach", mid).unwrap();
    b.mods = Modifiers { ctrl: true, ..CT };
    b.click(p);
    b.mods = NO;
    assert_eq!((b.app.tabs.len(), b.app.note().as_deref()), (n + 1, Some("Projekte/Statik Dach.md")));
    b.key(CT, Key::W);
    assert_eq!(b.app.tabs.len(), n);
    b.key(CS, Key::T);
    assert_eq!(b.app.tabs.len(), n + 1);
    b.end();
}

#[test]
fn every_layout_and_picker() {
    let mut b = Bot::new("anordnung");
    for (i, k) in [Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9, Key::Num1].into_iter().enumerate() {
        b.key(AL, k);
        b.wait(20);
        assert_eq!(b.app.cfg.layout, (i + 1) % 9);
    }
    b.press("Stapel");
    assert_eq!(b.app.cfg.layout, 2);
    // Im Stapel kommt jeder Link als Spalte dazu
    let n = b.app.tabs.len();
    b.wait(20);
    b.press("Segeltour Bodensee");
    assert_eq!(b.app.tabs.len(), n + 1);
    // Schnellwahl
    b.key(CT, Key::O);
    b.typ("sauert");
    b.key(NO, Key::Enter);
    assert_eq!(b.app.note().as_deref(), Some("Küche/Sauerteig Grundrezept.md"));
    // Befehl
    b.key(CT, Key::P);
    b.typ("hell oder");
    b.key(NO, Key::Enter);
    assert!(!b.app.cfg.dark);
    // neue Notiz über die Schnellwahl
    b.key(CT, Key::O);
    b.typ("Ideen/Neu");
    b.key(Modifiers::SHIFT, Key::Enter);
    assert_eq!(b.app.note().as_deref(), Some("Ideen/Neu.md"));
    // kleine und große Fenster stürzen nirgends ab
    for s in [vec2(760.0, 480.0), vec2(2560.0, 1400.0)] {
        b.size = s;
        for k in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9] {
            b.key(AL, k);
            b.wait(15);
        }
    }
    b.end();
}

#[test]
fn graph_views() {
    let mut b = Bot::new("graph");
    b.key(CT, Key::G);
    assert!(matches!(b.app.view(), View::Graph));
    for name in ["Galaxie", "Ringe", "Zeitbogen", "Baum", "Inseln", "Frei"] {
        b.press(name);
        b.wait(80);
    }
    assert!(b.app.g.arr == graph::Arr::Force);
    b.press("Galaxie");
    b.wait(120);
    // Klick auf einen Knoten (der Name steht darunter)
    let area = Rect::from_min_max(pos2(290.0, 95.0), pos2(1120.0, 820.0));
    let p = b.seek("Ofentomaten", area).expect("Knoten sichtbar");
    let r = (0..40).map(|i| p - vec2(0.0, i as f32)).find(|q| {
        b.frame(vec![Event::PointerMoved(*q)]);
        b.wait(1);
        b.cursor == egui::CursorIcon::PointingHand
    });
    b.click(r.expect("Knoten reagiert"));
    assert_eq!(b.app.note().as_deref(), Some("Küche/Ofentomaten.md"));
    // Wachstum abspielen läuft durch
    b.app.g.play = Some(0.0);
    b.key(CT, Key::G);
    b.wait(400);
    assert!(b.app.g.play.is_none());
    b.end();
}

#[test]
fn canvas_cards() {
    let mut b = Bot::new("canvas");
    b.app.act(&b.ctx.clone(), Act::Open("Pinnwand.canvas".into(), Where::Tab));
    b.wait(5);
    let json = |b: &mut Bot| -> Value {
        b.key(CT, Key::S);
        serde_json::from_str(&b.disk("Pinnwand.canvas")).unwrap()
    };
    let n = json(&mut b)["nodes"].as_array().unwrap().len();
    let free = pos2(700.0, 760.0);
    b.double(free);
    b.typ("Hallo");
    b.click(pos2(400.0, 760.0));
    let j = json(&mut b);
    let new = j["nodes"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((j["nodes"].as_array().unwrap().len(), new["text"].as_str()), (n + 1, Some("Hallo")));
    // ziehen
    let p = b.seek("Hallo", b.all()).unwrap();
    b.drag(p, p + vec2(120.0, 0.0));
    let x = |j: &Value| j["nodes"].as_array().unwrap().iter().find(|m| m["id"] == new["id"]).unwrap()["x"].as_i64().unwrap();
    let j = json(&mut b);
    assert!(x(&j) > new["x"].as_i64().unwrap() + 100, "{} {}", x(&j), new["x"]);
    // rückgängig und löschen
    b.key(CT, Key::Z);
    let j = json(&mut b);
    assert_eq!(x(&j), new["x"].as_i64().unwrap());
    let p = b.seek("Hallo", b.all()).unwrap();
    b.click(p);
    b.key(NO, Key::Delete);
    assert_eq!(json(&mut b)["nodes"].as_array().unwrap().len(), n);
    b.end();
}

#[test]
fn search_panel_and_daily() {
    let mut b = Bot::new("suche");
    b.key(CS, Key::F);
    b.typ("palstek line:(palstek sitzt)");
    let r = b.app.results.as_ref().unwrap().2.as_ref().unwrap();
    assert_eq!(r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Tagebuch/2026-11-04.md"]);
    b.app.run(&b.ctx.clone(), C::Daily);
    b.wait(3);
    let today = Local::now().format("Tagebuch/%Y-%m-%d.md").to_string();
    assert_eq!(b.app.note(), Some(today));
    assert!(b.text().starts_with("## ") && !b.text().contains("{{"), "{}", b.text());
    b.app.run(&b.ctx.clone(), C::DailyPrev);
    assert_eq!(b.app.note().as_deref(), Some("Tagebuch/2026-11-07.md"));
    // suchen und ersetzen
    b.key(CT, Key::H);
    b.typ("brot");
    b.wait(2);
    b.press("Alle");
    assert!(!b.text().to_lowercase().contains("brot"), "{}", b.text());
    b.end();
}

#[test]
fn settings_and_versions_survive_restart() {
    let home = std::env::temp_dir().join(format!("basalt-test-heim-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let open = || {
        let ctx = egui::Context::default();
        let a = Args { home: Some(home.clone()), ..Default::default() };
        (App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), a), ctx)
    };
    let (mut a, ctx) = open();
    assert_eq!(a.note().as_deref(), Some("Willkommen.md"));
    a.act(&ctx, Act::Open("Garten/Tomaten.md".into(), Where::Tab));
    a.act(&ctx, Act::Mark("Garten/Tomaten.md".into()));
    a.run(&ctx, C::Theme);
    a.run(&ctx, C::Layout(2));
    let old = a.v.notes["Garten/Tomaten.md"].text.clone();
    a.v.notes.get_mut("Garten/Tomaten.md").unwrap().text.push_str("neu");
    a.v.touch("Garten/Tomaten.md");
    eframe::App::on_exit(&mut a);
    let (b, _) = open();
    assert_eq!((b.cfg.dark, b.cfg.layout, b.tabs.len(), b.cur), (false, 2, 2, 1));
    assert_eq!(b.marks, ["Garten/Tomaten.md"]);
    assert!(b.v.notes["Garten/Tomaten.md"].text.ends_with("neu"));
    let h = b.v.history("Garten/Tomaten.md");
    assert_eq!(std::fs::read_to_string(&h[0].1).unwrap(), old);
    let _ = std::fs::remove_dir_all(&home);
}

/// Messung: cargo test big_vault -- --ignored --nocapture
#[test]
#[ignore]
fn big_vault() {
    let mut b = Bot::new("gross");
    let dir = b.app.v.root.clone();
    for i in 0..3000usize {
        let f = dir.join(format!("Archiv{}/Notiz {i}.md", i % 9));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, format!("# Kopf {i}\n{}\n[[Notiz {}]] [[Notiz {}]] #tag{}\n", "Etwas Text zum Lesen. ".repeat(40), i * 7 % 3000, i / 10, i % 50)).unwrap();
    }
    let t = Instant::now();
    b.app.v.scan();
    println!("einlesen {:?}", t.elapsed());
    let t = Instant::now();
    b.app.v.scan();
    println!("abgleichen {:?}", t.elapsed());
    let t = Instant::now();
    b.app.v.relink();
    println!("verknüpfen {:?}", t.elapsed());
    for k in [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5] {
        let t = Instant::now();
        b.key(AL, k);
        let first = t.elapsed();
        let t = Instant::now();
        b.wait(30);
        println!("{k:?}: erstes Bild {first:?}, danach {:?} je Bild", t.elapsed() / 30);
    }
    b.key(AL, Key::Num1);
    b.key(CT, Key::N);
    let t = Instant::now();
    b.typ("Hallo [[Not");
    println!("tippen {:?} je Zeichen", t.elapsed() / 11);
    b.end();
}

#[test]
fn board_timeline_calendar() {
    let mut b = Bot::new("tafel");
    b.key(AL, Key::Num6);
    b.wait(10);
    // Spalten nach Status: läuft, geplant
    let from = b.seek("Dachgarten", b.all()).expect("Karte sichtbar");
    let to = b.seek("geplant", b.all()).expect("Spalte sichtbar") + vec2(0.0, 160.0);
    b.drag(from, to);
    assert!(b.app.v.notes["Projekte/Dachgarten.md"].text.contains("status: geplant"), "{}", b.app.v.notes["Projekte/Dachgarten.md"].text);
    // nach Ordner: Ziehen verschiebt die Datei
    b.press("Ordner");
    b.wait(5);
    let from = b.seek("Kompost", b.all()).expect("Karte");
    let to = b.seek("Lesen", Rect::from_min_max(pos2(0.0, 95.0), pos2(1440.0, 150.0))).expect("Spalte") + vec2(0.0, 300.0);
    b.drag(from, to);
    assert!(b.app.v.notes.contains_key("Lesen/Kompost.md"));
    // Zeitleiste: neueste oben, Klick öffnet
    b.key(AL, Key::Num7);
    b.wait(10);
    b.press("2026-11-07");
    assert_eq!(b.app.note().as_deref(), Some("Tagebuch/2026-11-07.md"));
    // Kalender: Notiz auf einen anderen Tag ziehen ändert ihr Datum
    b.app.month = (2026, 11);
    b.key(AL, Key::Num8);
    b.app.card = false;
    b.wait(10);
    let from = b.seek("2026-11-04", b.all()).expect("Eintrag");
    let to = b.seek("20", Rect::from_min_max(pos2(0.0, 120.0), pos2(1440.0, 900.0))).expect("Tag 20");
    b.drag(from, to + vec2(30.0, 30.0));
    assert!(b.app.v.notes["Tagebuch/2026-11-04.md"].text.contains("erstellt: 2026-11-20"), "{}", b.app.v.notes["Tagebuch/2026-11-04.md"].text);
    b.end();
}

#[test]
fn cosmos_like_a_person() {
    use crate::cosmos::{Arr, Page};
    let mut b = Bot::new("kosmos");
    b.app.v.create("Garten/Plan.md", "---\nfaellig: 2027-01-02\n---\n- [ ] Beet umgraben\n- [x] Samen kaufen\n").unwrap();
    b.key(AL, Key::Num9);
    b.wait(90);
    assert!(b.app.pal.space && !b.app.card);
    assert_eq!(b.app.cos.stars.len(), b.app.v.notes.keys().filter(|p| !p.starts_with("Vorlagen/")).count());
    // Stern anklicken öffnet die Notiz, die Kamera bleibt an ihm
    b.app.cos.spin = false;
    b.wait(60);
    let p = b.app.cos.on_screen("Dachgarten");
    b.click(p);
    assert_eq!(b.app.note().as_deref(), Some("Projekte/Dachgarten.md"));
    assert!(b.app.card);
    b.wait(240);
    let near = b.app.cos.on_screen("Dachgarten");
    // tippen in der Notiz: Kamera und Auswahl bleiben ruhig
    let i = b.app.v.notes["Projekte/Dachgarten.md"].text.len();
    b.app.act(&b.ctx.clone(), Act::Jump("Projekte/Dachgarten.md".into(), i..i));
    b.wait(3);
    b.typ("Neuer Satz mit [[Kompost]].");
    b.wait(90);
    assert!(b.text().ends_with("Neuer Satz mit [[Kompost]]."));
    assert!((b.app.cos.on_screen("Dachgarten") - near).length() < 6.0);
    // Esc schließt erst die Notiz, dann den Bereich
    b.ctx.memory_mut(|m| m.stop_text_input());
    b.wait(1);
    b.key(NO, Key::Escape);
    assert!(!b.app.card);
    // warten, bis die Karte ganz zugefahren ist
    b.wait(40);
    b.press("Garten");
    assert_eq!(b.app.cos.area, b.app.cos.areas.iter().position(|a| a.name == "Garten"));
    b.key(NO, Key::Escape);
    assert_eq!(b.app.cos.area, None);
    // Suche: Treffer, Enter öffnet den besten
    b.press("Notizen durchsuchen");
    b.typ("xyz");
    b.key(NO, Key::Escape);
    assert!(b.app.cos.q.is_empty());
    b.press("Notizen durchsuchen");
    b.typ("sauerteig");
    assert!(b.app.cos.hits.as_ref().is_some_and(|h| !h.is_empty()));
    b.key(NO, Key::Enter);
    assert_eq!(b.app.note().as_deref(), Some("Küche/Sauerteig Grundrezept.md"));
    b.app.cos.q.clear();
    b.app.card = false;
    // Aufgabe auf der Seite „Offen“ abhaken landet in der Datei
    b.app.cos.page = Page::Open;
    b.app.cos.q = "umgraben".into();
    b.wait(20);
    b.press("Beet umgraben");
    // die Testuhr läuft schneller als das echte Speichern nach zwei Sekunden
    b.key(CT, Key::S);
    assert!(b.disk("Garten/Plan.md").contains("- [x] Beet umgraben"), "{}", b.disk("Garten/Plan.md"));
    // und steht als geschafft im Log von heute
    assert!(b.disk(&format!("Tagebuch/{}.md", Local::now().format("%Y-%m-%d"))).contains("Erledigt: Beet umgraben"));
    b.key(NO, Key::Escape);
    assert_eq!(b.app.cos.page, Page::Sky);
    b.app.cos.q.clear();
    // alle Anordnungen, Wachstum, alle Links, ziehen und zoomen
    for a in [Arr::Net, Arr::Time, Arr::Orbits] {
        b.app.cos.set_arr(a);
        b.app.cos.net = true;
        b.wait(40);
        b.drag(pos2(700.0, 200.0), pos2(900.0, 320.0));
        b.frame(vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, 6.0), phase: egui::TouchPhase::Move, modifiers: NO, source: egui::MouseWheelSource::Unknown }]);
        b.wait(20);
    }
    b.app.cos.play = Some(0.0);
    b.wait(1200);
    assert!(b.app.cos.play.is_none());
    // zurück in eine andere Anordnung: die alten Farben
    b.key(AL, Key::Num1);
    assert!(!b.app.pal.space);
    b.end();
}

#[test]
fn today_by_right_click() {
    let mut b = Bot::new("rechtsklick");
    let day = Local::now().date_naive();
    let file = format!("Tagebuch/{}.md", day.format("%Y-%m-%d"));
    b.app.v.create("Routinen.md", "- täglich 12:00 Folge posten #content\n").unwrap();
    b.app.v.create("Drehs.md", &format!("- [ ] Bis {}: Ferrari schneiden\n", day.format("%-d.%-m."))).unwrap();
    b.key(AL, Key::Num9);
    b.app.cos.page = crate::cosmos::Page::Today;
    b.app.today.focus = true;
    b.wait(30);
    b.typ("Legday 60 min\n");
    b.key(NO, Key::Escape);
    b.app.cos.page = crate::cosmos::Page::Today;
    b.wait(10);
    b.menu("Folge posten", "Heute auslassen");
    assert!(b.disk(&file).contains("Ausgelassen: Folge posten (12:00)"), "{}", b.disk(&file));
    b.menu("Ferrari schneiden", "Auf morgen");
    assert!(b.disk("Drehs.md").contains(&format!("Bis {}:", (day + chrono::Duration::days(1)).format("%-d.%-m."))), "{}", b.disk("Drehs.md"));
    b.menu("Legday 60 min", "Ändern");
    b.typ(" hart\n");
    b.wait(5);
    assert!(b.disk(&file).contains("#log/training Legday 60 min hart"), "{}", b.disk(&file));
    // die Meldung nennt denselben Text, erst muss sie weg sein
    b.app.toasts.clear();
    b.wait(5);
    b.menu("Legday 60 min hart", "Löschen");
    assert!(!b.disk(&file).contains("Legday"), "{}", b.disk(&file));
    b.end();
}

#[test]
fn today_like_a_person() {
    use crate::cosmos::Page;
    let mut b = Bot::new("heute");
    let day = Local::now().date_naive();
    let file = format!("Tagebuch/{}.md", day.format("%Y-%m-%d"));
    b.app.v.create("Routinen.md", "- täglich 12:00 Folge posten #content\n- täglich Dehnen #training\n").unwrap();
    b.key(AL, Key::Num9);
    b.app.cos.page = Page::Today;
    b.app.today.focus = true;
    b.wait(30);
    // tippen und Enter: Art erkannt, Feld wieder leer und bereit
    b.typ("72,8 kg\n");
    b.typ("Legday 60 min\n");
    let t = b.disk(&file);
    assert!(t.contains("#log/gewicht 72,8 kg") && t.contains("#log/training Legday 60 min"), "{t}");
    assert_eq!(b.app.today.text, "");
    // unvollständig: Meldung, Text bleibt stehen
    b.typ("Gewicht\n");
    assert_eq!(b.app.today.text, "Gewicht");
    b.key(NO, Key::Escape);
    assert!(b.app.today.text.is_empty() && b.app.cos.page == Page::Today);
    b.wait(10);
    // Routine abhaken und zurücknehmen
    let p = b.seek("Folge posten", b.all()).unwrap();
    let boxed = b.seek("12:00", b.all()).unwrap() - vec2(40.0, 0.0);
    assert!((p.y - boxed.y).abs() < 3.0);
    b.click(boxed);
    assert!(b.disk(&file).contains("#log/content Folge posten (12:00)"));
    b.wait(10);
    b.click(boxed);
    assert!(!b.disk(&file).contains("Folge posten"));
    assert_eq!(b.app.today.data.weight.last().map(|w| w.1), Some(72.8));
    // Nachrichten eines anderen Starts: Schnellfeld, Claude, Zeigen
    let ctx = b.ctx.clone();
    assert_eq!(b.app.receive(&ctx, args(&["--note".into(), "Idee: Rampe bauen".into()])), "");
    let r = b.app.receive(&ctx, args(&["--op".into(), json!({"op": "abhaken", "notiz": "Dachgarten", "aufgabe": "Erde bestellen"}).to_string()]));
    assert!(r.contains("\"ok\"") && b.disk("Projekte/Dachgarten.md").contains("- [x] Erde bestellen"), "{r}");
    assert!(b.app.receive(&ctx, args(&["--op".into(), json!({"op": "log", "text": "x", "ordner": "C:\\\\woanders"}).to_string()])).contains("anderer Ordner"));
    b.app.receive(&ctx, args(&["--show".into(), "Garten/Kompost.md".into()]));
    assert!(b.app.cos.page == Page::Sky && b.app.note().as_deref() == Some("Garten/Kompost.md"));
    b.end();
}

// ---------------------------------------------------------------- Bilder ohne Fenster

/// Rendert die Oberfläche unsichtbar auf der Grafikkarte.
struct Studio {
    ctx: egui::Context,
    app: App,
    d: eframe::wgpu::Device,
    q: eframe::wgpu::Queue,
    r: eframe::egui_wgpu::Renderer,
    size: [u32; 2],
    ppp: f32,
    t: f64,
}
const FMT: eframe::wgpu::TextureFormat = eframe::wgpu::TextureFormat::Rgba8Unorm;
impl Studio {
    fn new(vault: PathBuf, cortex: Value, size: [u32; 2], ppp: f32) -> Studio {
        use eframe::wgpu;
        let i = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let a = pollster::block_on(i.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).unwrap();
        let (d, q) = pollster::block_on(a.request_device(&Default::default())).unwrap();
        let ctx = egui::Context::default();
        let mut app = App::new(&eframe::CreationContext::_new_kittest(ctx.clone()), Args { shot: Some("unbenutzt.png".into()), vault: Some(vault), layout: Some(8), ..Default::default() });
        app.cos.fmt = Some(FMT);
        app.card = false;
        app.all = json!({ "cortex": cortex });
        app.cos.data.connect(&app.all["cortex"], &app.v.root);
        Studio { r: eframe::egui_wgpu::Renderer::new(&d, FMT, Default::default()), ctx, app, d, q, size, ppp, t: 0.0 }
    }
    /// Lässt `secs` vergehen, 60 Bilder je Sekunde, das letzte wird gemalt
    fn run(&mut self, secs: f32, mut ev: Vec<Event>, file: Option<&Path>) -> f64 {
        let n = (secs * 60.0).ceil().max(1.0) as usize;
        let mut ms = 0.0;
        for k in 0..n {
            self.t += 1.0 / 60.0;
            let mut raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(self.size[0] as f32, self.size[1] as f32) / self.ppp)), time: Some(self.t), events: std::mem::take(&mut ev), focused: true, max_texture_side: Some(self.d.limits().max_texture_dimension_2d as usize), ..Default::default() };
            raw.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point = Some(self.ppp);
            let (ctx, app) = (self.ctx.clone(), &mut self.app);
            let mut o = self.ctx.run_ui(raw, |ui| {
                app.shortcuts(&ctx);
                app.frame_ui(ui);
                app.upkeep(&ctx);
            });
            for (id, x) in &o.textures_delta.set {
                x.iter().for_each(|x| self.r.update_texture(&self.d, &self.q, *id, x));
            }
            o.textures_delta.clear();
            if k + 1 == n {
                let jobs = self.ctx.tessellate(o.shapes, self.ppp);
                // mehrmals malen und die Zeit der Grafikkarte messen
                for _ in 0..3 {
                    self.paint(&jobs, None);
                }
                let t = Instant::now();
                for _ in 0..20 {
                    self.paint(&jobs, None);
                }
                ms = t.elapsed().as_secs_f64() * 50.0;
                self.paint(&jobs, file);
            }
        }
        ms
    }
    fn paint(&mut self, jobs: &[egui::ClippedPrimitive], file: Option<&Path>) {
        use eframe::wgpu;
        let [w, h] = self.size;
        let ext = wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let t = self.d.create_texture(&wgpu::TextureDescriptor { label: None, size: ext, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FMT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[] });
        let v = t.create_view(&Default::default());
        let s = eframe::egui_wgpu::ScreenDescriptor { size_in_pixels: self.size, pixels_per_point: self.ppp };
        let mut e = self.d.create_command_encoder(&Default::default());
        let more = self.r.update_buffers(&self.d, &self.q, &mut e, jobs, &s);
        {
            let mut p = e
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &v, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })],
                    ..Default::default()
                })
                .forget_lifetime();
            self.r.render(&mut p, jobs, &s);
        }
        let row = (w * 4).next_multiple_of(256);
        let b = self.d.create_buffer(&wgpu::BufferDescriptor { label: None, size: (row * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        if file.is_some() {
            e.copy_texture_to_buffer(t.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &b, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None } }, ext);
        }
        self.q.submit(more.into_iter().chain([e.finish()]));
        if file.is_some() {
            b.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
        }
        self.d.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        if let Some(f) = file {
            let m = b.get_mapped_range(..).unwrap();
            let px: Vec<u8> = m.chunks(row as usize).flat_map(|r| r[..w as usize * 4].iter().copied()).collect();
            image::save_buffer(f, &px, w, h, image::ColorType::Rgba8).unwrap();
        }
    }
    fn star(&self, t: &str) -> String {
        self.app.cos.stars.iter().find(|s| s.title == t).unwrap_or_else(|| panic!("{t}")).path.clone()
    }
}

/// Malt die Ansichten des Kosmos in Dateien, ohne dass ein Fenster aufgeht.
/// BASALT_BILDER = Zielordner, BASALT_ORDNER = Notizen, BASALT_CORTEX = Quellen als JSON, BASALT_NUR = Auswahl
#[test]
#[ignore]
fn bilder() {
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let (out, vault, only) = (PathBuf::from(env("BASALT_BILDER")), PathBuf::from(env("BASALT_ORDNER")), env("BASALT_NUR"));
    let cortex: Value = std::fs::read(env("BASALT_CORTEX")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
    std::fs::create_dir_all(&out).unwrap();
    let shots: Vec<(&str, [u32; 2], f32, Box<dyn Fn(&mut Studio) -> f32>)> = vec![
        ("start", [1920, 1080], 1.0, Box::new(|_| 5.0)),
        ("leer", [1920, 1080], 1.0, Box::new(|s| { s.app.show_left[8] = false; 5.0 })),
        ("notiz", [1920, 1080], 1.0, Box::new(|s| { s.run(3.0, vec![], None); let p = s.star("Willkommen"); s.app.act(&s.ctx.clone(), Act::Open(p, Where::Here)); 4.0 })),
        ("nah", [1920, 1080], 1.0, Box::new(|s| { s.run(3.0, vec![], None); let p = s.star("Dachgarten"); s.app.act(&s.ctx.clone(), Act::Open(p, Where::Here)); s.run(1.0, vec![], None); s.app.cos.zoom_to(4.0); 4.0 })),
        ("netz", [1920, 1080], 1.0, Box::new(|s| { s.run(3.0, vec![], None); s.app.cos.set_arr(crate::cosmos::Arr::Net); s.app.cos.net = true; 4.0 })),
        ("zeit", [1920, 1080], 1.0, Box::new(|s| { s.run(3.0, vec![], None); s.app.cos.set_arr(crate::cosmos::Arr::Time); 4.0 })),
        ("suche", [1920, 1080], 1.0, Box::new(|s| { s.run(3.0, vec![], None); s.app.cos.q = "garten".into(); 2.0 })),
        ("bereich", [1920, 1080], 1.0, Box::new(|s| { s.run(3.0, vec![], None); s.app.cos.area = Some(2); s.app.cos.unfold.insert("Projekte".into()); 2.0 })),
        ("wachstum", [1920, 1080], 1.0, Box::new(|s| { s.run(3.0, vec![], None); s.app.cos.play = Some(0.0); 9.0 })),
        ("zeiger", [1920, 1080], 1.0, Box::new(|s| { s.run(3.0, vec![], None); s.app.cos.spin = false; s.run(0.5, vec![], None); let p = s.app.cos.on_screen("Segeltour Bodensee"); s.run(0.6, vec![Event::PointerMoved(p)], None); 0.4 })),
        ("heute", [1920, 1080], 1.0, Box::new(|s| { s.app.cos.page = crate::cosmos::Page::Today; 2.0 })),
        ("heute-tippen", [1366, 768], 1.0, Box::new(|s| { s.app.cos.page = crate::cosmos::Page::Today; s.app.today.focus = true; s.app.today.text = "Legday 60 min, Kniebeuge 90 kg".into(); 2.0 })),
        ("offen", [1920, 1080], 1.0, Box::new(|s| { s.app.cos.page = crate::cosmos::Page::Open; 2.0 })),
        ("token", [1920, 1400], 1.0, Box::new(|s| { s.app.cos.page = crate::cosmos::Page::Token; 2.0 })),
        ("markt", [1920, 1400], 1.0, Box::new(|s| { s.app.cos.page = crate::cosmos::Page::Market; 2.0 })),
        ("content", [1920, 1080], 1.0, Box::new(|s| { s.app.cos.page = crate::cosmos::Page::Content; 2.0 })),
        // mit BASALT_HEIM: Einstellungen samt Verbindungscode (nur mit einem Testschlüssel aufrufen)
        ("handy", [1366, 1050], 1.0, Box::new(|s| { s.app.home = PathBuf::from(std::env::var("BASALT_HEIM").unwrap_or_default()); s.app.dialog = Some(crate::Dialog::Settings); s.ctx.data_mut(|d| d.insert_temp(egui::Id::unique("handy-code"), true)); 1.0 })),
        ("klein", [900, 600], 1.0, Box::new(|_| 4.0)),
        ("scharf", [2880, 1800], 1.5, Box::new(|_| 4.0)),
    ];
    for (n, size, ppp, f) in shots.iter().filter(|s| only.is_empty() || only.split(',').any(|o| o == s.0)) {
        let mut s = Studio::new(vault.clone(), cortex.clone(), *size, *ppp);
        let secs = f(&mut s);
        let ms = s.run(secs, vec![], Some(&out.join(format!("{n}.png"))));
        println!("{n}: {ms:.2} ms je Bild auf der Grafikkarte");
    }
}
