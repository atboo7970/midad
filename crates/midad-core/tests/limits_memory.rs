#![allow(clippy::expect_used)]
//! Fuel and the deadline bound CPU, not memory. Before these caps, forty
//! `s = s + s` steps were killed by the OS (reproduced on `3a45e02`, exit 137
//! under `ulimit -v`); now they are a runtime error a program can see.

use midad_core::runtime::Runtime;

fn run(exec: &str) -> Result<String, String> {
    let src = format!("---\nmidad: \"0.1\"\nmodule: t\n---\n```exec\n{exec}\n```\n");
    let (p, d) = midad_core::analyze(&src);
    assert!(d.iter().all(|x| x.is_warning()), "{:?}", d.iter().map(|x| x.message.clone()).collect::<Vec<_>>());
    let p = p.expect("program");
    let mut rt = Runtime::new(&p).expect("runtime");
    rt.capture = Some(String::new());
    match rt.run_main() {
        Ok(()) => Ok(rt.capture.clone().unwrap_or_default()),
        Err(e) => Err(e.message.to_string()),
    }
}

#[test]
fn doubling_a_string_stops_at_the_limit() {
    let err = run("let s = \"xxxxxxxxxxxxxxxx\";\nlet i = 0;\nwhile i < 40 {\n  s = s + s;\n  i = i + 1;\n}\nprint(len(s));").expect_err("must fail");
    assert!(err.contains("string would exceed"), "{err}");
}

#[test]
fn a_string_under_the_limit_still_builds() {
    let out = run("let s = \"xxxxxxxxxxxxxxxx\";\nlet i = 0;\nwhile i < 20 {\n  s = s + s;\n  i = i + 1;\n}\nprint(len(s));").expect("run");
    assert_eq!(out.trim(), (16usize << 20).to_string());
}

#[test]
fn replace_that_would_blow_up_is_refused() {
    let err = run("let s = \"aaaaaaaaaaaaaaaa\";\nlet i = 0;\nwhile i < 20 {\n  s = s + s;\n  i = i + 1;\n}\nlet t = replace(s, \"a\", \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\");\nprint(len(t));").expect_err("must fail");
    assert!(err.contains("string would exceed"), "{err}");
}

#[test]
fn a_list_stops_growing_at_the_limit() {
    let err = run("let xs = [];\nlet i = 0;\nwhile i < 5000000 {\n  push(xs, i);\n  i = i + 1;\n}\nprint(len(xs));").expect_err("must fail");
    assert!(err.contains("list would exceed"), "{err}");
}
