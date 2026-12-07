#![allow(clippy::expect_used)]
//! `midad run` prints the warnings `midad check` prints.
//!
//! A warning that changes what code runs cannot be the one thing the run command
//! leaves out: an import that climbs out of the project (W002) means the reviewer
//! reading the project never sees the file that executes.
use std::process::Command;

fn scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("midad-runwarn-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("proj")).expect("mkdir");
    std::fs::create_dir_all(d.join("outside")).expect("mkdir");
    std::fs::write(d.join("outside/mod.md"), "---\nmidad: \"0.1\"\nmodule: mod\n---\n").expect("write");
    std::fs::write(
        d.join("proj/main.md"),
        "---\nmidad: \"0.1\"\nmodule: main\nimports:\n  - \"../outside/mod.md\"\n---\n```exec\nprint(\"ok\");\n```\n",
    )
    .expect("write");
    d
}

#[test]
fn run_prints_the_outside_import_warning() {
    let d = scratch("outside");
    let out = Command::new(env!("CARGO_BIN_EXE_midad"))
        .arg("run")
        .arg("main.md")
        .current_dir(d.join("proj"))
        .output()
        .expect("spawn midad");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "run failed: {stderr}");
    assert_eq!(stdout.trim(), "ok", "the program should still run");
    assert!(
        stderr.contains("W002"),
        "run did not print the outside-import warning: {stderr:?}"
    );
}
