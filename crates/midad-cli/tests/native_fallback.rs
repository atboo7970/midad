//! The `--native-all` note when the C backend refuses a program.
//!
//! The build used to say "using the Cranelift backend" before trying it, so a
//! program that neither backend covers was told it was falling back and then
//! failed with "unsupported in native subset". The note follows the attempt
//! now: it is written after Cranelift has an answer, and when the answer is a
//! refusal the build says so instead of describing a path that does not exist.
#![allow(clippy::expect_used)]

use std::process::Command;

fn cc_ok() -> bool {
    Command::new("cc")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Build `body` with `--native-all`, answering the exit code and everything the
/// command printed, stdout and stderr together.
fn build(tag: &str, body: &str) -> (i32, String) {
    let dir = std::env::temp_dir().join(format!("midad-native-fallback-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let f = dir.join("app.md");
    std::fs::write(&f, body).expect("write");
    let out = dir.join("app.bin");
    let res = Command::new(env!("CARGO_BIN_EXE_midad"))
        .args([
            "build",
            f.to_str().expect("path"),
            "--native-all",
            "-o",
            out.to_str().expect("path"),
        ])
        .output()
        .expect("run midad");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&res.stdout),
        String::from_utf8_lossy(&res.stderr)
    );
    (res.status.code().unwrap_or(-1), text)
}

#[test]
fn a_refused_fallback_is_not_announced_before_it_is_tried() {
    if !cc_ok() {
        return;
    }
    // `sort` is refused by the C backend and by Cranelift, so there is no
    // native build for this program at all.
    let (code, text) = build(
        "sort",
        "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nlet xs = [3, 1, 2];\nsort(xs);\nprint(str(xs));\n```\n",
    );
    assert_eq!(
        code, 1,
        "the build must fail when neither backend covers the program: {text}"
    );
    assert!(
        !text.contains("using the Cranelift backend"),
        "the build promised a fallback it did not get: {text}"
    );
    assert!(
        text.contains("C backend"),
        "the message must name the C backend's refusal: {text}"
    );
    assert!(
        text.contains("Cranelift"),
        "the message must name the Cranelift refusal: {text}"
    );
}

#[test]
fn a_fallback_that_builds_says_so_after_it_builds() {
    if !cc_ok() {
        return;
    }
    // `upper` is refused by the C backend by name and built by Cranelift, which
    // is the documented fallback.
    let (code, text) = build(
        "upper",
        "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nprint(upper(\"x\"));\n```\n",
    );
    assert_eq!(code, 0, "the fallback must build this program: {text}");
    assert!(
        text.contains("Cranelift"),
        "the message must say the fallback built it: {text}"
    );
}
