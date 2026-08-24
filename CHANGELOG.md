# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Fixed

- `testupdater serve` now writes the manifest platform key with the
  library's own naming (`Release::current_platform()`, e.g.
  `windows/amd64`) instead of `std::env::consts` (which yields
  `windows/x86_64`). Previously `/api/check` against a served manifest
  failed with "no asset for platform" on every platform whose Rust arch
  name differs from the Go-style key the library looks up.
- `testupdater daemon` no longer uses `update_and_restart()` on Windows.
  The built-in restart spawns the new process while the old daemon still
  holds the listen port, so the new process fails to bind
  (`WSAEADDRINUSE`), exits 1 during the 2s health check, and the update
  is reported failed with the old process left running from the renamed
  binary (disk already v2, memory still v1). The daemon now performs the
  documented split flow — `update()` (swap only) → graceful shutdown to
  release the listener → `do_restart()` — and the upgraded process
  serves the same port with zero interruption.
- Clippy 1.97 compliance: `progress.rs` uses `checked_div` instead of a
  manual `total > 0` guard; `restart.rs` uses `std::io::Error::other`.
  These new lints had left the `clippy` CI job red on `main` since the
  initial commit.
- The MSRV 1.75 CI job builds again. `Cargo.lock` is back to the v3
  format (v4 is unreadable by cargo < 1.78) and completes the missing
  entries for the `tls-rustls` feature, with every in-graph dependency
  pinned to an MSRV-compatible release (`clap` 4.5, `tempfile` 3.14,
  `indexmap` 2.7, `idna_adapter` 1.1, `native-tls` 0.2.13,
  `windows-registry` 0.5, …). Verified with the real 1.75.0 toolchain:
  `cargo build/test --workspace --locked` green.

### Changed

- `scripts/e2e-test.sh` replaces the `python3 -m http.server` mock with
  `testupdater serve` (also covering the manifest-generation path),
  drops the Python dependency, runs on Windows (Git Bash) as well as
  Linux/macOS, and treats a disk-upgraded-but-daemon-not-restarted
  outcome as a failure instead of a pass. The CI `e2e` job now runs on
  `ubuntu-latest` and `windows-latest`.

### Security

- `Updater::new` no longer panics on a malformed public key — the error
  is returned from `check()` / `update()` as `Error::InvalidPublicKey`.
  Library code must not abort the consumer's process.
- Release manifest body is now read with a per-chunk size cap (1 MB
  applied as bytes stream in), so a server that omits or lies about
  `Content-Length` can no longer allocate unbounded RAM before the
  cap is checked.
- Asset download enforces a 1 GB hard cap even when the manifest
  omits `size`, closing a disk-fill DoS path.
- Temporary file is now `chmod 0755` AFTER SHA256 and signature
  verification, so an unverified binary is never executable on disk.
- `check()` now validates the manifest's `version` field; a manifest
  with a malformed version (e.g. `"1.x"`, `"1.0.0-evil"`) is rejected
  before `parse_version`'s silent 0.0.0 fallback could be reached.
- `upgrade_to_https` matches the scheme case-insensitively per RFC
  3986 §3.1; `HTTP://example.com` is upgraded, not passed through.
- The `/api/update` endpoint emits a `tracing::warn!` at router
  construction time when `auth_token` is `None`, and the docstring
  is explicit that production servers must pass `Some(token)`.

### Changed

- The blocking `Source::get_latest` call in the server's
  `handle_check` is now dispatched through `tokio::task::spawn_blocking`
  so a slow manifest host cannot freeze the other endpoints.
- `server::handle_update` now calls `progress.set_error(&err)` on
  update failure, so a `/api/progress` poller sees the error state
  instead of a stale `phase=downloading`.
- Temp-file cleanup is a `Drop` guard now, so a panic between
  download and `self_replace` no longer leaks the temp file.
- `Result::inspect_err` (stabilized in Rust 1.76) replaced with a
  `match` block in `Updater::update_inner`; crate now builds on the
  declared MSRV of 1.75.
- The `cmd/testupdater` binary now lives under `src/main.rs` (standard
  cargo layout). The e2e harness moved to `scripts/e2e-test.sh`.

### Fixed

- The "clear the poison state" comment on the update mutex was
  misleading: `PoisonError::into_inner()` does NOT clear the flag.
  Updated to accurately describe the behavior and the recovery pattern.
- `cmd/testupdater/Cargo.lock` removed (workspace lock lives at the
  repo root).

## [0.1.0] — 2026-06-11

Initial public release.

### Added

- `HttpSource` for fetching JSON release manifests over HTTPS, with automatic
  `http://` → `https://` upgrade for non-localhost URLs.
- `Updater` and `UpdaterOptions` for end-to-end check + download + replace +
  restart flow.
- `download_and_replace` lower-level API with `DownloadConfig` for retries,
  timeout, progress callback, and optional Minisign public key.
- `signature` module with `parse_public_key`, `parse_signature`, `verify_file`
  for standalone Minisign (Ed25519) signature verification.
- SHA256 integrity check (case-insensitive, empty hash rejected).
- 1 MB cap on release manifest, in-loop size cap on asset download.
- Concurrent-update guard via mutex with poison recovery.
- `ProgressState` typed snapshot (active/phase/percent/downloaded/total/error).
- Restart-in-place: `execv` on Unix (PID preserved), spawn + 2 s `try_wait`
  health check on Windows.
- Optional `server` feature exposing an `axum` router with `/api/version`,
  `/api/check`, `/api/update`, `/api/progress` endpoints; bearer-token auth on
  `/api/update`; constant-time token comparison.
- Go-compatible architecture mapping (`amd64`, `arm64`, `386`, `ppc64`,
  `ppc64le`, `riscv64`, `loong64`) for cross-language manifest interop.
- `examples/minimal.rs` runnable example.

### Security

- HTTPS-only transport for non-localhost manifest and asset URLs.
- Asymmetric Ed25519/Minisign signature verification (opt-in, fail-closed when
  configured).
- Bounded download buffers; no allocation proportional to attacker-controlled
  sizes.

[Unreleased]: https://github.com/viccom/rs-selfupdater/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/viccom/rs-selfupdater/releases/tag/v0.1.0
