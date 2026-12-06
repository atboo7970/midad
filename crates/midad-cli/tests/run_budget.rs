//! A program that is not a server stops when its budget runs out, and says so.
#![allow(clippy::expect_used)]
//!
//! The budget is two minutes, which a test cannot wait for, so the deadline is
//! set through `MIDAD_RUN_BUDGET_MS`. The step cap is checked the same way a
//! request's is: `while (i < 10) { i = i + 0; }` never finishes on its own.

use std::process::Command;

fn midad() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_midad"));
    c.env("MIDAD_RUN_BUDGET_MS", "300");
    c
}

fn write(dir: &std::path::Path, body: &str) -> std::path::PathBuf {
    let p = dir.join("loop.md");
    std::fs::write(&p, body).expect("write the program");
    p
}

#[test]
fn a_runaway_exec_block_stops_at_the_run_budget() {
    let dir = std::env::temp_dir().join(format!("midad-run-budget-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let p = write(
        &dir,
        "---\nmidad: \"0.1\"\nmodule: loop\n---\n```exec\nlet i = 0;\nwhile (i < 10) { i = i + 0; }\nprint(i);\n```\n",
    );
    let out = midad().args(["run", p.to_str().expect("path")]).output().expect("run midad");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "a runaway loop must not succeed: {stderr}");
    assert!(stderr.contains("time budget exhausted"), "the refusal names the budget: {stderr}");
    // The message has to say what to do about it, not only what happened.
    assert!(stderr.contains("--no-limit"), "the refusal names the way past it: {stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_limit_lets_the_same_program_keep_running() {
    let dir = std::env::temp_dir().join(format!("midad-run-nolimit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("scratch dir");
    let p = write(&dir, "---\nmidad: \"0.1\"\nmodule: ok\n---\n```exec\nprint(1 + 1);\n```\n");
    let out = midad().args(["run", "--no-limit", p.to_str().expect("path")]).output().expect("run midad");
    assert!(out.status.success(), "--no-limit must not break a program that finishes: {}", String::from_utf8_lossy(&out.stderr));
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "2");
    let _ = std::fs::remove_dir_all(&dir);
}
