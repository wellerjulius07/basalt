# Basalt fürs Handy

- `relay/` Zwischenstation auf Cloudflare. Sieht nur verschlüsselte Päckchen. `relay\einrichten.ps1` stellt sie online.
- `handy/` Android-App. Bauen: `.\gradlew testDebugUnitTest assembleRelease`, danach `relay\einrichten.ps1` noch einmal, dann liegt die neue Fassung auf der Verbindungsseite.
- `app/src/sync.rs` der Teil am PC. Läuft im Helfer und gleicht alle 30 Sekunden ab.

Handy verloren: `relay\einrichten.ps1 -Neu`. Der alte Schlüssel kommt dann nicht mehr hinein.

Updates der App gehen nur mit demselben Signaturschlüssel drüber: `%USERPROFILE%\.android\debug.keystore` aufheben.
