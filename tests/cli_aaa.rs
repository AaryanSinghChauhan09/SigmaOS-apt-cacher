// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_apt-cacher")
}

fn fresh_temp_dir(label: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sigmaos-aptcacher-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("create temp dir");
    d
}

#[test]
fn help_prints_usage_and_exits_zero_aaa() {
    // Arrange
    let mut cmd = Command::new(bin_path());
    cmd.arg("--help");

    // Act
    let out = cmd.output().expect("spawn apt-cacher");

    // Assert
    assert!(out.status.success());
    assert!(String::from_utf8_lossy(&out.stdout).contains("usage: apt-cacher"));
}

#[test]
fn import_cache_get_and_export_roundtrip_aaa() {
    // Arrange
    let d = fresh_temp_dir("roundtrip");
    let cache = d.join("cache");
    let src = d.join("src");
    let export = d.join("export");
    fs::create_dir_all(src.join("pool/main")).unwrap();
    fs::write(src.join("pool/main/foo_1_amd64.deb"), b"deb-bytes").unwrap();
    fs::write(src.join("ignored.txt"), b"nope").unwrap();
    let conf = d.join("apt-cacher.conf");
    fs::write(
        &conf,
        format!("cache_dir = \"{}\"\noffline_mode = true\n", cache.display()),
    )
    .unwrap();

    // Act
    let imp = Command::new(bin_path())
        .args([
            format!("--conf={}", conf.display()),
            "import".into(),
            src.display().to_string(),
        ])
        .output()
        .unwrap();
    let hit = Command::new(bin_path())
        .args([
            format!("--conf={}", conf.display()),
            "--offline".into(),
            "cache-get".into(),
            "pool/main/foo_1_amd64.deb".into(),
        ])
        .output()
        .unwrap();
    let exp = Command::new(bin_path())
        .args([
            format!("--conf={}", conf.display()),
            "export".into(),
            export.display().to_string(),
        ])
        .output()
        .unwrap();

    // Assert
    assert!(imp.status.success());
    assert!(String::from_utf8_lossy(&imp.stdout).contains("imported 1 file(s)"));
    assert!(hit.status.success());
    assert!(
        String::from_utf8_lossy(&hit.stdout).contains("hit: pool/main/foo_1_amd64.deb (9 bytes)")
    );
    assert!(exp.status.success());
    assert!(export.join("pool/main/foo_1_amd64.deb").is_file());
    assert!(!export.join("ignored.txt").exists());
    let _ = fs::remove_dir_all(&d);
}

#[test]
fn cache_get_traversal_fails_on_purpose_aaa() {
    // Arrange
    let d = fresh_temp_dir("traversal");
    let conf = d.join("apt-cacher.conf");
    fs::write(
        &conf,
        format!("cache_dir = \"{}\"\n", d.join("c").display()),
    )
    .unwrap();

    // Act
    let out = Command::new(bin_path())
        .args([
            format!("--conf={}", conf.display()),
            "cache-get".into(),
            "../../etc/passwd".into(),
        ])
        .output()
        .unwrap();

    // Assert
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("unsafe cache path"));
    let _ = fs::remove_dir_all(&d);
}
