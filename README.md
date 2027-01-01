# Basalt

Local-first Markdown notes, 3D WebGPU Cosmos graph, daily planning & logging, an MCP server for AI assistants, and an end-to-end encrypted Android companion app.

All notes stay plain `.md` files in any local folder (compatible with Obsidian vaults, wikilinks `[[Note]]`, YAML frontmatter, and `.canvas` files).

> **Language note:** Basalt's desktop and Android UI strings and date-parsing rules are currently **German-first**, with English documentation and CLI aliases (`--sync-hash`, `--sync-reset`, `--sync-url`). Internationalization (i18n) contributions are welcome.

## Architecture

| Directory | Component | Stack |
|---|---|---|
| `app/` | Windows desktop app: Markdown editor, 3D WebGPU Cosmos view, Today & Quick Log, Canvas, Graph, local MCP server, background sync helper | Rust, `eframe`/`egui`, `wgpu`, WinHTTP/BCrypt |
| `handy/` | Android companion app (v2.2): Today view, Tasks, Daily Log, Weekly overview, offline Notes reader, Home-screen Widgets, Reminders | Kotlin, Jetpack Compose, Material 3, WorkManager |
| `relay/` | Self-hosted zero-knowledge sync relay on Cloudflare Workers; only ever sees AES-256-GCM ciphertext blobs | TypeScript, Cloudflare Durable Objects (SQLite), Vitest |

## Features

- **Plain Markdown & Obsidian compatibility:** Reads `.obsidian/daily-notes.json` and `templates.json`, wikilinks, tags, frontmatter properties, and `.canvas` boards without lock-in.
- **3D Cosmos & Graph views:** Interactive WebGPU starfield (`cosmos.wgsl`) organizing notes by life areas, links, and time.
- **Today & Daily Log:** Routines, deadlines, quick capture (`Ctrl+Alt+N`), and structured `#log/<category>` entries written straight into daily Markdown notes.
- **Built-in MCP Server (`basalt --mcp`):** Exposes safe local vault tools over stdio for Claude Code and other MCP clients.
- **End-to-End Encrypted Mobile Sync:** Pair desktop and phone via QR code (`#fragment` key never hits the relay). Per-area note sharing plus configurable exclusion keywords (`"ohne"` in `%APPDATA%\Basalt\handy.json`).

## Quick Start

### 1. Desktop App (`app/`)

**Prerequisites:** Windows 10/11, [Rust toolchain](https://rustup.rs/) (MSVC target), Windows SDK (`rc.exe` optional for embedding the app icon).

```powershell
cd app
cargo test
cargo build --release
```

On first launch without an existing vault, Basalt creates a self-contained demo vault so you can explore the editor, Cosmos view, and Canvas immediately.

To install shortcuts and start the background helper (`--helfer`):

```powershell
.\install.ps1
```

To register Basalt as a local MCP server in Claude Code:

```powershell
.\connect-claude.ps1
```

### 2. Sync Relay (`relay/`, optional)

**Prerequisites:** Node.js 22+ (`>=22.19` / `24.11+` / `26+`) and a free Cloudflare account.

```powershell
cd relay
npm ci
npm run check
npm test
.\einrichten.ps1
```

`einrichten.ps1` deploys your own `basalt-sync` Cloudflare Worker, sends only the SHA-256 token hash (`basalt --sync-hash`) as `BASALT_TOKEN_HASH`, and stores the worker URL locally via `basalt --sync-url`.

### 3. Android App (`handy/`, optional)

**Prerequisites:** JDK 21+ and Android SDK (Platform 37.2 configured via `handy/local.properties` with `sdk.dir=...`).

```powershell
cd handy
.\gradlew testDebugUnitTest assembleRelease
```

#### Release Signing
Create a release keystore once and **keep a secure backup** (Android only allows in-place updates signed with the same key):

```powershell
keytool -genkeypair -v -keystore basalt-release.jks -keyalg RSA -keysize 2048 -validity 10000 -alias basalt
```

Provide signing credentials via gitignored `handy/keystore.properties` (or environment variables `BASALT_KEYSTORE_PATH`, `BASALT_KEYSTORE_PASSWORD`, `BASALT_KEY_ALIAS`, `BASALT_KEY_PASSWORD`):

```properties
storeFile=path/to/basalt-release.jks
storePassword=...
keyAlias=basalt
keyPassword=...
```

See [handy/LIESMICH.md](handy/LIESMICH.md) for German mobile build & relay notes.

## Optional Privacy Filter & External Feeds

- **Sync exclusion keywords:** Edit `%APPDATA%\Basalt\handy.json` and add `"ohne": ["private", "confidential"]` so any note, task, or deadline matching those terms stays strictly on your PC.
- **Optional dashboard feeds:** See [examples/connect-feeds.ps1](examples/connect-feeds.ps1) to wire optional JSON feeds (token usage, market series, content plan, calendar events) into Basalt's `settings.json`.

## Security & Licenses

- Security model and vulnerability reporting: [SECURITY.md](SECURITY.md)
- Contributing guidelines: [CONTRIBUTING.md](CONTRIBUTING.md)
- Third-party attributions (including [Phosphor Icons](https://phosphoricons.com), MIT): [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)
- Licensed under the [Apache License 2.0](LICENSE).
