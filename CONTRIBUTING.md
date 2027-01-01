# Contributing to Basalt

Thanks for your interest in contributing! Basalt is a monorepo with three components (`app/`, `handy/`, and `relay/`).

## Local Development

### Desktop (`app/`)
```powershell
cd app
cargo test
cargo clippy --all-targets
```

### Android (`handy/`)
Requires Android SDK Platform 37.2 configured in `handy/local.properties` (`sdk.dir=...`).
```powershell
cd handy
.\gradlew testDebugUnitTest
```

### Relay (`relay/`)
```powershell
cd relay
npm ci
npm run check
npm test
```

## Pull Requests

1. Fork or branch from `main` using a descriptive branch name (`fix/...`, `feat/...`, `docs/...`).
2. Keep changes focused and include unit tests where applicable.
3. Never commit personal vault data, keystores (`*.jks`, `*.keystore`), `keystore.properties`, `local.properties`, or real Cloudflare Worker URLs.
4. Make sure CI checks pass before requesting review.

## License

By contributing, you agree that your contributions will be licensed under the [Apache License 2.0](LICENSE).
