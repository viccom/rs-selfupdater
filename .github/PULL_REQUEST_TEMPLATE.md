## Summary

One or two sentences describing what this PR changes and why.

## Test plan

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] `cargo test --workspace --all-features`
- [ ] `cargo build --release -p testupdater` and `./scripts/e2e-test.sh`
      (only required if the change touches the network, signature
      flow, replace logic, or the demo daemon)

## Checklist

- [ ] CHANGELOG.md updated under `[Unreleased]`
- [ ] Public API changes are documented in the crate doc comments
- [ ] New behavior is covered by unit tests
- [ ] If this is a breaking change, called out in the PR title with `!`
      and the migration path is in the description
- [ ] Commit history is clean (no fixup / wip / debug commits)

## Related issues

Closes #<issue-number> (or "Fixes", "Refs", etc.)
