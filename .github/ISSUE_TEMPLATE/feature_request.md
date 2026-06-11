---
name: Feature request
about: Suggest a new capability or API
title: "[feature] "
labels: ["enhancement"]
assignees: []
---

## Problem

What pain point or limitation does this solve? Why is the current
behavior not enough?

## Proposed solution

A short description of the API or behavior you want. For API
changes, sketch the public surface:

```rust
// signature sketch
fn new_method(&self) -> Result<NewType, Error> { ... }
```

## Alternatives considered

What other approaches did you consider, and why is the proposed one
better?

## Compatibility impact

- Breaking change to the public API? yes / no
- Affects the `server` feature? yes / no
- Affects the manifest format? yes / no
- Affects the `DownloadConfig` / `UpdaterOptions` structs? yes / no

## Additional context

Links to upstream go-selfupdater, related issues, or other Rust
crates that solved a similar problem.
