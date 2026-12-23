# SigmaOS-apt-cacher

`apt-cacher.conf` parser and ACL/remap-path model for the SigmaOS
Debian-compat layer. Covers the flat `key = value` config format
(quoted strings, `(list)` values, `#`/`;` comments) plus the
`allowed_hosts` ACL matcher and `remap_base`/`remap_base_slug`
cache-path semantics.

Category: system
Kind: command
Language: Rust

## Usage

```sh
apt-cacher --conf=/etc/apt/apt-cacher.conf check
apt-cacher get cache_dir
apt-cacher list allowed_hosts
apt-cacher acl archive.ubuntu.com
apt-cacher remap /ubuntu/dists/stable/Release
```

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

## Packaging

`scripts/build-deb.sh` builds the binary with cargo and packs it as
`sigmaos-apt-cacher_<ver>_<arch>.deb` via `dpkg-deb` for the SigmaOS Debian overlay
(`SigmaOS-pkgs-deb`, suite `trixie-sigmaos`). The binary
installs as `/usr/bin/sigmaos-apt-cacher` — never the upstream archive name — so
it cannot collide with the corresponding Debian package.
`tests/build-deb.sh` verifies the package. Flags: `--debug`,
`--output=DIR`, `--version=VER` (default `0.1.0-1` from `Cargo.toml`).

## What's next

- Declared next milestone: HTTP/1.1 proxy listener bridging CacheStore to apt clients
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

## See Also
