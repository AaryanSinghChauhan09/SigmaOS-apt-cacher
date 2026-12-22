# SigmaOS-apt-cacher Component Wiki

apt-cacher(8)-compatible configuration model

## Overview

SigmaOS-apt-cacher is a SigmaOS component. **Language:** rust · **Tier:** 2 · **Stability:** implemented

**Provides:** `apt-cacher`, `sigmaos-apt-cacher`

**Depends on:** (none)

**License:** GPL-3.0-or-later · **Maturity:** Implemented

**Test evidence:** 9 unit tests + 3 AAA CLI integration tests (CacheStore, offline mode, import/export, path-traversal guard); cargo test, fmt, clippy -D warnings green; tests/build-deb.sh PASS

## Engineering principles

SigmaOS components follow fleet-wide rules: single responsibility,
fail-fast errors, secure defaults, SOLID/GRASP, DRY/KISS/YAGNI,
AAA + FIRST testing, SigmaOS identity only, GPL-3.0-or-later, and
`#![forbid(unsafe_code)]` outside kernel/driver modules.

## Development & verification

Run the build/test/lint gates before committing:

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

See `AGENTS.md` and `COMPONENT.toml` for the full contract and agent rules.

## Roadmap

**Next milestone:** HTTP/1.1 proxy listener bridging CacheStore to apt clients

## See Also

- [Home](Home.md)
- [SigmaOS connector](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet registry and hub

---

*This page summarizes registry metadata; implementation details are established from the component repository's source, CI, and release evidence.*
