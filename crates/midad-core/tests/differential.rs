#![allow(clippy::expect_used)]
//! The compiled path is an optimization; the tree walker defines the language.
//! Every program here runs both ways and the answers must be identical, error
//! messages included.
//!
//! This exists because a loop over a variable bound compiled to a jump over its
//! own condition and printed `0` while the tree walker printed `3`, and no test
//! compared the two paths, so nothing noticed. A test that only exercises one
//! path cannot see a disagreement between them.

use midad_core::analyze;
use midad_core::runtime::Runtime;

/// Run one program twice: compiled blocks first, then the tree walker.
fn run_both(src: &str) -> (Result<String, String>, Result<String, String>) {
    let (prog, diags) = analyze(src);
    assert!(diags.iter().all(|d| d.is_warning()), "static errors in test program: {diags:?}");
    let prog = prog.expect("a program");
    let mut out = Vec::new();
    for disabled in [false, true] {
        let mut rt = Runtime::new(&prog).expect("runtime");
        rt.capture = Some(String::new());
        rt.fuel = 5_000_000;
        rt.max_depth = 2_000;
        rt.vm_disabled = disabled;
        let r = rt
            .run_main()
            .map(|()| rt.capture.clone().unwrap_or_default())
            .map_err(|e| e.message);
        out.push(r);
    }
    (out[0].clone(), out[1].clone())
}

fn agree(src: &str, label: &str) {
    let (compiled, walked) = run_both(src);
    assert_eq!(compiled, walked, "compiled path and tree walker disagree on `{label}`");
}

#[test]
fn break_and_continue_agree() {
    // The VM refuses a block containing either, so this exercises the fallback
    // to the tree walker as much as the statements themselves.
    let src = program("```exec\nlet i = 0;\nlet total = 0;\nwhile (i < 10) {\n  i++;\n  if (i % 2 == 0) {\n    continue;\n  }\n  if (i > 7) {\n    break;\n  }\n  total += i;\n}\nprint(str(total) + \" \" + str(i));\n```\n");
    agree(&src, "break and continue");
    let nested = program("```exec\nlet a = 0;\nlet out = 0;\nwhile (a < 3) {\n  a++;\n  let b = 0;\n  while (b < 5) {\n    b++;\n    if (b == 2) {\n      continue;\n    }\n    if (b == 4) {\n      break;\n    }\n    out += a * 10 + b;\n  }\n}\nprint(str(out));\n```\n");
    agree(&nested, "break in an inner loop only");
}

fn program(body: &str) -> String {
    format!("---\nmidad: \"0.1\"\nmodule: diff\n---\n{body}")
}

