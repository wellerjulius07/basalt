# Changelog

All notable changes to Basalt will be documented in this file.

## [0.1.3] - 2027-01-02

### Added
- **Desktop (`app/`):** English/German UI localization foundation (`app/src/i18n.rs`) with language selector in Settings (#7, #31).

### Fixed
- **Desktop (`app/`):** Preserve balanced parentheses in bare URLs and handle numeric separators properly in `count_words` (#23, #24).
- **Desktop (`app/`):** Wipe encrypted relay data via `DELETE /v1/all` and clear `handy-stand.json` on `--sync-reset` (#27, #28).
- **Android (`handy/`):** Fix Unicode snippet bounds crash in `Notes.find()`, support `~~~` code fences, and strip `==highlight==` markers cleanly (#29, #30).
- **Relay (`relay/`):** Enforce chunked body size cap, strict `?after=` validation, `Cache-Control: no-store` headers, and empty-batch alarm guard (#25, #26).

## [0.1.2] - 2027-01-01

### Fixed
- **Desktop (`app/`):** Exclude legacy OpenGL (`Backends::GL`) from default `wgpu` backend probing on Windows (using `Backends::PRIMARY` unless `WGPU_BACKEND` is set), preventing startup `0xc0000005` crashes in AMD's OpenGL driver (`atio6axx.dll`) on hybrid AMD/NVIDIA systems.

## [0.1.1] - 2027-01-01

### Added
- **Desktop (`app/`):** In-app editor for sync privacy exclusion words (`ohne`) in Settings (#6, #9).
- **Desktop (`app/`):** Configurable per-category log auto-detection keywords via `app.log_keywords` in `settings.json` (#7, #10).
- **Desktop MCP (`app/`):** New `tags` tool, default `termine.json` path fallback, and exact heading match preference in `lesen` (#18, #19).
- **Android (`handy/`):** Disconnect now wipes encrypted relay data via `DELETE /v1/all`, clears pending operations, and cancels background workers (#16, #17).
- **Relay (`relay/`):** English/German `Accept-Language` localization and security headers on the pairing page (#7, #13).

### Fixed
- **Desktop (`app/`):** Enforce path boundaries in `Vault::resolve` suffix/folder matching and return `None` for unresolved `./` and `../` relative links (#11, #12).
- **Android (`handy/`):** Fix yearless Feb 29 date parsing in `Words.find` and clean up `Words.until` (#14, #15).

## [0.1.0] / Android [2.2] - 2027-01-01

### Added
- **Desktop (`app/`):** Rust/egui Markdown notes app with Obsidian vault compatibility, 3D WebGPU Cosmos view, Canvas, Graph, Today page, Quick Note (`Ctrl+Alt+N`), local MCP server (`--mcp`), and E2E encrypted background sync (`--helfer`).
- **Android (`handy/`):** Offline notes reader & search, create/append notes, task renaming & scheduling, exercise progression tracking, two home-screen widgets, reminders with lock-screen privacy, light & dark themes, and self-update via personal relay.
- **Relay (`relay/`):** Self-hosted Cloudflare Workers + SQLite Durable Object zero-knowledge relay with timing-safe bearer auth, authenticated `DELETE /v1/all` wipe endpoint, and 60-day automatic cleanup.
- **Open-Source Infrastructure:** Apache-2.0 license, `SECURITY.md`, `CONTRIBUTING.md`, `THIRD_PARTY_NOTICES.md`, GitHub issue templates, and GitHub Actions CI/Release workflows.
