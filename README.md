# selfupdater

[![Crates.io](https://img.shields.io/crates/v/selfupdater.svg)](https://crates.io/crates/selfupdater)
[![Docs.rs](https://docs.rs/selfupdater/badge.svg)](https://docs.rs/selfupdater)
[![CI](https://github.com/viccom/rs-selfupdater/actions/workflows/ci.yml/badge.svg)](https://github.com/viccom/rs-selfupdater/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE)
[![MSRV 1.75](https://img.shields.io/badge/MSRV-1.75-blue.svg)](Cargo.toml)
[![Dependency status](https://deps.rs/repo/github/viccom/rs-selfupdater/status.svg)](https://deps.rs/repo/github/viccom/rs-selfupdater)

Cross-platform binary self-updater for Rust CLI tools and daemons.

Inspired by [go-selfupdater](https://github.com/abemedia/go-update) and built on top of
[`self-replace`](https://crates.io/crates/self-replace).

## Features

- **HTTPS by default** — `http://` URLs auto-upgrade to `https://` (except localhost)
- **SHA256 integrity** — Every asset is hashed before installation; mismatch aborts the update
- **Ed25519 signature verification** — Optional [Minisign](https://jedisct1.github.io/minisign/)
  asymmetric signing for end-to-end authenticity (defends against compromised manifest hosts)
- **Atomic replacement** — Uses `self-replace` (rename-then-swap on Unix, schedule-on-restart on Windows)
- **Streaming downloads** — Bounded buffers, in-loop size cap, and 1 MB manifest cap protect against DoS
- **Restart in place** — `execv` on Unix preserves PID; on Windows spawns a new process and runs a 2-second health check
- **Progress reporting** — Pollable typed snapshot (active/phase/percent/error)
- **Optional HTTP server** — Drop-in `axum` router exposing `/api/version`, `/api/check`, `/api/update`, `/api/progress`

## Quickstart

Add to your `Cargo.toml`:

```toml
[dependencies]
selfupdater = "0.1"
```

Or install the demo CLI:

```sh
cargo install --git https://github.com/viccom/rs-selfupdater --bin testupdater
```

Wire it up in your binary:

```rust,no_run
use selfupdater::{HttpSource, Updater, UpdaterOptions};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let source = HttpSource::new("https://example.com/latest.json")?;
    let updater = Updater::new(source, env!("CARGO_PKG_VERSION"), UpdaterOptions::default());

    if let Some(release) = updater.check()? {
        println!("upgrading to {}", release.version);
        updater.update_and_restart(&release)?;
    } else {
        println!("already up to date");
    }
    Ok(())
}
```

The remote `latest.json` must look like:

```json
{
  "version": "1.2.3",
  "date": "2026-06-11T00:00:00Z",
  "assets": {
    "linux/amd64":   {"url": "https://example.com/myapp-linux-amd64",   "sha256": "...", "size": 4321000},
    "linux/arm64":   {"url": "https://example.com/myapp-linux-arm64",   "sha256": "...", "size": 4180000},
    "windows/amd64": {"url": "https://example.com/myapp-windows.exe",   "sha256": "...", "size": 4520000},
    "darwin/arm64":  {"url": "https://example.com/myapp-darwin-arm64",  "sha256": "...", "size": 4290000}
  }
}
```

Platform keys are `os/arch` using Go-compatible arch names (`amd64`, `arm64`, `386`, `ppc64`, `ppc64le`, `riscv64`, `loong64`).

## Security model

| Layer | Default | What it protects against |
|-------|---------|--------------------------|
| HTTPS transport | enforced for non-localhost | passive eavesdropping, on-path tampering |
| SHA256 integrity | enforced (empty hash rejected) | manifest/asset corruption in transit |
| 1 MB manifest cap | enforced | malicious server streaming GBs into RAM |
| In-loop size cap | enforced if `size > 0` in manifest | malicious asset streaming until disk full |
| **Ed25519 signature** | **opt-in** | **compromised manifest host or CDN** |

### Signature verification (recommended for production)

SHA256 alone trusts the manifest channel. If an attacker controls the manifest host (DNS, S3 bucket, CDN account),
they can substitute both the asset and its SHA256. Asymmetric signing closes that gap: the signing key lives offline,
only public keys ship with the binary.

Generate a key pair with [`minisign`](https://jedisct1.github.io/minisign/):

```sh
minisign -G -p minisign.pub -s minisign.key
# sign a release
minisign -S -s minisign.key -m myapp-linux-amd64
# produces myapp-linux-amd64.minisig
```

Embed the signature in your manifest (under each asset):

```json
"assets": {
  "linux/amd64": {
    "url":       "https://example.com/myapp-linux-amd64",
    "sha256":    "...",
    "size":      4321000,
    "signature": "untrusted comment: signature from minisign secret key\nRWQf...\ntrusted comment: timestamp:1717843200\tfile:myapp-linux-amd64\nyZ7..."
  }
}
```

Configure the updater with your public key:

```rust,no_run
use selfupdater::{HttpSource, Updater, UpdaterOptions};

let source = HttpSource::new("https://example.com/latest.json")?;
let opts = UpdaterOptions {
    public_key: Some(include_str!("path/to/minisign.pub").to_string()),
    ..Default::default()
};
let updater = Updater::new(source, env!("CARGO_PKG_VERSION"), opts);
# Ok::<(), selfupdater::Error>(())
```

When `public_key` is set, every asset MUST carry a valid signature or the update is rejected. Fail-closed.

## Optional HTTP server

Enable the `server` feature to mount a REST API for daemons:

```toml
[dependencies]
selfupdater = { version = "0.1", features = ["server"] }
```

```rust,no_run
use std::sync::Arc;
use selfupdater::{HttpSource, Updater, UpdaterOptions};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let source = HttpSource::new("https://example.com/latest.json")?;
let updater = Arc::new(Updater::new(source, env!("CARGO_PKG_VERSION"), UpdaterOptions::default()));
let app = selfupdater::server::router(updater, None);
let listener = tokio::net::TcpListener::bind("127.0.0.1:18080").await?;
axum::serve(listener, app).await?;
# Ok(()) }
```

Endpoints:

| Method | Path             | Description                          |
|--------|------------------|--------------------------------------|
| GET    | `/api/version`   | Current version, platform, exe path  |
| GET    | `/api/check`     | Check for newer release              |
| POST   | `/api/update`    | Start async update + restart         |
| GET    | `/api/progress`  | Download progress snapshot           |

Pass `Some("secret-token".to_string())` as the second argument to `router()` to require a bearer token on `/api/update`.

## Platform notes

- **Linux/macOS** — `execv` replaces the current process in place; PID is preserved.
- **Windows** — A new process is spawned (`CREATE_NEW_PROCESS_GROUP`); the parent waits 2 seconds polling `try_wait` for a health check, then exits. The replaced `.old` file remains until the next startup (file is locked by Windows).
- **Permissions** — On Unix the downloaded binary is `chmod 0755` before replacement.

## Examples

See [`examples/`](examples/) for runnable examples:

- [`examples/minimal/`](examples/minimal) — 30-line minimal updater binary
- [`cmd/testupdater/`](cmd/testupdater) — full daemon with REST API + web UI + mock release server

## Status

`0.1.x` — early stage. API may break between minor versions.

Production-readiness checklist:

- [x] HTTPS auto-upgrade
- [x] SHA256 integrity
- [x] Ed25519 signature verification (minisign)
- [x] Cross-platform atomic replacement
- [x] Restart-in-place (Unix execv / Windows spawn+health-check)
- [x] DoS protections (manifest cap, in-loop asset cap)
- [x] Concurrent-update guard
- [x] CI-tested on Linux/macOS/Windows
- [x] Authenticated `/api/update` endpoint
- [ ] Rollback API (planned)
- [ ] Async `Source` trait (currently sync via `reqwest::blocking`)

## Project layout

```
.
├── .github/            # CI, release, dependabot, issue/PR templates
├── cmd/testupdater/    # Demo CLI + daemon + mock update server
├── examples/minimal.rs # 30-line "check + update + restart" example
├── scripts/            # e2e regression harness
├── src/                # Library source (the published crate)
└── tests/              # Integration tests against the public API
```

## Contributing

Bug reports, feature requests, and PRs welcome. See
[CONTRIBUTING.md](CONTRIBUTING.md) for the dev workflow, and
[SECURITY.md](SECURITY.md) for how to report vulnerabilities privately.
All participants are expected to follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

## License

[MIT](LICENSE) © 2026 viccom