/// Small programs written to sit inside the bytecode subset, one per shape the
/// compiler treats differently: fused and unfused loop conditions, counter
/// assignments, collections, calls, short-circuit conditions, nesting.
#[test]
fn generated_programs_agree_between_paths() {
    let shapes: &[(&str, &str)] = &[
        ("literal bound", "```exec\nlet i = 0;\nwhile (i < 3) {\n  print(str(i));\n  i = i + 1;\n}\n```\n"),
        ("variable bound", "```exec\nlet n = 3;\nlet i = 0;\nwhile (i < n) {\n  print(str(i));\n  i = i + 1;\n}\n```\n"),
        ("call bound", "```exec\nlet xs = [1, 2, 3];\nlet i = 0;\nwhile (i < len(xs)) {\n  print(str(i));\n  i = i + 1;\n}\n```\n"),
        ("decrementing", "```exec\nlet left = 3;\nwhile (left > 0) {\n  print(str(left));\n  left = left - 1;\n}\n```\n"),
        ("while with if inside", "```exec\nlet n = 4;\nlet i = 0;\nwhile (i < n) {\n  if (i % 2 == 0) {\n    print(\"even \" + str(i));\n  } else {\n    print(\"odd \" + str(i));\n  }\n  i = i + 1;\n}\n```\n"),
        ("nested loops", "```exec\nlet rows = 2;\nlet cols = 3;\nlet r = 0;\nwhile (r < rows) {\n  let c = 0;\n  while (c < cols) {\n    print(str(r) + \",\" + str(c));\n    c = c + 1;\n  }\n  r = r + 1;\n}\n```\n"),
        ("list building", "```exec\nlet xs = [];\nlet i = 0;\nwhile (i < 5) {\n  xs = push(xs, i * i);\n  i = i + 1;\n}\nprint(json.stringify(xs));\n```\n"),
        ("map building", "```exec\nlet m = {};\nlet i = 0;\nwhile (i < 3) {\n  m = put(m, \"k\" + str(i), i);\n  i = i + 1;\n}\nprint(json.stringify(m));\n```\n"),
        ("short circuit", "```exec\nlet n = 2;\nlet i = 0;\nif (i < n && n > 1) {\n  print(\"both\");\n}\nif (i > n || n == 2) {\n  print(\"either\");\n}\n```\n"),
        ("string work", "```exec\nlet words = split(\"a,b,c\", \",\");\nlet i = 0;\nlet out = \"\";\nwhile (i < len(words)) {\n  out = out + at(words, i) + \";\";\n  i = i + 1;\n}\nprint(out);\n```\n"),
        ("function call in a loop", "```fn\nfunction double(n: number): number {\n  return n * 2;\n}\n```\n```exec\nlet i = 0;\nwhile (i < 3) {\n  print(str(double(i)));\n  i = i + 1;\n}\n```\n"),
        ("early return", "```fn\nfunction first_over(xs: list, limit: number): number {\n  let i = 0;\n  while (i < len(xs)) {\n    if (at(xs, i) > limit) {\n      return at(xs, i);\n    }\n    i = i + 1;\n  }\n  return -1;\n}\n```\n```exec\nprint(str(first_over([1, 5, 9], 4)));\nprint(str(first_over([1, 2], 4)));\n```\n"),
        ("error case", "```exec\nlet n = 0;\nprint(str(1 / n));\n```\n"),
        ("no loop at all", "```exec\nprint(\"plain\");\n```\n"),
    ];
    for (label, body) in shapes {
        agree(&program(body), label);
    }
}

fn collect_markdown(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect_markdown(&p, out);
        } else if p.extension().is_some_and(|x| x == "md") {
            out.push(p);
        }
    }
}

/// Every example that is a single-file program. Server examples (routes), CLI
/// examples (commands) and multi-file projects (imports) need a different entry
/// point and are covered by `bench/examples_parity.py`, which runs them through
/// the interpreter and both native backends.
#[test]
fn examples_agree_between_paths() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut files = Vec::new();
    collect_markdown(&root, &mut files);
    files.sort();
    assert!(!files.is_empty(), "no examples found under {}", root.display());
    let mut compared = 0;
    for path in files {
        let src = std::fs::read_to_string(&path).expect("read example");
        let needs_another_entry = src.contains("```route:")
            || src.contains("```command:")
            || src.contains("imports:");
        let has_header = src.contains("midad: \"0.1\"") || src.contains("mdx: \"0.1\"");
        if needs_another_entry || !has_header {
            continue;
        }
        // A library file with no `exec`, `fn main`, route or command has no
        // entry point, so there is nothing to run on either path.
        let (_, diags) = analyze(&src);
        if diags.iter().any(|d| d.code == "E0222") {
            continue;
        }
        agree(&src, &path.display().to_string());
        compared += 1;
    }
    assert!(compared >= 5, "only {compared} examples compared; the walker found too few");
}

#[test]
fn function_references_run_the_same_both_ways() {
    let src = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/function_refs.md")).expect("example");
    let src: &'static str = Box::leak(src.into_boxed_str());
    let (compiled, walked) = run_both(src);
    assert_eq!(compiled, walked);
    assert_eq!(compiled.expect("runs"), "12\n81\nhi!!\n30\n20\n14\n42\n");
}
