# Basalt

Notizen, Tagesplan und Logs in einer eigenen App. Die Notizen bleiben normale Markdown-Dateien in einem Obsidian-Ordner.

| Ordner | Was | Womit |
|---|---|---|
| `app` | Programm für Windows: Editor, Kosmos, Heute-Seite, Schnellnotiz, MCP-Server für Claude | Rust, egui |
| `handy` | Android-App: Heute, Aufgaben, Log, Woche, Notizen, Widgets, Erinnerungen | Kotlin, Compose |
| `relay` | Zwischenstation auf Cloudflare. Sieht nur verschlüsselte Päckchen | TypeScript, Durable Object |

## Bauen

```powershell
cd app;   cargo test; cargo build --release; .\install.ps1
cd handy; .\gradlew testDebugUnitTest assembleRelease
cd relay; npm ci; npm run check; .\einrichten.ps1
```

`handy` braucht das Android-SDK (Plattform 37.2); der Pfad steht in `handy\local.properties` als `sdk.dir=…`. Einzelheiten zur Handy-App stehen in [handy/LIESMICH.md](handy/LIESMICH.md).

## Was hier nicht liegt

Der Schlüssel für den Abgleich (`%APPDATA%\Basalt\handy.json`) und der Signaturschlüssel der App (`%USERPROFILE%\.android\debug.keystore`). Beide gehören nicht in ein Repository. Sichere den Signaturschlüssel an einem zweiten Ort, ohne ihn lässt sich die App am Handy nicht mehr aktualisieren.

Die Zeichen kommen aus [Phosphor Icons](https://phosphoricons.com) (MIT).
