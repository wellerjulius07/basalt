//! Beispielsammlung für den ersten Start. Alle Texte sind eigene.
use std::path::Path;

const NOTES: &[(&str, &str)] = &[
("Willkommen.md", r#"---
erstellt: 2026-09-01
tags: [start]
---
Das hier ist deine Sammlung. Jede Notiz ist eine einfache Textdatei in einem Ordner auf deinem Rechner.

> [!tip] Probier zuerst das
> Drück **Alt+1** bis **Alt+9** und schau zu, wie sich dasselbe Material neu anordnet.

## Drei Dinge zum Ausprobieren
- [x] App öffnen
- [ ] Mit `[[` eine Notiz verknüpfen, zum Beispiel [[Dachgarten]]
- [ ] Im Graphen von *Frei* auf *Galaxie* oder *Zeitbogen* umschalten

## Wohin als Nächstes
Die [[Segeltour Bodensee]] zeigt Aufgaben und eine Tabelle, das [[Sauerteig Grundrezept]] eine Schritt-Liste. Auf der [[Pinnwand.canvas|Pinnwand]] liegt alles nebeneinander. Was noch fehlt, darfst du einfach verlinken: [[Ideen für den Winter]].

| Taste | Wirkung |
|---|---|
| Strg+O | Notiz schnell öffnen |
| Strg+P | Alle Befehle |
| Strg+E | Zwischen Schreiben und Lesen wechseln |
| Strg+G | Graph |
"#),
("Projekte/Dachgarten.md", r#"---
erstellt: 2026-09-03
status: läuft
tags: [projekt, garten]
---
Aus zwölf Quadratmetern Kies soll bis Mai ein Garten werden. Die Last ist geklärt, siehe [[Statik Dach]].

## Nächste Schritte
- [x] Traglast erfragen
- [x] Hochbeete zeichnen
- [ ] Erde bestellen, siehe [[Erde und Substrat]]
- [ ] Tropfschlauch testen, siehe [[Bewässerung]]

## Was wächst wo
Sonnige Seite: [[Tomaten]] und Basilikum. Halbschatten: [[Farn und Funkie]]. Entlang der Brüstung kommt [[Lavendel]] für die ==Wildbienen==.
"#),
("Projekte/Segeltour Bodensee.md", r#"---
erstellt: 2026-09-12
status: geplant
tags: [projekt, reise]
---
Vier Tage, zwei Leute, ein Boot. Start in Konstanz.

| Tag | Etappe | Seemeilen |
|:--|:--|--:|
| 1 | Konstanz – Meersburg | 5 |
| 2 | Meersburg – Friedrichshafen | 9 |
| 3 | Friedrichshafen – Lindau | 12 |
| 4 | Lindau – Bregenz | 5 |

> [!warning] Sturmwarnung
> Bei 90 Blitzen pro Minute sofort in den Hafen. Mehr dazu in [[Wetter lesen]].

- [ ] [[Packliste]] durchgehen
- [ ] Liegeplätze reservieren
- [ ] [[Knoten]] üben
"#),
("Projekte/Bewässerung.md", "---\nerstellt: 2026-10-02\ntags: [garten, technik]\n---\nTropfschlauch mit Zeitschaltuhr. Zwei Kreise, weil [[Tomaten]] viel mehr trinken als [[Lavendel]].\n\n```python\nliter = beete * 4.5\nminuten = liter / durchfluss\nprint(f\"{minuten:.0f} min\")\n```\n\nGehört zu [[Dachgarten]].\n"),
("Projekte/Statik Dach.md", "---\nerstellt: 2026-09-08\ntags: [garten]\n---\nErlaubt sind **250 kg/m²**. Nasse Erde wiegt etwa 1,6 kg je Liter, darum leichtes Substrat: [[Erde und Substrat]].\n\n> [!info]\n> Schwere Töpfe an den Rand, dort liegt die tragende Wand.\n\nFür [[Dachgarten]].\n"),
("Garten/Tomaten.md", "---\nerstellt: 2026-09-05\ntags: [garten/gemüse]\naliases: [Paradeiser]\n---\nAb Mitte Mai nach draußen. Tief setzen, dann wurzelt auch der Stiel.\n\n- Sorte 1: *Berner Rose*\n- Sorte 2: *Black Cherry*\n\nGute Nachbarn: Basilikum, Tagetes. Landet am Ende in [[Ofentomaten]].\n"),
("Garten/Lavendel.md", "---\nerstellt: 2026-09-20\ntags: [garten/stauden]\n---\nMager, sonnig, trocken. Nach der Blüte um ein Drittel schneiden.\n\nBraucht wenig aus der [[Bewässerung]].\n"),
("Garten/Farn und Funkie.md", "---\nerstellt: 2026-10-05\ntags: [garten/stauden]\n---\nFür die Nordseite im [[Dachgarten]]. Schnecken kommen zum Glück nicht aufs Dach.\n"),
("Garten/Erde und Substrat.md", "---\nerstellt: 2026-09-15\ntags: [garten]\n---\nMischung: 50 % Kompost, 30 % Bims, 20 % Kokosfaser. Leicht genug laut [[Statik Dach]].\n\n1. Bims wässern\n2. Alles mischen\n3. Eine Woche ruhen lassen\n\nFür [[Tomaten]] mehr Kompost, für [[Lavendel]] mehr Bims.\n"),
("Garten/Kompost.md", "---\nerstellt: 2026-10-18\ntags: [garten]\n---\nKüchenreste vom Backen ([[Sauerteig Grundrezept]]) nur in kleinen Mengen. Ergebnis geht in [[Erde und Substrat]].\n"),
("Küche/Sauerteig Grundrezept.md", "---\nerstellt: 2026-09-10\ntags: [rezept, brot]\n---\n**Für ein Brot**\n\n- 400 g Weizen 1050\n- 100 g Roggen\n- 350 g Wasser\n- 100 g Starter aus [[Starter pflegen]]\n- 10 g Salz\n\n1. Mischen, 30 Minuten ruhen\n2. Vier Mal dehnen und falten\n3. Über Nacht kalt stellen\n4. Bei 240 °C backen, siehe [[Backzeiten]]\n"),
("Küche/Starter pflegen.md", "---\nerstellt: 2026-09-11\ntags: [brot]\n---\nEinmal pro Woche füttern: 1 Teil Starter, 2 Teile Mehl, 2 Teile Wasser. Für [[Sauerteig Grundrezept]] am Vorabend auffrischen.\n"),
("Küche/Backzeiten.md", "---\nerstellt: 2026-09-25\ntags: [brot]\n---\n| Brot | Hitze | Zeit |\n|---|--:|--:|\n| Laib 1 kg | 240 °C | 45 min |\n| Brötchen | 230 °C | 18 min |\n| Fladen | 250 °C | 9 min |\n\nGilt für [[Sauerteig Grundrezept]].\n"),
("Küche/Ofentomaten.md", "---\nerstellt: 2026-10-10\ntags: [rezept]\n---\nHalbierte [[Tomaten]], Öl, Salz, Thymian. Zwei Stunden bei 120 °C. Passt auf Brot vom [[Sauerteig Grundrezept]].\n"),
("Unterwegs/Packliste.md", "---\nerstellt: 2026-10-01\ntags: [reise]\n---\n- [x] Rettungswesten\n- [x] Karte vom See\n- [ ] Ölzeug\n- [ ] Stirnlampe\n- [ ] Brot, siehe [[Sauerteig Grundrezept]]\n\nFür die [[Segeltour Bodensee]].\n"),
("Unterwegs/Knoten.md", "---\nerstellt: 2026-10-08\ntags: [reise, segeln]\n---\n**Palstek** für die feste Schlaufe, **Webleinstek** für den Fender, **Kopfschlag** auf der Klampe.\n\nReicht für die [[Segeltour Bodensee]].\n"),
("Unterwegs/Wetter lesen.md", "---\nerstellt: 2026-10-12\ntags: [reise, segeln]\n---\nAmbosswolke im Westen heißt: umdrehen. Föhn kommt schnell und warm.\n\nWichtig für [[Segeltour Bodensee]], nützlich für die [[Bewässerung]].\n"),
("Lesen/Notizen vernetzen.md", "---\nerstellt: 2026-10-20\ntags: [lesen, methode]\n---\n> Eine Notiz wird erst wertvoll, wenn eine zweite auf sie zeigt.\n\nIdee: jede Notiz bekommt **mindestens zwei Links**. Der [[Dachgarten]] zeigt gut, wie das wächst. Siehe auch [[Eine Idee pro Notiz]].\n"),
("Lesen/Eine Idee pro Notiz.md", "---\nerstellt: 2026-10-22\ntags: [lesen, methode]\n---\nKurze Notizen lassen sich leichter verknüpfen. Lange lieber teilen, dann über [[Notizen vernetzen]] verbinden.\n"),
("Lesen/Langsames Lesen.md", "---\nerstellt: 2026-11-02\ntags: [lesen]\n---\nErst ohne Stift, dann mit. Was hängen bleibt, wird zu [[Eine Idee pro Notiz]].\n"),
("Tagebuch/2026-11-03.md", "---\ntags: [tagebuch]\n---\nErde ist bestellt ([[Erde und Substrat]]). Abends den [[Starter pflegen|Starter]] gefüttert.\n\n- [ ] Rückruf wegen der [[Statik Dach|Statik]]\n"),
("Tagebuch/2026-11-04.md", "---\ntags: [tagebuch]\n---\nRegen. Gelesen: [[Langsames Lesen]]. Danach [[Knoten]] geübt, der Palstek sitzt.\n"),
("Tagebuch/2026-11-07.md", "---\ntags: [tagebuch]\n---\nErstes Brot nach [[Sauerteig Grundrezept]], Kruste gut, innen noch feucht. Zeit in [[Backzeiten]] angepasst.\n"),
];

const CANVAS: &str = r###"{"nodes":[
{"id":"g1","type":"group","label":"Garten","x":-520,"y":-300,"width":860,"height":560,"color":"4"},
{"id":"g2","type":"group","label":"Auf dem See","x":440,"y":-300,"width":460,"height":560,"color":"5"},
{"id":"a","type":"file","file":"Projekte/Dachgarten.md","x":-480,"y":-260,"width":360,"height":440},
{"id":"b","type":"file","file":"Garten/Tomaten.md","x":0,"y":-260,"width":300,"height":220},
{"id":"c","type":"text","text":"## Offene Frage\nReicht **ein** Wasserkreis für beide Beete?","x":0,"y":40,"width":300,"height":140,"color":"3"},
{"id":"d","type":"file","file":"Unterwegs/Packliste.md","x":480,"y":-260,"width":380,"height":300},
{"id":"e","type":"text","text":"- [x] Boot gebucht\n- [ ] Wetter prüfen","x":480,"y":100,"width":380,"height":100,"color":"6"}],
"edges":[
{"id":"e1","fromNode":"a","fromSide":"right","toNode":"b","toSide":"left"},
{"id":"e2","fromNode":"a","fromSide":"right","toNode":"c","toSide":"left","label":"klären"},
{"id":"e3","fromNode":"d","fromSide":"bottom","toNode":"e","toSide":"top"}]}"###;

/// Legt die Beispiele an; ohne `force` bleiben vorhandene Dateien unberührt.
pub fn write(dir: &Path, force: bool) -> std::io::Result<()> {
    for (p, t) in NOTES.iter().copied().chain([("Pinnwand.canvas", CANVAS), ("Vorlagen/Tagesnotiz.md", "## {{date:dddd, D. MMMM}}\n\n- [ ] \n")]) {
        let f = dir.join(p);
        if force || !f.exists() {
            std::fs::create_dir_all(f.parent().unwrap())?;
            std::fs::write(f, t)?;
        }
    }
    Ok(())
}
