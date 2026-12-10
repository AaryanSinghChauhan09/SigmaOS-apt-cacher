//! apt-cacher(8)-compatible configuration model for the SigmaOS
//! Debian-compat layer.
//!
//! Parses `/etc/apt/apt-cacher.conf` — a flat `key = value` file where
//! values may be quoted strings, bare words, numbers, booleans, or
//! parenthesized lists `(item item ...)`. `#` comments and `;`
//! comments are supported. Provides typed getters plus the ACL /
//! remap-base semantics apt-cacher applies to incoming requests.
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Errors produced while parsing apt-cacher.conf or operating the cache store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcError {
    /// A non-blank, non-comment line without `=`.
    BadLine(usize, String),
    /// Unterminated quote or paren list.
    Unterminated(usize, String),
    /// Path escapes cache root or is invalid.
    UnsafePath(String),
    /// Write/fetch attempted while offline mode is active.
    Offline(String),
    /// Underlying filesystem error.
    Io(String),
}

impl fmt::Display for AcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AcError::BadLine(n, l) => write!(f, "line {}: expected key = value: {:?}", n + 1, l),
            AcError::Unterminated(n, l) => {
                write!(f, "line {}: unterminated value: {:?}", n + 1, l)
            }
            AcError::UnsafePath(m) => write!(f, "unsafe cache path: {m}"),
            AcError::Offline(m) => write!(f, "offline mode: {m}"),
            AcError::Io(m) => write!(f, "I/O error: {m}"),
        }
    }
}

impl std::error::Error for AcError {}

/// Parsed apt-cacher.conf: key → raw value string.
#[derive(Debug, Default, Clone)]
pub struct AptCacherConf {
    /// Lowercased key → value text (list parens preserved).
    pub values: BTreeMap<String, String>,
}

impl AptCacherConf {
    /// Parse conf content. `#`/`;` comments, `key = value` lines.
    /// Keys are case-insensitive (stored lowercase).
    pub fn parse(text: &str) -> Result<Self, AcError> {
        let mut conf = AptCacherConf::default();
        for (i, raw) in text.lines().enumerate() {
            let line = strip_comment(raw).trim();
            if line.is_empty() {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else {
                return Err(AcError::BadLine(i, raw.to_string()));
            };
            let key = k.trim().to_ascii_lowercase();
            if key.is_empty() {
                return Err(AcError::BadLine(i, raw.to_string()));
            }
            let val = v.trim();
            // paren lists may span the rest of the line only —
            // apt-cacher.conf does not continue lists across lines.
            if val.starts_with('(') && !val.contains(')') {
                return Err(AcError::Unterminated(i, raw.to_string()));
            }
            if val.starts_with('"') && !val.ends_with('"') && val.len() > 1 {
                return Err(AcError::Unterminated(i, raw.to_string()));
            }
            conf.values.insert(key, val.to_string());
        }
        Ok(conf)
    }

    /// Raw value for `key` (case-insensitive).
    pub fn get(&self, key: &str) -> Option<&str> {
        self.values
            .get(&key.to_ascii_lowercase())
            .map(|s| s.as_str())
    }

    /// String value with surrounding quotes stripped.
    pub fn get_str(&self, key: &str) -> Option<String> {
        self.get(key).map(unquote)
    }

    /// Boolean value: `1`, `true`, `yes`, `on` → true;
    /// `0`, `false`, `no`, `off` → false.
    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.get_str(key).as_deref().map(|s| s.to_ascii_lowercase()) {
            Some(s) => matches!(s.as_str(), "1" | "true" | "yes" | "on"),
            None => default,
        }
    }

    /// Unsigned integer value.
    pub fn get_uint(&self, key: &str) -> Option<u64> {
        self.get_str(key)?.trim().parse().ok()
    }

