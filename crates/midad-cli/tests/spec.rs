//! `midad spec --json`: the language in one object, from the checker's own
//! tables. A model that reads it should not have to read the prose.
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
fn the_spec_lists_every_builtin_with_its_types() {
    let (code, out, err) = run(&["spec", "--json"]);
    assert_eq!(code, 0, "stderr: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("one JSON object");
    assert_eq!(v["language"], serde_json::json!("midad"));
    let builtins = v["builtins"].as_array().expect("builtins array");
    assert!(builtins.len() >= 60, "only {} builtins", builtins.len());
    for b in builtins {
        assert!(b["name"].is_string(), "a builtin without a name: {b}");
        assert!(b["params"].is_array(), "{} has no params", b["name"]);
        assert!(b["returns"].is_string(), "{} has no return type", b["name"]);
    }
    // A name the VM's dispatch list does not carry: if the spec were built from
    // that list instead of the checker table, this would be missing.
    assert!(builtins.iter().any(|b| b["name"] == serde_json::json!("fs.read")), "fs.read must be in the spec");
    let idiv = builtins.iter().find(|b| b["name"] == serde_json::json!("idiv")).expect("idiv");
    assert_eq!(idiv["returns"], serde_json::json!("number"));
}

#[test]
fn the_spec_says_the_traps_out_loud() {
    let (_code, out, _err) = run(&["spec", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).expect("one JSON object");
    let ops = v["operators"].as_array().expect("operators");
    let div = ops.iter().find(|o| o["op"] == serde_json::json!("/")).expect("/ is described");
    assert_eq!(div["result"], serde_json::json!("float"));
    assert!(div["note"].as_str().is_some_and(|n| n.contains("idiv")), "the / note must point at idiv: {}", div["note"]);
    assert!(ops.iter().any(|o| o["note"].as_str().is_some_and(|n| n.contains("comment"))), "`//` must say it is a comment");
    assert_eq!(v["layout"]["handlers"], serde_json::json!("routes/"));
    assert_eq!(v["layout"]["code"], serde_json::json!("lib/"));
    assert!(v["diagnostics"].as_u64().is_some_and(|n| n >= 90), "diagnostics: {}", v["diagnostics"]);
    assert!(v["types"].as_array().is_some_and(|t| t.iter().any(|x| x == "number")), "types: {}", v["types"]);
}

#[test]
fn the_text_form_prints_the_same_language() {
    let (code, out, err) = run(&["spec"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("builtins ("), "out: {out}");
    assert!(out.contains("idiv"), "out: {out}");
    assert!(out.contains("routes/"), "out: {out}");
}

#[test]
fn the_spec_prints_the_tool_version_and_the_language_version_apart() {
    // `midad spec` used to print 0.1 in both places, while `midad --version`
    // said 0.2.0. They are two different numbers: the binary, and the `midad:`
    // key a program's frontmatter carries.
    let (_code, out, _err) = run(&["spec", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).expect("one JSON object");
    assert_eq!(v["version"], serde_json::json!(env!("CARGO_PKG_VERSION")));
    assert_eq!(v["language_version"], serde_json::json!("0.1"));
    let (_code, text, _err) = run(&["spec"]);
    assert!(text.starts_with(&format!("midad {}", env!("CARGO_PKG_VERSION"))), "the text header names the binary: {text:.60}");
}

#[test]
fn the_spec_marks_every_builtin_that_changes_its_first_argument() {
    let (_code, out, _err) = run(&["spec", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).expect("one JSON object");
    let b = v["builtins"].as_array().expect("builtins");
    for name in ["push", "set_at", "remove_at", "sort"] {
        let e = b.iter().find(|x| x["name"] == serde_json::json!(name)).expect("the builtin is in the spec");
        assert_eq!(e["mutates"], serde_json::json!(true), "{name} changes the value it is given");
    }
    // `put` and `del` are not in that list since 2026-12-08: a map value is
    // copied on put and on del, so they answer a new map and leave the one they
    // were given alone. The spec and the interpreter used to disagree here.
    for name in ["put", "del"] {
        let e = b.iter().find(|x| x["name"] == serde_json::json!(name)).expect("the builtin is in the spec");
        assert_eq!(e["mutates"], serde_json::json!(false), "{name} copies the map and answers it");
    }
    // `respond` carries the third argument the runtime accepts, so a reader of
    // the spec sees the shape the language actually has.
    let r = b.iter().find(|x| x["name"] == serde_json::json!("respond")).expect("respond");
    assert_eq!(r["params"].as_array().expect("params").len(), 3);
}
