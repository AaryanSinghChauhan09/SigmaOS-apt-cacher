// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! apt-cacher — inspect and validate apt-cacher.conf.

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_apt_cacher::{acl_match, remap_path, AptCacherConf, CacheStore, DEFAULT_CACHE_DIR};

const USAGE: &str = "usage: apt-cacher [options] <command> [args]\n\
\x20  check                  validate and summarize the config\n\
\x20  get KEY                print a scalar value\n\
\x20  list KEY               print a list value, one item per line\n\
\x20  acl HOST [PORT]        test allowed_hosts ACL\n\
\x20  remap PATH             compute the remapped cache path\n\
\x20  cache-get REL_PATH     check/read a cached artifact from cache_dir\n\
\x20  import SRC_DIR         import package/index files into cache_dir\n\
\x20  export DST_DIR         export cached files to DST_DIR\n\
\x20  dump                   print canonical config\n\
\x20options:\n\
\x20      --conf=FILE        config file (default /etc/apt/apt-cacher.conf)\n\
\x20      --offline          force offline mode (cache reads only)\n\
\x20  -h, --help             this help\n";

const DEFAULT_CONF: &str = "/etc/apt/apt-cacher.conf";

fn main() -> ExitCode {
    let mut conf_file = PathBuf::from(DEFAULT_CONF);
    let mut force_offline = false;
    let mut positional: Vec<String> = Vec::new();

    for arg in env::args().skip(1) {
        if arg == "-h" || arg == "--help" {
            print!("{USAGE}");
            return ExitCode::SUCCESS;
        } else if let Some(v) = arg.strip_prefix("--conf=") {
            conf_file = PathBuf::from(v);
        } else if arg == "--offline" {
            force_offline = true;
        } else if arg.starts_with('-') {
            eprintln!("apt-cacher: unknown option {arg}");
            eprint!("{USAGE}");
            return ExitCode::from(2);
        } else {
            positional.push(arg);
        }
    }

    let Some(cmd) = positional.first().map(|s| s.as_str()) else {
        eprint!("{USAGE}");
        return ExitCode::from(2);
    };
    let rest = &positional[1..];

    let text = match fs::read_to_string(&conf_file) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("apt-cacher: {}: {e}", conf_file.display());
            return ExitCode::FAILURE;
        }
    };
    let conf = match AptCacherConf::parse(&text) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("apt-cacher: {e}");
            return ExitCode::FAILURE;
        }
    };

    match cmd {
        "check" => {
            println!("config: {}", conf_file.display());
            println!("keys: {}", conf.values.len());
            if let Some(d) = conf.get_str("cache_dir") {
                println!("cache_dir: {d}");
            }
            if let Some(b) = conf.get("bind_address") {
                println!("bind_address: {b}");
            }
            println!("allowed_hosts: {}", conf.get_list("allowed_hosts").len());
            ExitCode::SUCCESS
        }
        "get" => {
            let Some(k) = rest.first() else {
                eprintln!("apt-cacher: get requires a key");
                return ExitCode::from(2);
            };
            match conf.get_str(k) {
                Some(v) => {
                    println!("{v}");
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("apt-cacher: no such key {k:?}");
                    ExitCode::FAILURE
                }
            }
        }
        "list" => {
            let Some(k) = rest.first() else {
                eprintln!("apt-cacher: list requires a key");
                return ExitCode::from(2);
            };
            for item in conf.get_list(k) {
                println!("{item}");
            }
            ExitCode::SUCCESS
        }
        "acl" => {
            let Some(host) = rest.first() else {
                eprintln!("apt-cacher: acl requires a host");
                return ExitCode::from(2);
            };
            let port = rest.get(1).and_then(|p| p.parse::<u16>().ok());
            let patterns = conf.get_list("allowed_hosts");
            if patterns.is_empty() {
                println!("allowed (no ACL configured)");
                return ExitCode::SUCCESS;
            }
            if acl_match(&patterns, host, port) {
                println!("allowed");
                ExitCode::SUCCESS
            } else {
                println!("denied");
                ExitCode::FAILURE
            }
        }
        "remap" => {
            let Some(p) = rest.first() else {
                eprintln!("apt-cacher: remap requires a path");
                return ExitCode::from(2);
            };
            match remap_path(&conf, p) {
                Some(r) => {
                    println!("{r}");
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("apt-cacher: remap_base not configured");
                    ExitCode::FAILURE
                }
            }
        }
        "cache-get" => {
            let Some(rel) = rest.first() else {
                eprintln!("apt-cacher: cache-get requires a relative path");
                return ExitCode::from(2);
            };
            let cache_dir = PathBuf::from(
                conf.get_str("cache_dir")
                    .unwrap_or_else(|| DEFAULT_CACHE_DIR.to_string()),
            );
            let offline = force_offline || conf.get_bool("offline_mode", false);
            let store = CacheStore::new(cache_dir, offline);
            match store.lookup(rel) {
                Ok(Some(bytes)) => {
                    println!("hit: {} ({} bytes)", rel, bytes.len());
                    ExitCode::SUCCESS
                }
                Ok(None) => {
                    eprintln!("miss: {rel}");
                    ExitCode::FAILURE
                }
                Err(e) => {
                    eprintln!("apt-cacher: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "import" => {
            let Some(src) = rest.first() else {
                eprintln!("apt-cacher: import requires a source directory");
                return ExitCode::from(2);
            };
            let cache_dir = PathBuf::from(
                conf.get_str("cache_dir")
                    .unwrap_or_else(|| DEFAULT_CACHE_DIR.to_string()),
            );
            let offline = force_offline || conf.get_bool("offline_mode", false);
            let store = CacheStore::new(cache_dir, offline);
            match store.import_dir(PathBuf::from(src).as_path()) {
                Ok(n) => {
                    println!("imported {n} file(s)");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("apt-cacher: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "export" => {
            let Some(dst) = rest.first() else {
                eprintln!("apt-cacher: export requires a destination directory");
                return ExitCode::from(2);
            };
            let cache_dir = PathBuf::from(
                conf.get_str("cache_dir")
                    .unwrap_or_else(|| DEFAULT_CACHE_DIR.to_string()),
            );
            let offline = force_offline || conf.get_bool("offline_mode", false);
            let store = CacheStore::new(cache_dir, offline);
            match store.export_dir(PathBuf::from(dst).as_path()) {
                Ok(n) => {
                    println!("exported {n} file(s)");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("apt-cacher: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "dump" => {
            print!("{}", conf.render());
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("apt-cacher: unknown command {cmd:?}");
            eprint!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
