//! A long flat expression must be a diagnostic, not a dead process.
//!
//! The parser capped nesting: each parenthesis or unary costs a level, so a
//! file cannot nest its way past the cap. A flat chain has no nesting to cap and
//! is still one tree level per operator, and every later pass (checker,
//! formatter, interpreter, drop) walks the tree by recursion, so
//! `let x = 1 + 1 + ...;` a hundred thousand terms long overflowed the stack in
//! `midad check` and took the process down with exit 134.
#![allow(clippy::expect_used)]

use midad_core::analyze;

fn program(terms: usize) -> String {
    let chain = vec!["1"; terms].join(" + ");
    format!("---\nmidad: \"0.1\"\nmodule: t\n---\n```exec\nlet x = {chain};\nprint(str(x));\n```\n")
}

#[test]
fn a_hundred_thousand_term_chain_is_a_diagnostic() {
    let src = program(100_000);
    let (_, d) = analyze(&src);
    let e = d.first().expect("a diagnostic, not a crash");
    assert_eq!(e.code, "E0100");
    assert!(e.message.contains("nested too deeply"), "{:?}", e.message);
    assert!(e.help.as_deref().unwrap_or("").contains("let"));
}

#[test]
fn a_chain_within_the_cap_still_checks() {
    // 200 terms is under the 256-level cap and stays a working program: the
    // limit is about the tree's depth, not about the source being long.
    let src = program(200);
    let (p, d) = analyze(&src);
    assert!(d.is_empty(), "{d:?}");
    assert!(p.is_some());
}

#[test]
fn a_chain_past_the_cap_is_refused() {
    let (_, d) = analyze(&program(300));
    assert_eq!(d.first().map(|d| d.code), Some("E0100"));
}
