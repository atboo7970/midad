#![allow(clippy::expect_used)]
//! #40: naming one file inside a project keeps that project's root.
//!
//! The root is the nearest directory at or above the file that holds
//! `midad.toml`, so `midad run tests/t.md` is not a project of its own.
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_midad")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("midad-root-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("dir");
    }
    std::fs::write(path, text).expect("write");
}

const LIB: &str = "---\nmidad: \"0.1\"\nmodule: f\n---\n\n```fn\nfunction twice(n: int): int {\n  return n * 2;\n}\n```\n";
const TEST_FILE: &str = "---\nmidad: \"0.1\"\nmodule: t\nimports:\n  - ../lib/f.md\n---\n\n```exec\nprint(str(f.twice(3)));\n```\n";
const MAIN: &str = "---\nmidad: \"0.1\"\nmodule: main\n---\n\n```exec\nprint(\"hi\");\n```\n";

#[test]
fn a_file_in_a_subdirectory_is_still_inside_its_project() {
    let d = tmp("inside");
    write(&d.join("midad.toml"), "[project]\nentry = \"main.md\"\n");
    write(&d.join("main.md"), MAIN);
    write(&d.join("lib/f.md"), LIB);
    write(&d.join("tests/t.md"), TEST_FILE);

    let out = Command::new(bin()).arg("check").arg(d.join("tests/t.md")).output().expect("run check");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("W002"), "an import inside the project was called outside it:\n{err}");
    assert!(out.status.success(), "check failed:\n{err}");

    let run = Command::new(bin()).arg("run").arg(d.join("tests/t.md")).output().expect("run");
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "6", "run output");
}

#[test]
fn an_import_that_really_climbs_out_still_warns() {
    // No `midad.toml` anywhere above it, so the file's own directory is the
    // project and `../shared/f.md` really is outside it.
    let d = tmp("outside");
    write(&d.join("app/a.md"), TEST_FILE);
    write(&d.join("lib/f.md"), LIB);

    let out = Command::new(bin()).arg("check").arg(d.join("app/a.md")).output().expect("run check");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("W002"), "expected W002 for an import above the project:\n{err}");
}
