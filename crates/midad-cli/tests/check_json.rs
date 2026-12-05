//! `midad check --json`: one object, a stable shape, and a field that does not
//! apply is `null` rather than absent. This is the form an editor, a linter or a
//! model reads, so the shape is a promise.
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

fn write(tag: &str, body: &str) -> String {
    let dir = std::env::temp_dir().join(format!("midad-check-json-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let f = dir.join("app.md");
    std::fs::write(&f, body).expect("write");
    f.to_str().expect("utf-8 path").to_string()
}

const FIELDS: [&str; 11] = [
    "code", "severity", "message", "file", "line", "column", "end_line", "end_column", "expected", "actual", "fix",
];

#[test]
fn json_reports_a_code_a_position_and_the_two_sides() {
    let f = write("bad", "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nlet x: wat = 1;\nprint(\"x\");\n```\n");
    let (code, out, err) = run(&["check", &f, "--json"]);
    assert_eq!(code, 1, "stderr: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("stdout is one JSON object");
    assert_eq!(v["ok"], serde_json::json!(false));
    assert_eq!(v["command"], serde_json::json!("check"));
    assert_eq!(v["summary"]["errors"], serde_json::json!(1));
    let d = &v["diagnostics"][0];
    assert_eq!(d["code"], serde_json::json!("E0121"));
    assert_eq!(d["severity"], serde_json::json!("error"));
    assert_eq!(d["actual"], serde_json::json!("wat"));
    assert_eq!(d["file"], serde_json::json!(f));
    assert_eq!(d["line"], serde_json::json!(6));
    assert!(d["fix"].is_string(), "fix: {}", d["fix"]);
    for field in FIELDS {
        assert!(d.get(field).is_some(), "missing field {field}");
    }
}

#[test]
fn json_says_ok_for_a_clean_program() {
    let f = write("good", "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nlet x = 1;\nprint(x);\n```\n");
    let (code, out, err) = run(&["check", &f, "--json"]);
    assert_eq!(code, 0, "stderr: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("stdout is one JSON object");
    assert_eq!(v["ok"], serde_json::json!(true));
    assert_eq!(v["diagnostics"], serde_json::json!([]));
    assert_eq!(v["summary"]["errors"], serde_json::json!(0));
}

#[test]
fn a_permission_error_says_what_is_granted_and_what_is_needed() {
    let f = write(
        "perm",
        "---\nmidad: \"0.1\"\nmodule: app\npermissions:\n  db: [\"other.db\"]\n---\n```exec\nlet c = db.open(\"app.db\");\nprint(1);\n```\n",
    );
    let (code, out, err) = run(&["check", &f, "--json"]);
    assert_eq!(code, 1, "stderr: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("json");
    let d = v["diagnostics"]
        .as_array()
        .expect("a list")
        .iter()
        .find(|d| d["code"] == "E0300")
        .expect("an E0300 for the ungranted path");
    assert_eq!(d["actual"], serde_json::json!("app.db"));
    assert_eq!(d["expected"], serde_json::json!("db: [\"other.db\"]"));
}
