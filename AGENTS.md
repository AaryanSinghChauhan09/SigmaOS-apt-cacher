# AGENTS.md — SigmaOS-apt-cacher

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Rules

- No unsafe code (`#![forbid(unsafe_code)]`).
- No hardcoded secrets — env vars or secret manager only.
- GPL-3.0-or-later. SigmaOS identity only; no upstream project references.
- Single `main` branch; feature branches only for work needing tests.
- Tests follow AAA pattern.
- Component manifest: `COMPONENT.toml`. Interconnect: `tools-sigmaos.sh`.
- NO DEMO & NO STUB — real working code only.

## Component notes

- `apt-cacher.conf` parser: flat `key = value` with `#`/`;` comments
  (quote-aware), quoted strings, `(item ...)` lists, typed getters
  (`get_str`/`get_bool`/`get_uint`/`get_list`), canonical `render`.
- Semantics helpers: `acl_match` (exact/`*.suffix` glob/`host:port`/
  `*` patterns for `allowed_hosts`-style ACLs) and `remap_path`
  (`remap_base` + `remap_base_slug` cache-path computation).
- CLI: `check`, `get`, `list`, `acl HOST [PORT]`, `remap PATH`, `dump`;
  `--conf FILE` override (default `/etc/apt/apt-cacher.conf`).

## Repository Skill

- Read `.agents/skills/sigmaos-apt-cacher-maintenance/SKILL.md` before changing code, tests, manifests, or documentation.
- Also load `~/.agents/skills/sigmaos-universal-component-maintenance/SKILL.md` (universal rules for all SigmaOS repos).
- Also load `~/.agents/skills/sigmaos-engineering-principles-extended/SKILL.md` (domain-specific rules).
- Also load `.agents/skills/sigmaos-debian-mint-parity/SKILL.md`, `.agents/skills/sigmaos-testing-and-verification/SKILL.md`, and `.agents/skills/sigmaos-docs-wiki-and-security/SKILL.md`.
