#![allow(clippy::expect_used)]
//! A relative grant and a relative file path both mean the directory of the
//! `.md` file, not the directory the process happened to start in. The pair is
//! decided against the same anchor, so `fs_read: ["data/**"]` covers
//! `data/ok.txt` in the program's own directory wherever the program is run
//! from, and it does not cover a `data/ok.txt` somewhere else.
use midad_core::analyze;

fn codes(src: &str) -> Vec<&'static str> {
    let (_, diags) = analyze(src);
    diags.iter().map(|d| d.code).collect()
}

fn program(grant: &str, target: &str) -> String {
    format!(
        "---\nmidad: \"0.1\"\nmodule: t\npermissions:\n  fs_read: [\"{grant}\"]\n---\n```exec\nprint(unwrap_or(read_file(\"{target}\"), \"NONE\"));\n```\n"
    )
}

#[test]
fn a_relative_grant_covers_a_relative_target() {
    assert!(!codes(&program("data/**", "data/ok.txt")).contains(&"E0300"));
    assert!(!codes(&program("data/ok.txt", "data/ok.txt")).contains(&"E0300"));
}

#[test]
fn a_relative_grant_does_not_cover_a_target_outside_it() {
    assert!(codes(&program("data/**", "other/ok.txt")).contains(&"E0300"));
    assert!(codes(&program("data/ok.txt", "data/other.txt")).contains(&"E0300"));
}

#[test]
fn an_absolute_grant_still_names_one_file_however_it_is_written() {
    let src = program("/tmp/midad-progdir/state.json", "/tmp/midad-progdir/state.json");
    assert!(!codes(&src).contains(&"E0300"));
    let src = program("/tmp/midad-progdir/state.json", "/tmp/midad-progdir/other.json");
    assert!(codes(&src).contains(&"E0300"));
}
