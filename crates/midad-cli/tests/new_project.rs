//! `midad new` then `midad check .` through the real binary: the project the
//! tool writes is a project the tool accepts. The core layout test calls
//! `project::lint` directly, which is not the path a person runs, and the two
//! had drifted (E0403 on `midad new`'s own `routes/health.md`).
#![allow(clippy::expect_used)]

use std::process::Command;

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_midad")).args(args).output().expect("run midad");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).to_string(),
        String::from_utf8_lossy(&out.stderr).to_string(),
    )
}

#[test]
fn a_fresh_project_passes_check_through_the_binary() {
    let dir = std::env::temp_dir().join(format!("midad-new-project-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let target = dir.join("app");
    let target_s = target.to_str().expect("utf-8 path").to_string();
    let (code, out, err) = run(&["new", &target_s]);
    assert_eq!(code, 0, "midad new failed: {err}");
    assert!(out.contains("main.md"), "new did not describe what it wrote: {out}");

    let (code, out, err) = run(&["check", &target_s]);
    assert_eq!(code, 0, "midad check refuses the project midad new wrote.\nstdout: {out}\nstderr: {err}");
    assert!(out.contains("ok"), "check did not say ok: {out}");
    let _ = std::fs::remove_dir_all(&dir);
}
