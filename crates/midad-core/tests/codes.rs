//! Every diagnostic code the compiler can emit has a row in
//! `docs/DIAGNOSTICS.md`, and every row names a code the compiler emits. The
//! table is what a person and a model read instead of grepping the source, so it
//! fails here rather than drifting.
#![allow(clippy::expect_used)]

use std::collections::BTreeSet;
use std::path::Path;

/// A code is `E` or `W` followed by three or four digits: `E0230`, `W002`.
fn is_code(s: &str) -> bool {
    let b = s.as_bytes();
    (b.len() == 4 || b.len() == 5) && (b[0] == b'E' || b[0] == b'W') && b[1..].iter().all(u8::is_ascii_digit)
}

fn codes_in(dir: &Path, out: &mut BTreeSet<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            codes_in(&p, out);
            continue;
        }
        if p.extension().and_then(|x| x.to_str()) != Some("rs") {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&p) else { continue };
        let mut rest = text.as_str();
        while let Some(open) = rest.find('"') {
            let after = &rest[open + 1..];
            let Some(end) = after.find('"') else { break };
            let lit = &after[..end];
            if is_code(lit) {
                out.insert(lit.to_string());
            } else if let Some((head, _)) = lit.split_once([':', ' ']) {
                // `"W001: ... has no midad.toml"` names a code and its message in
                // one literal; the code still has to be in the table.
                if is_code(head) {
                    out.insert(head.to_string());
                }
            }
            rest = &after[end..];
        }
    }
}

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn every_emitted_code_is_documented() {
    let root = repo_root();
    let doc = std::fs::read_to_string(root.join("docs/DIAGNOSTICS.md")).expect("docs/DIAGNOSTICS.md");
    let mut found = BTreeSet::new();
    // The core crate emits most codes; the CLI emits the project warnings
    // (`W001`, `W003`) and its own runtime failure code, so scanning core alone
    // left those out of the table and out of this check.
    codes_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    codes_in(&root.join("crates/midad-cli/src"), &mut found);
    assert!(found.len() > 50, "the scan found only {} codes, so it is broken", found.len());
    let missing: Vec<&String> = found.iter().filter(|c| !doc.contains(&format!("`{c}`"))).collect();
    assert!(missing.is_empty(), "emitted but not in docs/DIAGNOSTICS.md: {missing:?}");
}

#[test]
fn every_documented_code_is_emitted() {
    let root = repo_root();
    let doc = std::fs::read_to_string(root.join("docs/DIAGNOSTICS.md")).expect("docs/DIAGNOSTICS.md");
    let mut found = BTreeSet::new();
    codes_in(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut found);
    codes_in(&root.join("crates/midad-cli/src"), &mut found);
    let mut stale: Vec<String> = Vec::new();
    for line in doc.lines() {
        let Some(row) = line.strip_prefix("| `") else { continue };
        let Some(end) = row.find('`') else { continue };
        let code = &row[..end];
        if is_code(code) && !found.contains(code) {
            stale.push(code.to_string());
        }
    }
    assert!(stale.is_empty(), "documented but no longer emitted: {stale:?}");
}