    /// List value: `(a b c)` → [`a`,`b`,`c`]; a bare value yields a
    /// single-element list. Quotes inside lists are stripped per item.
    pub fn get_list(&self, key: &str) -> Vec<String> {
        let Some(raw) = self.get(key) else {
            return Vec::new();
        };
        let raw = raw.trim();
        let inner = if raw.starts_with('(') && raw.ends_with(')') {
            &raw[1..raw.len() - 1]
        } else {
            raw
        };
        inner
            .split_whitespace()
            .map(unquote)
            .filter(|s| !s.is_empty())
            .collect()
    }

    /// Canonical re-render: `key = value` lines, sorted by key.
    pub fn render(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.values {
            out.push_str(k);
            out.push_str(" = ");
            out.push_str(v);
            out.push('\n');
        }
        out
    }
}

/// Strip `#`/`;` comments — but not inside quotes.
fn strip_comment(line: &str) -> &str {
    let mut in_quote = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => in_quote = !in_quote,
            '#' | ';' if !in_quote => return &line[..i],
            _ => {}
        }
    }
    line
}

/// Strip one layer of surrounding double quotes.
fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        s[1..s.len() - 1].to_string()
    } else {
        s.to_string()
    }
}

// ---------------------------------------------------------------------
// apt-cacher semantics helpers
// ---------------------------------------------------------------------

/// `allowed_hosts` / `acl_no_mtime` style ACL entry matcher.
/// Entries are host patterns: exact `host`, `host:port`, or glob
/// `*.example.com` / `*` (match all). Case-insensitive.
pub fn acl_match(patterns: &[String], host: &str, port: Option<u16>) -> bool {
    let host_l = host.to_ascii_lowercase();
    let hostport = match port {
        Some(p) => format!("{host_l}:{p}"),
        None => host_l.clone(),
    };
    patterns.iter().any(|pat| {
        let p = pat.trim().to_ascii_lowercase();
        if p == "*" {
            return true;
        }
        // glob *.suffix matches host and any subdomain
        if let Some(suffix) = p.strip_prefix("*.") {
            return host_l == suffix || host_l.ends_with(&format!(".{suffix}"));
        }
        p == host_l || p == hostport
    })
}

/// Compute the cache path for a request URL path.
/// When `remap_base` is configured, requests are served under
/// `/{remap_base_slug}` (default `_archive`): `/ubuntu/x` →
/// `/_archive/ubuntu/x`. Paths already carrying the slug prefix are
/// returned unchanged. Returns `None` when remapping is not configured.
pub fn remap_path(conf: &AptCacherConf, path: &str) -> Option<String> {
    let base = conf.get_str("remap_base")?;
    if base.trim().is_empty() {
        return None;
    }
    let slug = conf
        .get_str("remap_base_slug")
        .unwrap_or_else(|| "_archive".to_string());
    let slug = slug.trim_matches('/');
    let norm = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    let prefix = format!("/{slug}");
    if norm == prefix || norm.starts_with(&format!("{prefix}/")) {
        Some(norm)
    } else {
        Some(format!("{prefix}{norm}"))
    }
}

/// Well-known apt-cacher.conf defaults (used when a key is absent).
pub const DEFAULT_CACHE_DIR: &str = "/var/cache/apt-cacher";
pub const DEFAULT_LOG_FILE: &str = "/var/log/apt-cacher/apt-cacher.log";

/// Local package cache store with offline-mode enforcement and import/export.
#[derive(Debug, Clone)]
pub struct CacheStore {
    pub root: PathBuf,
    pub offline: bool,
}

impl CacheStore {
    /// Create a cache store rooted at `root`.
    pub fn new(root: PathBuf, offline: bool) -> Self {
        Self { root, offline }
    }

