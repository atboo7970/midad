//! The builtin table has two halves: the match in `builtin()` says what a name
//! means, and `BUILTIN_NAMES` says which names exist. `midad spec --json` lists
//! `BUILTIN_NAMES`, so a name that exists in the checker but not in the list is
//! missing from the machine-readable spec, and a model reading the spec learns
//! that a real function is not a function.
//!
//! This reads the match out of the source and compares the two sets. It is the
//! same shape as `tests/codes.rs`: the table is what a person and a model read,
//! so it fails here rather than drifting.
#![allow(clippy::expect_used)]

use midad_core::check::{builtin, BUILTIN_NAMES};
use std::collections::BTreeSet;

fn check_rs() -> String {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/check.rs");
    std::fs::read_to_string(&p).expect("read check.rs")
}

/// The names on the left of each `=>` arm inside `pub fn builtin`.
fn arms_in_source(src: &str) -> BTreeSet<String> {
    let start = src.find("pub fn builtin(").expect("the builtin function");
    let rest = &src[start..];
    let end = rest.find("\n}").expect("the end of the function");
    let mut out = BTreeSet::new();
    for line in rest[..end].lines() {
        let Some((left, _)) = line.split_once("=>") else { continue };
        if left.contains('_') && !left.contains('"') {
            continue;
        }
        let mut rest = left;
        while let Some(open) = rest.find('"') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('"') else { break };
            out.insert(after[..close].to_string());
            rest = &after[close + 1..];
        }
    }
    out
}

#[test]
fn every_name_in_the_source_is_listed() {
    let listed: BTreeSet<String> = BUILTIN_NAMES.iter().map(|s| s.to_string()).collect();
    let in_source = arms_in_source(&check_rs());
    let missing: Vec<&String> = in_source.difference(&listed).collect();
    assert!(missing.is_empty(), "these builtins are in the match but not in BUILTIN_NAMES, so `midad spec` would omit them: {missing:?}");
}

#[test]
fn every_listed_name_is_a_builtin() {
    let mut absent = Vec::new();
    for name in BUILTIN_NAMES {
        if builtin(name).is_none() {
            absent.push(*name);
        }
    }
    assert!(absent.is_empty(), "BUILTIN_NAMES lists names the checker does not know: {absent:?}");
}

#[test]
fn the_list_is_not_empty_and_has_no_duplicates() {
    assert!(BUILTIN_NAMES.len() >= 60, "only {} names", BUILTIN_NAMES.len());
    let unique: BTreeSet<&&str> = BUILTIN_NAMES.iter().collect();
    assert_eq!(unique.len(), BUILTIN_NAMES.len(), "a name is listed twice");
}

/// Every builtin named in `BUILTIN_NAMES` has to be named in a test file, or
/// the claim "74 builtins, all exercised by a test" is a sentence in a report
/// that nothing checks. This walks the test corpus of every crate, drops
/// comments so a passing mention in prose cannot satisfy it, and fails on the
/// first name with no test behind it.
#[test]
fn every_builtin_is_named_in_a_test() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("the workspace root");
    let mut corpus = String::new();
    let mut files = 0usize;
    let crates = std::fs::read_dir(root.join("crates")).expect("crates/");
    for entry in crates {
        let dir = entry.expect("a crate").path().join("tests");
        let Ok(tests) = std::fs::read_dir(&dir) else { continue };
        for f in tests {
            let path = f.expect("a test file").path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            if path.file_name().and_then(|n| n.to_str()) == Some("builtins.rs") {
                // this file names the builtins it checks, so it cannot be the
                // evidence that they are exercised
                continue;
            }
            let src = std::fs::read_to_string(&path).expect("read a test file");
            for line in src.lines() {
                let code = match line.find("//") {
                    Some(at) => &line[..at],
                    None => line,
                };
                corpus.push_str(code);
                corpus.push('\n');
            }
            files += 1;
        }
    }
    assert!(files > 10, "the test corpus was not found: {files} files");
    let mut missing: Vec<&str> = Vec::new();
    for name in BUILTIN_NAMES {
        let mut found = false;
        let mut from = 0usize;
        while let Some(at) = corpus[from..].find(name) {
            let start = from + at;
            let end = start + name.len();
            let before_ok = start == 0
                || !corpus.as_bytes()[start - 1].is_ascii_alphanumeric()
                    && corpus.as_bytes()[start - 1] != b'_';
            let after_ok = end >= corpus.len()
                || !corpus.as_bytes()[end].is_ascii_alphanumeric()
                    && corpus.as_bytes()[end] != b'_';
            if before_ok && after_ok {
                found = true;
                break;
            }
            from = end;
        }
        if !found {
            missing.push(name);
        }
    }
    assert!(
        missing.is_empty(),
        "these builtins are in BUILTIN_NAMES but no test names them, so nothing would notice if they broke: {missing:?}"
    );
}
