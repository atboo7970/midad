#![allow(clippy::expect_used)]
//! `upload` and `fs.write` must agree about what a grant covers.
//!
//! The two take their target in different positions, `upload(part, path)` and
//! `fs.write(path, contents)`, and that is the only way they differ: the check
//! itself is the same function. This holds the pair to the same answers for a
//! literal path, a computed path, a directory grant and the wildcard, so a
//! change to one cannot quietly leave the other behind. The first version of
//! `upload` read the handle as the target, and every literal path looked
//! computed to it.
use std::process::Command;

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_midad")
}

/// Whether `midad check` accepts this program, and what it said if not.
fn check(tag: &str, grant: &str, call: &str) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("midad-grant-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("public")).expect("temp dir");
    let source = format!(
        "---\nmidad: \"0.1\"\nmodule: app\npermissions:\n  fs_write: [{grant}]\n---\n\n```fn\nfunction go(): bool {{\n  return {call};\n}}\n```\n\n```exec\nprint(str(go()));\n```\n"
    );
    let path = dir.join("app.md");
    std::fs::write(&path, source).expect("write program");
    let out = Command::new(bin()).arg("check").arg(&path).output().expect("run midad check");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    (out.status.success(), text)
}

#[test]
fn upload_and_fs_write_agree_on_every_grant_shape() {
    let literal_upload = r#"upload(1, "/tmp/midad-literal.bin")"#;
    let literal_write = r#"is_ok(write_file("/tmp/midad-literal.bin", "x"))"#;
    let computed_upload = r#"upload(1, "/tmp/" + "midad-computed.bin")"#;
    let computed_write = r#"is_ok(write_file("/tmp/" + "midad-computed.bin", "x"))"#;

    // A literal path that the grant names exactly: both accept.
    for (tag, call) in [("lit-upload", literal_upload), ("lit-write", literal_write)] {
        let (ok, text) = check(tag, "\"/tmp/midad-literal.bin\"", call);
        assert!(ok, "{tag}: an exactly granted literal path was refused: {text}");
    }

    // A literal path the grant does not name: both refuse, and both name the grant.
    for (tag, call) in [("lit-upload-no", literal_upload), ("lit-write-no", literal_write)] {
        let (ok, text) = check(tag, "\"/tmp/somewhere-else.bin\"", call);
        assert!(!ok, "{tag}: an ungranted literal path was accepted");
        assert!(text.contains("fs_write"), "{tag}: the refusal must name fs_write: {text}");
    }

    // A computed path with no directory grant and no wildcard: both refuse.
    for (tag, call) in [("cmp-upload", computed_upload), ("cmp-write", computed_write)] {
        let (ok, text) = check(tag, "\"/tmp/midad-literal.bin\"", call);
        assert!(!ok, "{tag}: a computed path was accepted without a directory grant: {text}");
    }

    // A computed path with a directory grant: both accept.
    for (tag, call) in [("dir-upload", computed_upload), ("dir-write", computed_write)] {
        let (ok, text) = check(tag, "\"/tmp/\"", call);
        assert!(ok, "{tag}: a directory grant did not cover a computed path: {text}");
    }

    // A computed path with the wildcard: both accept.
    for (tag, call) in [("wild-upload", computed_upload), ("wild-write", computed_write)] {
        let (ok, text) = check(tag, "\"*\"", call);
        assert!(ok, "{tag}: the wildcard did not cover a computed path: {text}");
    }
}
