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
