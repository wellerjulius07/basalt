# Security Policy

## Reporting a Vulnerability

If you discover a security vulnerability in Basalt (desktop app, Android companion, or Cloudflare relay), please **do not** open a public issue.

Instead, report it privately via GitHub Security Advisories on this repository (`Security → Advisories → Report a vulnerability`). Include reproduction steps, affected component (`app`, `handy`, or `relay`), and impact assessment.

## Security Model & Known Boundaries

Basalt is designed as a **local-first, single-user** system:

1. **End-to-End Encrypted Sync (`app/src/sync.rs`, `handy/.../Core.kt`, `relay/src/index.ts`)**
   - A random 32-byte master key is generated on the desktop and paired with Android via QR code using a URL fragment (`https://<relay>/#<base64url-key>`), which browsers do not transmit to the server.
   - Separate keys are derived via HMAC-SHA256 for relay authentication (`basalt zugang`) and content encryption (`basalt inhalt`).
   - The relay only receives the SHA-256 hash of the auth token (`BASALT_TOKEN_HASH`) and compares bearer tokens using `crypto.subtle.timingSafeEqual`.
   - Payloads are encrypted with **AES-256-GCM** using random 12-byte nonces and context-bound AAD (`stand`, `notizen`, `op:<id>`).
   - **Desktop key storage:** On Windows, the master key is stored in `%APPDATA%\Basalt\handy.json` under the current OS user profile (same trust boundary as your local Markdown notes). On Android, it is protected by Android Keystore.
   - **Metadata visible to relay:** Operation count, payload sizes, timestamps, and last-seen activity timestamps.

2. **Sensitive-Content Sync Filter**
   - Notes are **not** synced to mobile unless their area is explicitly enabled in Settings.
   - You can configure exclusion keywords in `%APPDATA%\Basalt\handy.json` under `"ohne": ["keyword1", "keyword2"]` so matching notes, tasks, and deadlines stay local to your PC.

3. **Android Self-Update (`handy/.../Update.kt`)**
   - Optional updates fetched from your own relay verify the SHA-256 digest against `basalt.json` and rely on Android's package signature check (updates only install if signed by the same release keystore).
   - Always generate and back up your own **release keystore**—never distribute production builds signed with a debug keystore.

4. **Local MCP Server (`app/src/mcp.rs`)**
   - `basalt --mcp` communicates over stdio with local MCP clients (such as Claude Code) and operates on the configured vault directory. It validates note paths to prevent traversal outside the vault root and refuses destructive deletes via MCP.
