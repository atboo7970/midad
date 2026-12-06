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
