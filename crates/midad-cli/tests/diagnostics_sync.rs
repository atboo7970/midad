//! `midad explain` answers from a copy of `docs/DIAGNOSTICS.md` that travels
//! inside the crate: a published package can only embed files it carries, and
//! the document lives above the package root. This keeps the two identical, so
//! edit the document and copy it over `src/diagnostics.md`.

use std::path::PathBuf;

/// The repository root, two levels above this crate.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn embedded_table_matches_the_document() {
    let path = repo_root().join("docs/DIAGNOSTICS.md");
    let Ok(document) = std::fs::read_to_string(&path) else {
        // A packaged crate carries no `docs/`: the copy is all there is.
        return;
    };
    let embedded = include_str!("../src/diagnostics.md");
    assert!(
        embedded == document,
        "crates/midad-cli/src/diagnostics.md has drifted from docs/DIAGNOSTICS.md; \
         the document is the source, so copy it over the embedded file"
    );
}

/// Rows of the table: `| code | severity | message | fix |`.
fn table_rows(document: &str) -> Vec<(String, String, String)> {
    document
        .lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("| `")?;
            let (code, rest) = rest.split_once("` |")?;
            if !code.starts_with('E') {
                return None;
            }
            let cells: Vec<&str> = rest.split('|').map(str::trim).collect();
            if cells.len() < 3 {
                return None;
            }
            Some((code.to_string(), cells[1].to_string(), cells[2].to_string()))
        })
        .collect()
}

/// Every code states what it means and what to do about it.
///
/// `midad explain E0002` answered `fix: -` because the fix cell was a
/// placeholder, and 45 other rows were in the same state. A code with no fix is
/// a refusal a reader cannot act on, so the table may not carry a placeholder.
#[test]
fn every_code_states_a_message_and_a_fix() {
    let path = repo_root().join("docs/DIAGNOSTICS.md");
    let Ok(document) = std::fs::read_to_string(&path) else {
        return;
    };
    let rows = table_rows(&document);
    assert!(rows.len() > 80, "the table has {} rows", rows.len());
    let mut missing = Vec::new();
    for (code, message, fix) in rows {
        if message.is_empty() || message == "-" {
            missing.push(format!("{code}: no message"));
        }
        if fix.is_empty() || fix == "-" {
            missing.push(format!("{code}: no fix"));
        }
    }
    assert!(missing.is_empty(), "placeholders in docs/DIAGNOSTICS.md: {missing:?}");
}

/// `midad explain CODE` prints the fix the table carries, for every code.
///
/// The table and the binary are two places, so this runs the binary a reader
/// runs, once per code.
#[test]
fn explain_prints_the_fix_the_table_carries() {
    let path = repo_root().join("docs/DIAGNOSTICS.md");
    let Ok(document) = std::fs::read_to_string(&path) else {
        return;
    };
    let bin = env!("CARGO_BIN_EXE_midad");
    for (code, _message, fix) in table_rows(&document) {
        let Ok(out) = std::process::Command::new(bin)
            .args(["explain", &code])
            .output()
        else {
            panic!("could not run `midad explain {code}`");
        };
        let text = String::from_utf8_lossy(&out.stdout).to_string();
        assert!(
            text.contains(&format!("fix: {fix}")),
            "midad explain {code} did not print the fix the table carries:\n{text}"
        );
    }
}
