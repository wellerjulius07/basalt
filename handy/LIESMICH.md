# Basalt fürs Handy

- `relay/` Zwischenstation auf Cloudflare. Sieht nur verschlüsselte Päckchen. `relay\einrichten.ps1` stellt sie online.
- `handy/` Android-App. Bauen: `.\gradlew testDebugUnitTest assembleRelease`, danach `relay\hochladen.ps1` (oder `relay\einrichten.ps1`) ausführen, damit die neue Fassung auf der Verbindungsseite liegt.
- `app/src/sync.rs` der Teil am PC. Läuft im Helfer (`--helfer`) und gleicht im Hintergrund ab.

Handy verloren: `relay\einrichten.ps1 -Neu`. Der alte Schlüssel kommt dann nicht mehr hinein.

## Release-Signatur

Erzeuge einmalig einen eigenen Release-Keystore und sichere ihn an einem zweiten Ort (ohne denselben Signaturschlüssel lässt sich die App am Handy nicht aktualisieren):

```powershell
keytool -genkeypair -v -keystore basalt-release.jks -keyalg RSA -keysize 2048 -validity 10000 -alias basalt
```

Hinterlege die Daten lokal in `handy\keystore.properties` (wird von Git ignoriert) oder über die Umgebungsvariablen `BASALT_KEYSTORE_PATH`, `BASALT_KEYSTORE_PASSWORD`, `BASALT_KEY_ALIAS` und `BASALT_KEY_PASSWORD`.