    /// Resolve `rel` safely inside `self.root`, rejecting traversal or absolute paths.
    pub fn safe_path(&self, rel: &str) -> Result<PathBuf, AcError> {
        let trimmed = rel.trim();
        if trimmed.is_empty() || trimmed.contains('\0') || trimmed.contains('\\') {
            return Err(AcError::UnsafePath(format!("invalid key {rel:?}")));
        }
        let p = Path::new(trimmed);
        let mut clean = PathBuf::new();
        for comp in p.components() {
            match comp {
                Component::Normal(seg) => clean.push(seg),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(AcError::UnsafePath(format!(
                        "refusing non-relative or parent-traversal path {rel:?}"
                    )));
                }
            }
        }
        if clean.as_os_str().is_empty() {
            return Err(AcError::UnsafePath("empty relative path".into()));
        }
        Ok(self.root.join(clean))
    }

    /// Look up cached bytes for `rel`. Returns `Ok(None)` on cache miss.
    pub fn lookup(&self, rel: &str) -> Result<Option<Vec<u8>>, AcError> {
        let path = self.safe_path(rel)?;
        match fs::read(&path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(AcError::Io(e.to_string())),
        }
    }

    /// Atomically store `data` under `rel`. Fails fast when `offline` is true.
    pub fn store(&self, rel: &str, data: &[u8]) -> Result<PathBuf, AcError> {
        if self.offline {
            return Err(AcError::Offline(format!(
                "cannot populate {rel:?} while offline"
            )));
        }
        let dst = self.safe_path(rel)?;
        write_atomic(&dst, data)?;
        Ok(dst)
    }

    /// Seed cache from a local directory of `.deb`/index files (allowed offline).
    pub fn import_dir(&self, src: &Path) -> Result<usize, AcError> {
        if !src.is_dir() {
            return Err(AcError::Io(format!("not a directory: {}", src.display())));
        }
        copy_tree_filtered(src, src, &self.root, is_cacheable_filename)
    }

    /// Export cached files to `dst` for air-gapped SigmaOS systems.
    pub fn export_dir(&self, dst: &Path) -> Result<usize, AcError> {
        if !self.root.is_dir() {
            return Err(AcError::Io(format!(
                "cache dir does not exist: {}",
                self.root.display()
            )));
        }
        copy_tree_filtered(&self.root, &self.root, dst, |_| true)
    }
}

fn is_cacheable_filename(name: &str) -> bool {
    name.ends_with(".deb")
        || name.ends_with(".udeb")
        || name.ends_with(".dsc")
        || name.starts_with("Packages")
        || name.starts_with("Sources")
        || name == "Release"
        || name == "InRelease"
        || name == "Release.gpg"
}

fn write_atomic(dst: &Path, data: &[u8]) -> Result<(), AcError> {
    let parent = dst
        .parent()
        .ok_or_else(|| AcError::UnsafePath("missing parent dir".into()))?;
    fs::create_dir_all(parent).map_err(|e| AcError::Io(e.to_string()))?;
    let tmp = dst.with_extension(format!("tmp.{}", std::process::id()));
    fs::write(&tmp, data).map_err(|e| AcError::Io(e.to_string()))?;
    fs::rename(&tmp, dst).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        AcError::Io(e.to_string())
    })
}

