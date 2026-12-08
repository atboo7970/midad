//! `midad explain CODE`: one refusal, what it means, and the fix. The answer
//! comes from the same table `docs/DIAGNOSTICS.md` holds, so a model can ask
//! about a code without reading a document, and the two cannot drift.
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
fn explain_gives_the_message_and_the_fix() {
    let (code, out, err) = run(&["explain", "E0402"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("E0402 (error)"), "out: {out}");
    assert!(out.contains("fix:"), "out: {out}");
    assert!(out.contains("routes/"), "the fix must say where the file belongs: {out}");
}

/// #75: `let _ = ...` is the deliberate-discard escape hatch, and it was
/// documented nowhere. The explain page is where a person meets E0244, so the
/// fix has to name it there.
#[test]
fn explain_e0244_names_the_deliberate_discard() {
    let (code, out, err) = run(&["explain", "E0244"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("let _ ="), "the fix must name `let _ = ...`: {out}");
}

#[test]
fn explain_is_case_insensitive_and_speaks_json() {
    let (code, out, err) = run(&["explain", "e0230", "--json"]);
    assert_eq!(code, 0, "stderr: {err}");
    let v: serde_json::Value = serde_json::from_str(&out).expect("one JSON object");
    assert_eq!(v["code"], serde_json::json!("E0230"));
    assert_eq!(v["severity"], serde_json::json!("error"));
    assert!(v["fix"].as_str().is_some_and(|f| !f.is_empty()), "fix: {}", v["fix"]);
}

/// #74: the fix for E0230 said "write the literal with a decimal point", which
/// is only right when the mismatch is a literal. A variable on one side needs a
/// conversion, and the fix has to name it.
#[test]
fn explain_e0230_covers_a_variable_and_not_only_a_literal() {
    let (code, out, err) = run(&["explain", "E0230"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("1.0"), "the literal case must stay: {out}");
    assert!(out.contains("float("), "a variable needs a conversion: {out}");
}

/// #73: two different errors carry E0243 - a pattern that does not match the
/// value after `if let`, and a call with the wrong number of arguments - and the
/// fix described only the first.
#[test]
fn explain_e0243_covers_both_errors_that_carry_it() {
    let (code, out, err) = run(&["explain", "E0243"]);
    assert_eq!(code, 0, "stderr: {err}");
    assert!(out.contains("if let"), "the pattern case must stay: {out}");
    assert!(out.contains("number of arguments"), "the arity case must be named: {out}");
}

#[test]
fn an_unknown_code_is_a_usage_error() {
    let (code, _out, err) = run(&["explain", "NOPE"]);
    assert_eq!(code, 2);
    assert!(err.contains("no diagnostic code"), "stderr: {err}");
    assert!(err.contains("lists all"), "the message must say how to see them: {err}");
}

#[test]
fn no_code_lists_the_whole_table() {
    let (code, out, err) = run(&["explain"]);
    assert_eq!(code, 0, "stderr: {err}");
    let lines: Vec<&str> = out.lines().collect();
    assert!(lines.len() >= 90, "expected the whole table, got {} lines", lines.len());
    assert!(lines[0].starts_with("E0001"), "first line: {}", lines[0]);
    assert!(out.contains("E0402"), "the new codes are in the table");
}
