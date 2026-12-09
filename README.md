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
