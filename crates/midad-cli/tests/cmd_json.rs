//! `build --json` and `run --json`: every command answers in the same object
//! `check --json` already uses, so a caller reads one shape everywhere. In json
//! mode nothing goes to stderr as free text, and the program's own output
//! travels inside the object instead of streaming past it.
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
    let dir = std::env::temp_dir().join(format!("midad-cmd-json-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let f = dir.join("app.md");
    std::fs::write(&f, body).expect("write");
    f.to_str().expect("utf-8 path").to_string()
}

const TOP: [&str; 6] = ["ok", "command", "phase", "files", "diagnostics", "summary"];

#[test]
fn build_json_reports_a_check_failure_and_nothing_on_stderr() {
    let f = write("bad", "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nlet x: wat = 1;\nprint(\"x\");\n```\n");
    let (code, out, err) = run(&["build", &f, "--json", "-o", "/tmp/midad-cmd-json-never"]);
    assert_eq!(code, 1, "stderr: {err}");
    assert_eq!(err, "", "json mode must not print free text to stderr");
    let v: serde_json::Value = serde_json::from_str(&out).expect("stdout is one JSON object");
    for field in TOP {
        assert!(v.get(field).is_some(), "missing field {field}");
    }
    assert_eq!(v["ok"], serde_json::json!(false));
    assert_eq!(v["command"], serde_json::json!("build"));
    assert_eq!(v["phase"], serde_json::json!("check"));
    assert_eq!(v["summary"]["errors"], serde_json::json!(1));
    assert_eq!(v["diagnostics"][0]["code"], serde_json::json!("E0121"));
    assert_eq!(v["diagnostics"][0]["file"], serde_json::json!(f));
}

#[test]
fn build_json_reports_the_artifact_and_the_backend() {
    let f = write("good", "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nlet x = 1;\nprint(x);\n```\n");
    let out_path = format!("{f}.out");
    let (code, out, err) = run(&["build", &f, "--json", "-o", &out_path]);
    assert_eq!(code, 0, "stderr: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("stdout is one JSON object");
    assert_eq!(v["ok"], serde_json::json!(true));
    assert_eq!(v["phase"], serde_json::json!("done"));
    assert_eq!(v["out"], serde_json::json!(out_path));
    assert_eq!(v["backend"], serde_json::json!("bundle"));
    assert!(std::path::Path::new(&out_path).exists(), "the build wrote its artifact");
}

#[test]
fn run_json_carries_the_program_output_inside_the_object() {
    let f = write("run-ok", "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nprint(\"hello\");\n```\n");
    let (code, out, err) = run(&["run", &f, "--json"]);
    assert_eq!(code, 0, "stderr: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("stdout is one JSON object, program output included");
    assert_eq!(v["ok"], serde_json::json!(true));
    assert_eq!(v["phase"], serde_json::json!("execute"));
    assert_eq!(v["output"], serde_json::json!("hello\n"));
}

#[test]
fn run_json_reports_a_runtime_failure_with_its_code() {
    let f = write("run-rt", "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nprint(1 / 0);\n```\n");
    let (code, out, err) = run(&["run", &f, "--json"]);
    assert_eq!(code, 1, "stderr: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("stdout is one JSON object");
    assert_eq!(v["ok"], serde_json::json!(false));
    assert_eq!(v["phase"], serde_json::json!("execute"));
    let d = v["diagnostics"].as_array().expect("array").iter().find(|d| d["code"] == "R0001").expect("R0001 present");
    assert_eq!(d["severity"], serde_json::json!("error"));
    assert_eq!(d["line"], serde_json::json!(6));
}

#[test]
fn build_json_keeps_the_usage_exit_code() {
    let f = write("usage", "---\nmidad: \"0.1\"\nmodule: app\n---\n```exec\nprint(1);\n```\n");
    let (code, out, _err) = run(&["build", &f, "--json", "--native-all", "--backend", "wat", "-o", "/tmp/midad-cmd-json-usage"]);
    assert_eq!(code, 2, "a usage error keeps exit 2 in json mode");
    let v: serde_json::Value = serde_json::from_str(&out).expect("stdout is one JSON object");
    assert_eq!(v["ok"], serde_json::json!(false));
    assert_eq!(v["phase"], serde_json::json!("backend"));
    let msg = v["diagnostics"][0]["message"].as_str().expect("message");
    assert!(msg.contains("unknown --backend"), "message: {msg}");
    assert!(v["diagnostics"][0]["code"].is_null(), "a usage error has no language code");
}
