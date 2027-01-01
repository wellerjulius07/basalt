# Changelog

All notable changes to Basalt will be documented in this file.

## [Unreleased]

### Changed
- Prepared repository for public open-source release under the Apache License 2.0.
- Removed hardcoded personal filter words and private workflow references; sync exclusion keywords are now fully user-configured via `"ohne"` in `handy.json`.
- Replaced precompiled `app/assets/basalt.res` binary with build-time compilation in `app/build.rs`.
- Switched Android release signing in `handy/build.gradle.kts` from debug keystore to external `keystore.properties` / environment variables.
- Added English CLI aliases (`--sync-hash`, `--sync-reset`, `--sync-url`) alongside German flags.
- Added `SECURITY.md`, `CONTRIBUTING.md`, `THIRD_PARTY_NOTICES.md`, GitHub issue templates, and GitHub Actions CI/Release workflows.

## [0.1.0] / Android [2.2] - 2027-01-01

### Added
- **Desktop (`app/`):** Rust/egui Markdown notes app with Obsidian vault compatibility, 3D WebGPU Cosmos view, Canvas, Graph, Today page, Quick Note (`Ctrl+Alt+N`), local MCP server (`--mcp`), and E2E encrypted background sync (`--helfer`).
- **Android (`handy/`):** Offline notes reader & search, create/append notes, task renaming & scheduling, exercise progression tracking, two home-screen widgets, reminders with lock-screen privacy, light & dark themes, and self-update via personal relay.
- **Relay (`relay/`):** Self-hosted Cloudflare Workers + SQLite Durable Object zero-knowledge relay with timing-safe bearer auth and 60-day automatic cleanup.
