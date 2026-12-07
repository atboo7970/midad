#![allow(clippy::expect_used)]
//! Started from two different directories, the same program reads the same
//! files. Before this, `fs_read: ["data/**"]` and `read_file("data/ok.txt")`
//! both resolved against the process working directory, so a launcher that
//! happened to start elsewhere silently changed which file the program read.
use std::process::Command;

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("midad-progdir-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

const PROGRAM: &str = r#"---
midad: "0.1"
module: m
permissions:
  fs_read: ["data/**"]
---

```exec
print(unwrap_or(read_file("data/ok.txt"), "NONE"));
```
"#;

#[test]
fn a_relative_grant_reads_the_program_directory_from_anywhere() {
    let proj = dir("proj");
    std::fs::create_dir_all(proj.join("data")).expect("mkdir");
    std::fs::write(proj.join("data/ok.txt"), "INSIDE_OK").expect("write");
    std::fs::write(proj.join("main.md"), PROGRAM).expect("write");

    let elsewhere = dir("elsewhere");
    std::fs::create_dir_all(elsewhere.join("data")).expect("mkdir");
    std::fs::write(elsewhere.join("data/ok.txt"), "OTHER_DIRECTORY_DATA").expect("write");

    let run = |cwd: &std::path::Path| {
        let out = Command::new(env!("CARGO_BIN_EXE_midad"))
            .arg("run")
            .arg(proj.join("main.md"))
            .current_dir(cwd)
            .output()
            .expect("run midad");
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        (out.status.success(), stdout, stderr)
    };

    let (ok, from_elsewhere, err) = run(&elsewhere);
    assert!(ok, "run failed: {err}");
    assert_eq!(from_elsewhere, "INSIDE_OK", "started in another directory it read {from_elsewhere:?}");

    let (ok, from_proj, err) = run(&proj);
    assert!(ok, "run failed: {err}");
    assert_eq!(from_proj, "INSIDE_OK");
}

/// The archive a native build links against, if this checkout has one.
///
/// A debug `cargo test` has no release archive, and a native build cannot link
/// without it: the tests below skip rather than fail on a machine that has not
/// built it, the way `four_paths` does.
fn runtime_archive() -> Option<std::path::PathBuf> {
    let target = match std::env::var("CARGO_TARGET_DIR") {
        Ok(dir) => std::path::PathBuf::from(dir),
        Err(_) => std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target"),
    };
    let archive = target.join("release/libmidad_rt.a");
    if archive.exists() {
        Some(archive)
    } else {
        None
    }
}

const NATIVE_PROGRAM: &str = r#"---
midad: "0.1"
module: m
permissions:
  fs_read: ["data/ok.txt"]
---

```fn
function go(): string {
  return unwrap_or(read_file("data/ok.txt"), "NONE");
}
```

```exec
print(go());
```
"#;

/// A compiled program follows the interpreter's rule for a relative grant and a
/// relative path: both mean a path in the program's own directory, so the
/// binary prints what the interpreter prints even when it is started somewhere
/// else. Before this a native build refused a relative grant outright, and the
/// two paths could not be compared at all.
#[test]
fn a_compiled_program_reads_its_own_directory_from_anywhere() {
    let Some(archive) = runtime_archive() else {
        eprintln!("skipping: no release runtime archive in this checkout");
        return;
    };
    let proj = dir("native-proj");
    std::fs::create_dir_all(proj.join("data")).expect("mkdir");
    std::fs::write(proj.join("data/ok.txt"), "INSIDE_OK").expect("write");
    std::fs::write(proj.join("main.md"), NATIVE_PROGRAM).expect("write");

    let elsewhere = dir("native-elsewhere");
    std::fs::create_dir_all(elsewhere.join("data")).expect("mkdir");
    std::fs::write(elsewhere.join("data/ok.txt"), "OTHER_DIRECTORY_DATA").expect("write");

    let interpreted = Command::new(env!("CARGO_BIN_EXE_midad"))
        .arg("run")
        .arg(proj.join("main.md"))
        .current_dir(&elsewhere)
        .output()
        .expect("run midad");
    let want = String::from_utf8_lossy(&interpreted.stdout).trim().to_string();
    assert_eq!(want, "INSIDE_OK", "the interpreter must read the program's directory");

    for backend in ["cranelift", "c"] {
        let out = elsewhere.join(format!("prog-{backend}"));
        let build = Command::new(env!("CARGO_BIN_EXE_midad"))
            .args(["build", "--native-all", "--backend", backend])
            .arg(proj.join("main.md"))
            .arg("-o")
            .arg(&out)
            .env("MADID_RT_A", &archive)
            .current_dir(&elsewhere)
            .output()
            .expect("build midad");
        let build_err = String::from_utf8_lossy(&build.stderr).trim().to_string();
        assert!(build.status.success(), "{backend}: a relative grant must build: {build_err}");
        let run = Command::new(&out)
            .current_dir(&elsewhere)
            .output()
            .expect("run the built program");
        let got = String::from_utf8_lossy(&run.stdout).trim().to_string();
        let run_err = String::from_utf8_lossy(&run.stderr).trim().to_string();
        assert!(run.status.success(), "{backend}: the compiled program failed: {run_err}");
        assert_eq!(got, want, "{backend}: the compiled program read {got:?}, not the program's own file");
    }
}

/// Anchoring a relative grant must not become traversal: a program that names
/// one file and reads another one above its directory is refused, and the
/// refusal happens before either path runs.
#[test]
fn a_relative_grant_does_not_reach_past_itself() {
    let proj = dir("native-escape");
    std::fs::create_dir_all(proj.join("data")).expect("mkdir");
    std::fs::write(proj.join("data/ok.txt"), "INSIDE_OK").expect("write");
    std::fs::write(proj.join("secret.txt"), "SECRET").expect("write");
    std::fs::write(
        proj.join("main.md"),
        NATIVE_PROGRAM.replace("read_file(\"data/ok.txt\")", "read_file(\"../secret.txt\")"),
    )
    .expect("write");

    let run = Command::new(env!("CARGO_BIN_EXE_midad"))
        .arg("run")
        .arg(proj.join("main.md"))
        .current_dir(&proj)
        .output()
        .expect("run midad");
    assert!(!run.status.success(), "the interpreter must refuse a read it was not granted");
    let err = String::from_utf8_lossy(&run.stderr).to_string();
    assert!(
        !String::from_utf8_lossy(&run.stdout).contains("SECRET"),
        "the interpreter printed the file it was not granted: {:?}",
        String::from_utf8_lossy(&run.stdout)
    );
    assert!(err.contains("fs_read"), "the refusal must name the missing grant: {err}");
}
