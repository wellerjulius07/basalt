# Third-Party Notices

Basalt bundles or depends on the following third-party open-source assets and libraries:

## Phosphor Icons
- **File:** `handy/src/main/res/font/phosphor.ttf`
- **Project:** https://phosphoricons.com
- **License:** MIT License
- **Copyright:** Copyright (c) 2020 Phosphor Icons

## Runtime & Build Dependencies
- **Desktop (`app/`):** Rust crates listed in `app/Cargo.toml` and `app/Cargo.lock` (primarily MIT / Apache-2.0, including `eframe`/`egui`, `wgpu`, `chrono`, `regex`, `serde_json`, `rfd`, `trash`, `windows`).
- **Android (`handy/`):** AndroidX, Jetpack Compose, Material3, WorkManager, Robolectric, and ZXing (`handy/build.gradle.kts`, primarily Apache-2.0).
- **Relay (`relay/`):** Cloudflare Workers / Vite / Vitest packages listed in `relay/package.json` and `relay/package-lock.json` (primarily MIT / Apache-2.0).
