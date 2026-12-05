#![allow(clippy::expect_used)]
//! Deeply nested source must produce a diagnostic, never a stack overflow.
//! Before the parser had a depth cap, 16,000 `(` aborted the whole process
//! (reproduced on `3a45e02` with `midad check`). Each case runs on a thread with
//! a 2 MiB stack (less than the main thread), so a regression fails here instead of passing on a big one.

fn analyze_small_stack(src: String) -> Vec<String> {
    std::thread::Builder::new()
        .stack_size(2 << 20)
        .spawn(move || {
            let (_p, d) = midad_core::analyze(&src);
            d.iter().filter(|x| !x.is_warning()).map(|x| x.message.clone()).collect()
        })
        .expect("spawn")
        .join()
        .expect("analyze must not overflow the stack")
}

fn program(body: &str) -> String {
    format!("---\nmidad: \"0.1\"\nmodule: t\n---\n```fn\nfunction main(): number {{\n{body}\n}}\n```\n")
}

#[test]
fn deep_parentheses_are_a_diagnostic() {
    let n = 16_000;
    let msgs = analyze_small_stack(program(&format!("return {}1{};", "(".repeat(n), ")".repeat(n))));
    assert!(msgs.iter().any(|m| m.contains("nested too deeply")), "{msgs:?}");
}

#[test]
fn deep_lists_maps_calls_and_unary_are_diagnostics() {
    let n = 16_000;
    for body in [
        format!("let x = {}{};\nreturn 1;", "[".repeat(n), "]".repeat(n)),
        format!("let x = {}{};\nreturn 1;", "{".repeat(n), "}".repeat(n)),
        format!("return {}1{};", "abs(".repeat(n), ")".repeat(n)),
        format!("return {}1;", "-".repeat(n)),
    ] {
        let msgs = analyze_small_stack(program(&body));
        assert!(msgs.iter().any(|m| m.contains("nested too deeply")), "{msgs:?}");
    }
}

#[test]
fn deep_blocks_are_a_diagnostic() {
    let n = 3_000;
    let body = format!("{}let x = 1;\n{}return 1;", "if (true) {\n".repeat(n), "}\n".repeat(n));
    let msgs = analyze_small_stack(program(&body));
    assert!(msgs.iter().any(|m| m.contains("blocks are nested too deeply")), "{msgs:?}");
}

#[test]
fn ordinary_nesting_still_parses() {
    let msgs = analyze_small_stack(program(&format!("return {}1{};", "(".repeat(60), ")".repeat(60))));
    assert!(msgs.is_empty(), "{msgs:?}");
    let body = format!("let x = 1;\n{}x = 2;\n{}return x;", "if (true) {\n".repeat(30), "}\n".repeat(30));
    assert!(analyze_small_stack(program(&body)).is_empty());
}
