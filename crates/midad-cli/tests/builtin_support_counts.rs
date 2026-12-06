#![allow(clippy::expect_used)]
//! `docs/BUILTIN-SUPPORT.md` is the one place that says how many builtins each
//! backend covers. Its count table is written by hand next to a measured table,
//! so this recounts the table and fails when the two disagree: the number a
//! reader sees cannot drift away from the rows it summarises.

use std::collections::HashMap;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Rows of the measured table: `| builtin | interpreter | Cranelift | C | check |`.
fn measured_rows(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter(|line| line.starts_with("| `"))
        .map(|line| {
            line.trim()
                .trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_string())
                .collect()
        })
        .collect()
}

/// Rows of the count table: `| label | n |`.
fn count_rows(text: &str) -> HashMap<String, usize> {
    text.lines()
        .filter(|line| line.starts_with("| ") && !line.starts_with("| measured"))
        .filter_map(|line| {
            let cells: Vec<&str> = line.trim().trim_matches('|').split('|').map(str::trim).collect();
            if cells.len() != 2 {
                return None;
            }
            cells[1].parse::<usize>().ok().map(|n| (cells[0].to_string(), n))
        })
        .collect()
}

fn tally(rows: &[Vec<String>], column: usize, verdict: &str) -> usize {
    rows.iter().filter(|row| row.get(column).map(String::as_str) == Some(verdict)).count()
}

#[test]
fn the_count_table_matches_the_rows_it_summarises() {
    let root = root();
    let path = root.join("docs/BUILTIN-SUPPORT.md");
    let Ok(text) = std::fs::read_to_string(&path) else {
        // A packaged crate carries no `docs/`.
        return;
    };
    let rows = measured_rows(&text);
    assert!(!rows.is_empty(), "no measured rows found in docs/BUILTIN-SUPPORT.md");
    let counts = count_rows(&text);
    let get = |label: &str| {
        *counts
            .get(label)
            .unwrap_or_else(|| panic!("no `{label}` row in the count table"))
    };

    assert_eq!(get("builtins in the table"), rows.len(), "builtins in the table");
    assert_eq!(get("C builds"), tally(&rows, 3, "yes"), "C builds");
    assert_eq!(get("C refuses by name"), tally(&rows, 3, "no, refused"), "C refuses by name");
    assert_eq!(
        get("C refuses, Cranelift builds (the documented fallback)"),
        tally(&rows, 3, "no in C, Cranelift yes"),
        "C refuses, Cranelift builds"
    );
    assert_eq!(get("Cranelift builds"), tally(&rows, 2, "yes"), "Cranelift builds");
    assert_eq!(
        get("Cranelift refuses by name"),
        tally(&rows, 2, "no, refused"),
        "Cranelift refuses by name"
    );
    assert_eq!(
        get("probe refused by the checker"),
        tally(&rows, 3, "probe refused by the checker"),
        "probe refused by the checker"
    );
}

/// The pages that used to restate the counts now point at the table. If a link
/// is removed the page has no way to reach the number, which is how the two
/// denominators disagreed in the first place.
#[test]
fn the_pages_that_used_to_restate_the_counts_link_to_the_table() {
    let root = root();
    for page in [
        "docs/PERFORMANCE-PLAN.md",
        "docs/NATIVE.md",
        "docs/LIMITS.md",
    ] {
        let Ok(text) = std::fs::read_to_string(root.join(page)) else {
            return;
        };
        assert!(
            text.contains("BUILTIN-SUPPORT.md"),
            "{page} no longer points at BUILTIN-SUPPORT.md, so its reader has no \
             measured count to reach"
        );
    }
}