fn copy_tree_filtered<F>(
    root: &Path,
    cur: &Path,
    dst_root: &Path,
    pred: F,
) -> Result<usize, AcError>
where
    F: Fn(&str) -> bool + Copy,
{
    let mut count = 0usize;
    let entries = fs::read_dir(cur).map_err(|e| AcError::Io(e.to_string()))?;
    for entry in entries {
        let entry = entry.map_err(|e| AcError::Io(e.to_string()))?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let ft = entry.file_type().map_err(|e| AcError::Io(e.to_string()))?;
        if ft.is_dir() {
            count += copy_tree_filtered(root, &path, dst_root, pred)?;
        } else if ft.is_file() && pred(&name) {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| AcError::Io(e.to_string()))?;
            let dst = dst_root.join(rel);
            let data = fs::read(&path).map_err(|e| AcError::Io(e.to_string()))?;
            write_atomic(&dst, &data)?;
            count += 1;
        }
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONF: &str = r#"
# apt-cacher config
cache_dir = "/var/cache/apt-cacher"
debug = 0
max_files = 10000
allowed_hosts = (archive.ubuntu.com security.ubuntu.com *.debian.org)
remap_base = "http://localhost:3142"
remap_base_slug = "_apt"
offline_mode = false
bind_address = "0.0.0.0"
"#;

    fn conf() -> AptCacherConf {
        AptCacherConf::parse(CONF).unwrap()
    }

    #[test]
    fn parses_kv_and_comments() {
        let c = conf();
        assert_eq!(
            c.get_str("cache_dir").as_deref(),
            Some("/var/cache/apt-cacher")
        );
        assert_eq!(c.get_uint("max_files"), Some(10000));
        assert!(!c.get_bool("offline_mode", true));
        assert!(!c.get_bool("debug", true));
    }

    #[test]
    fn list_values() {
        let c = conf();
        let hosts = c.get_list("allowed_hosts");
        assert_eq!(hosts.len(), 3);
        assert_eq!(hosts[0], "archive.ubuntu.com");
        assert_eq!(hosts[2], "*.debian.org");
    }

    #[test]
    fn bool_variants() {
        let c = AptCacherConf::parse("a = true\nb = \"yes\"\nc = off\nd = 1\n").unwrap();
        assert!(c.get_bool("a", false));
        assert!(c.get_bool("b", false));
        assert!(!c.get_bool("c", true));
        assert!(c.get_bool("d", false));
        assert!(c.get_bool("missing", true)); // default honored
    }

    #[test]
    fn rejects_bad_lines() {
        assert!(matches!(
            AptCacherConf::parse("no equals sign"),
            Err(AcError::BadLine(0, _))
        ));
        assert!(matches!(
            AptCacherConf::parse("k = (unclosed"),
            Err(AcError::Unterminated(0, _))
        ));
    }

    #[test]
    fn comment_inside_quotes_preserved() {
        let c = AptCacherConf::parse("msg = \"a # not comment\" # real\n").unwrap();
        assert_eq!(c.get_str("msg").as_deref(), Some("a # not comment"));
    }

    #[test]
    fn acl_exact_glob_and_port() {
        let pats = vec![
            "archive.ubuntu.com".to_string(),
            "*.debian.org".to_string(),
            "localhost:3142".to_string(),
        ];
        assert!(acl_match(&pats, "archive.ubuntu.com", None));
        assert!(acl_match(&pats, "ftp.debian.org", None));
        assert!(acl_match(&pats, "debian.org", None)); // *. matches apex too
        assert!(!acl_match(&pats, "evil.com", None));
        assert!(acl_match(&pats, "localhost", Some(3142)));
        assert!(!acl_match(&pats, "localhost", Some(8080)));
        assert!(acl_match(&["*".to_string()], "anything.example", None));
    }

    #[test]
    fn remap_prepends_slug() {
        let c = conf();
        assert_eq!(
            remap_path(&c, "/ubuntu/dists/jammy/Release"),
            Some("/_apt/ubuntu/dists/jammy/Release".to_string())
        );
        // already carrying the slug prefix → unchanged
        assert_eq!(
            remap_path(&c, "/_apt/ubuntu/x"),
            Some("/_apt/ubuntu/x".to_string())
        );
        // no remap_base → None
        let bare = AptCacherConf::parse("cache_dir = /tmp\n").unwrap();
        assert_eq!(remap_path(&bare, "/x"), None);
    }

    #[test]
    fn render_roundtrip() {
        let c = conf();
        let text = c.render();
        let c2 = AptCacherConf::parse(&text).unwrap();
        assert_eq!(c.values, c2.values);
    }

    #[test]
    fn cache_store_rejects_traversal_and_offline_writes_aaa() {
        // Arrange
        let root = std::env::temp_dir().join(format!("ac-unit-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let online = CacheStore::new(root.clone(), false);
        let offline = CacheStore::new(root.clone(), true);

        // Act & Assert
        assert!(matches!(
            online.safe_path("../etc/shadow"),
            Err(AcError::UnsafePath(_))
        ));
        assert!(matches!(
            offline.store("pool/a.deb", b"x"),
            Err(AcError::Offline(_))
        ));
        online.store("pool/a.deb", b"hello").unwrap();
        assert_eq!(
            offline.lookup("pool/a.deb").unwrap(),
            Some(b"hello".to_vec())
        );
        let _ = fs::remove_dir_all(&root);
    }
}
