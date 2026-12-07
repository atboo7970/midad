#![allow(clippy::expect_used)]
//! #46: a function of your own whose name is a builtin's shadows it, and the
//! error has to say so instead of blaming the argument.
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_midad")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("midad-shadow-{}-{}", std::process::id(), tag));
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

#[test]
fn a_shadowed_builtin_is_named_in_the_error() {
    let d = tmp("has");
    write(
        &d.join("lib/x.md"),
        "---\nmidad: \"0.1\"\nmodule: x\n---\n\n```fn\nfunction has(xs: list, w: string): boolean {\n  for a in xs {\n    if (a == w) {\n      return true;\n    }\n  }\n  return false;\n}\n```\n",
    );
    write(
        &d.join("main.md"),
        "---\nmidad: \"0.1\"\nmodule: main\nimports:\n  - ./lib/x.md\n---\n\n```exec\nlet m = {};\nput(m, \"a\", 1);\nprint(str(x.has(m, \"a\")));\n```\n",
    );
    let out = Command::new(bin()).arg("check").arg(d.join("main.md")).output().expect("run check");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "the call should not type-check:\n{err}");
    assert!(err.contains("shadows the builtin"), "the error should name the shadowing:\n{err}");
}
