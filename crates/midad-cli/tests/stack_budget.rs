//! A recursive program stops with a diagnostic instead of aborting the process.
//!
//! The interpreter recurses on the thread's stack. The depth limit used to be
//! 10,000 against a stack that holds a few hundred debug frames, so the limit
//! could never fire: `midad run` died with "has overflowed its stack" and exit
//! 134, and one request took the whole server with it. The limit is now what the
//! stack holds, and the stack is sized from the same number.
#![allow(clippy::expect_used)]

use std::process::Command;

/// A function that calls itself until the depth limit stops it.
const RECURSIVE: &str = r#"---
midad: "0.1"
module: rec
---

```fn
function f(n: number): number {
  return f(n + 1);
}
```

```exec
print(f(1));
```
"#;

fn write_program(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, RECURSIVE).expect("write the program");
    path
}

#[test]
fn recursion_stops_with_a_depth_diagnostic() {
    let path = write_program("midad_stack_budget_default.md");
    let out = Command::new(env!("CARGO_BIN_EXE_midad")).arg("run").arg(&path).output().expect("run midad");
    let stderr = String::from_utf8_lossy(&out.stderr);
    let code = out.status.code();
    assert_ne!(code, Some(134), "the process aborted instead of stopping: {stderr}");
    assert_eq!(code, Some(1), "expected the ordinary error exit: {stderr}");
    assert!(stderr.contains("call depth limit"), "the refusal has to name the limit: {stderr}");
    assert!(stderr.contains("MIDAD_MAX_DEPTH"), "the refusal has to say how to raise it: {stderr}");
}

#[test]
fn the_depth_limit_is_the_number_the_run_names() {
    let path = write_program("midad_stack_budget_raised.md");
    let out = Command::new(env!("CARGO_BIN_EXE_midad"))
        .arg("run")
        .arg(&path)
        .env("MIDAD_MAX_DEPTH", "64")
        .output()
        .expect("run midad");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_ne!(out.status.code(), Some(134), "the process aborted instead of stopping: {stderr}");
    assert!(stderr.contains("call depth limit (64)"), "the limit has to be the one asked for: {stderr}");
}

/// The compiled program counts its own frames: a recursive function in a C
/// binary stops with the same diagnostic instead of overflowing the stack.
#[test]
fn a_compiled_program_counts_its_frames() {
    let src = write_program("midad_stack_budget_native.md");
    let exe = std::env::temp_dir().join("midad_stack_budget_native.bin");
    let build = Command::new(env!("CARGO_BIN_EXE_midad"))
        .arg("build")
        .arg(&src)
        .arg("--native-all")
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("run midad build");
    if !build.status.success() {
        eprintln!("skipping: midad build refused: {}", String::from_utf8_lossy(&build.stderr));
        return;
    }
    let out = Command::new(&exe).env("MIDAD_MAX_DEPTH", "64").output().expect("run the compiled program");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_ne!(out.status.code(), Some(139), "the compiled program segfaulted: {stderr}");
    assert_eq!(out.status.code(), Some(1), "expected the runtime error exit: {stderr}");
    assert!(stderr.contains("call depth limit (64)"), "the compiled refusal has to name the limit: {stderr}");
}

/// Cranelift counts the same way: a recursive function compiled there stops
/// with the diagnostic instead of overflowing the stack.
#[test]
fn a_cranelift_program_counts_its_frames() {
    let src = write_program("midad_stack_budget_cranelift.md");
    let exe = std::env::temp_dir().join("midad_stack_budget_cranelift.bin");
    let mut build = Command::new(env!("CARGO_BIN_EXE_midad"));
    build.arg("build").arg(&src).arg("--native-all").arg("--backend").arg("cranelift").arg("-o").arg(&exe);
    // The runtime archive the Cranelift executable links is the release build of
    // midad-rt; name it when it is where a workspace build puts it, so the test
    // does not depend on the directory it runs from.
    let rt = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/release/libmidad_rt.a");
    if rt.exists() {
        build.env("MIDAD_RT_A", &rt);
    }
    let built = build.output().expect("run midad build");
    if !built.status.success() {
        eprintln!("skipping: the Cranelift build refused: {}", String::from_utf8_lossy(&built.stderr));
        return;
    }
    let out = Command::new(&exe).env("MIDAD_MAX_DEPTH", "64").output().expect("run the compiled program");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_ne!(out.status.code(), Some(139), "the Cranelift program segfaulted: {stderr}");
    assert_eq!(out.status.code(), Some(1), "expected the runtime error exit: {stderr}");
    assert!(stderr.contains("call depth limit (64)"), "the Cranelift refusal has to name the limit: {stderr}");
}
