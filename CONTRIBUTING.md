# Contributing

Thanks for your interest in `selfupdater`! This document covers the
day-to-day mechanics of contributing. For the project background and
security model, see the [README](README.md).

## Development setup

Requirements:

- **Rust 1.75+** (the crate's MSRV — `rustup default 1.75` is fine)
- A C toolchain (for `self-replace`'s transitive deps on some platforms)
- Python 3 (only for the e2e test's `python3 -m http.server` mock host)
- `gh` CLI (only for the release flow, not required for normal dev)

Clone and build:

```sh
git clone https://github.com/viccom/rs-selfupdater
cd rs-selfupdater
cargo build --workspace --all-features
```

## Workflow

1. **Branch off `main`** with a descriptive name:
   - `feat/<short-name>` for new features
   - `fix/<short-name>` for bug fixes
   - `docs/<short-name>` for documentation-only changes
   - `refactor/<short-name>` for refactors with no behavior change

2. **Write the code.** Follow the conventions in the existing crate
   (the codebase is small enough to read in 10 minutes — that's the
   intended style baseline). Reuse existing error variants; don't add
   new ones unless the existing set is genuinely insufficient.

3. **Add or update tests** alongside the change. A bug fix without a
   regression test is a fix that will regress.

4. **Update the `[Unreleased]` section of `CHANGELOG.md`** with a
   short note describing the change and which layer (security,
   performance, API, etc.) it belongs to.

5. **Run the local quality gate** before pushing:

   ```sh
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   cargo test --workspace --all-features
   cargo build --release -p testupdater
   ./scripts/e2e-test.sh      # touches the network, network-mock server
   ```

6. **Open a PR** using the provided template. The CI matrix must be
   green before review.

## Coding conventions

- **No `panic!` in library code.** Library constructors must return
  `Result` or defer validation to a public method. Crashing the
  consumer's process is not acceptable.
- **No `unwrap()` on user-controlled or attacker-controlled data.**
  Use `?` with a typed error variant.
- **No allocation proportional to attacker-controlled sizes** without
  a hard cap applied per chunk.
- **No new transitive dependencies** without a strong reason. Each
  dep is a supply-chain surface.
- **Comments explain WHY, not WHAT.** Code that needs a comment to
  explain what it does should be rewritten to be self-explanatory.
- **Each line of a diff should trace to the task.** No opportunistic
  "while I'm here" cleanups in unrelated files.

## Adding a new dependency

1. Check that the dep is actively maintained and has a permissive
   license (MIT / Apache-2.0 / BSD).
2. Verify the dep compiles on the declared MSRV without
   `rust-version` overrides.
3. Pin to a major version (`"1"`, not `"1.2.3"`) and let
   Dependabot drive updates.
4. Document WHY in the commit message and PR description.

## Release process

The release flow is automated via `.github/workflows/release.yml`:

1. Update `Cargo.toml` version and `CHANGELOG.md` (move `[Unreleased]`
   entries under a dated version heading).
2. Commit on `main` with a message like `release: 0.2.0`.
3. Tag: `git tag v0.2.0 && git push --tags`.
4. CI publishes to crates.io. Confirm at <https://crates.io/crates/selfupdater>.

## Security issues

Please do **not** file public issues for security vulnerabilities.
See [SECURITY.md](SECURITY.md) for the disclosure process.
