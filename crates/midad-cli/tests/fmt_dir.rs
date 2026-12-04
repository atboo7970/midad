#![allow(clippy::expect_used)]
//! `midad fmt .` formats a whole project, not one file at a time.
//!
//! A project is a directory of `.md` files, so the command takes the directory:
//! the entry file, its imports and whatever was vendored into `lib/` are all
//! formatted, and a file that is not part of the project (build output, a
//! dependency folder) is left alone.
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_midad")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("midad-fmtdir-{}-{}", std::process::id(), tag));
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

const ENTRY_UNFORMATTED: &str = "---\nmidad: \"0.1\"\nmodule: main\nimports: [\"lib/util.md\"]\n---\n\n```exec\nlet xs = [\n1,\n2,\n];\nprint(str(len(xs)));\n```\n";
const ENTRY_FORMATTED: &str = "---\nmidad: \"0.1\"\nmodule: main\nimports: [\"lib/util.md\"]\n---\n\n```exec\nlet xs = [\n  1,\n  2,\n];\nprint(str(len(xs)));\n```\n";
const LIB: &str = "---\nmidad: \"0.1\"\nmodule: util\n---\n\n```exec\nlet   n   =   2;\nprint(str(n));\n```\n";
const LIB_FORMATTED: &str = "---\nmidad: \"0.1\"\nmodule: util\n---\n\n```exec\nlet n = 2;\nprint(str(n));\n```\n";

fn project(tag: &str) -> PathBuf {
    let d = tmp(tag);
    write(&d.join("midad.toml"), "[project]\nentry = \"main.md\"\n");
    write(&d.join("main.md"), ENTRY_UNFORMATTED);
    write(&d.join("lib/util.md"), LIB);
    write(&d.join("target/scratch.md"), "---\nmidad: \"0.1\"\nmodule: s\n---\n\n```exec\nlet   x   =   1;\nprint(str(x));\n```\n");
    d
}

#[test]
fn a_directory_formats_every_markdown_file_in_the_project() {
    let d = project("all");
    let o = Command::new(bin()).arg("fmt").arg(&d).output().expect("run");
    assert!(o.status.success(), "stderr: {}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(std::fs::read_to_string(d.join("main.md")).expect("read"), ENTRY_FORMATTED);
    assert_eq!(std::fs::read_to_string(d.join("lib/util.md")).expect("read"), LIB_FORMATTED);
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.contains("2 of 2 file(s) formatted"), "summary says what it did: {out}");
}

#[test]
fn build_output_is_not_touched() {
    let d = project("target");
    Command::new(bin()).arg("fmt").arg(&d).output().expect("run");
    let scratch = std::fs::read_to_string(d.join("target/scratch.md")).expect("read");
    assert!(scratch.contains("let   x   =   1;"), "a file under target/ is not part of the project: {scratch}");
}

#[test]
fn running_it_twice_changes_nothing_the_second_time() {
    let d = project("twice");
    Command::new(bin()).arg("fmt").arg(&d).output().expect("first");
    let o = Command::new(bin()).arg("fmt").arg(&d).output().expect("second");
    assert!(o.status.success());
    assert!(String::from_utf8_lossy(&o.stdout).contains("0 of 2 file(s) formatted"));
}

#[test]
fn check_reports_a_project_that_would_change_and_exits_non_zero() {
    let d = project("check");
    let o = Command::new(bin()).arg("fmt").arg(&d).arg("--check").output().expect("run");
    assert_eq!(o.status.code(), Some(1), "a file that would change is a failure");
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("would reformat"), "{err}");
    assert_eq!(std::fs::read_to_string(d.join("main.md")).expect("read"), ENTRY_UNFORMATTED, "--check writes nothing");
}

#[test]
fn stdout_is_refused_for_a_directory() {
    let d = project("stdout");
    let o = Command::new(bin()).arg("fmt").arg(&d).arg("--stdout").output().expect("run");
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("one file"));
}
