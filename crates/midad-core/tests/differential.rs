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
        ("short circuit value", "```fn\nfunction valid(s: string): bool {\n  return s == \"todo\" or s == \"in_progress\" or s == \"done\";\n}\nfunction both_ok(a: bool, b: bool): bool {\n  return a and b;\n}\n```\n```exec\nprint(str(valid(\"todo\")) + \",\" + str(valid(\"in_progress\")) + \",\" + str(valid(\"nope\")));\nprint(str(both_ok(false, true)) + \",\" + str(both_ok(true, false)) + \",\" + str(both_ok(true, true)));\nlet x = true or false;\nlet y = false and true;\nprint(str(x) + \",\" + str(y));\n```\n"),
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

/// Functions that build lists and maps, change collections in place, return from
/// inside a loop and shadow their parameters: the shapes the bytecode path took
/// on when it learned list and map literals, in-place calls and function frames.
/// Each runs once compiled and once on the tree walker and must print the same.
#[test]
fn functions_with_collections_agree_between_paths() {
    let cases: &[(&str, &str)] = &[
        ("build maps", "```fn\nfunction build(n: number): list {\n  let xs = [];\n  let i = 0;\n  while (i < n) {\n    xs = push(xs, {\"id\": i, \"name\": \"item-\" + str(i), \"price\": 1.5, \"tags\": [\"a\", \"b\"], \"ok\": true});\n    i = i + 1;\n  }\n  return xs;\n}\n```\n```exec\nprint(json.stringify(build(4)));\nprint(json.stringify(build(0)));\n```\n"),
        ("duplicate literal keys", "```fn\nfunction dup(): map {\n  return {\"a\": 1, \"b\": 2, \"a\": 3};\n}\n```\n```exec\nprint(json.stringify(dup()));\n```\n"),
        ("param list is not changed for the caller", "```fn\nfunction add(xs: list): list {\n  xs = push(xs, 9);\n  return xs;\n}\n```\n```exec\nlet a = [1, 2];\nlet b = add(a);\nprint(json.stringify(a) + json.stringify(b));\n```\n"),
        ("alias through push", "```fn\nfunction alias(): list {\n  let xs = [1];\n  let ys = push(xs, 2);\n  return [xs, ys];\n}\n```\n```exec\nprint(json.stringify(alias()));\n```\n"),
        ("put and del", "```fn\nfunction edit(m: map): map {\n  let n = put(m, \"x\", 1);\n  n = put(n, \"y\", [1, 2]);\n  n = del(n, \"x\");\n  return n;\n}\n```\n```exec\nprint(json.stringify(edit({\"k\": \"v\"})));\n```\n"),
        ("return from inside a loop", "```fn\nfunction find(xs: list, want: number): number {\n  let i = 0;\n  while (i < len(xs)) {\n    if (at(xs, i) == want) {\n      return i;\n    }\n    i = i + 1;\n  }\n  return 0 - 1;\n}\n```\n```exec\nprint(str(find([5, 6, 7], 7)) + str(find([5, 6, 7], 9)));\n```\n"),
        ("parameter read after a local is built", "```fn\nfunction up(n: number): number {\n  let k = n + 1;\n  let m = [k, n * 2];\n  return at(m, 1);\n}\n```\n```exec\nprint(str(up(4)));\n```\n"),
        ("set_at remove_at sort", "```fn\nfunction mix(): list {\n  let xs = [3, 1, 2];\n  xs = set_at(xs, 0, 9);\n  xs = remove_at(xs, 1);\n  xs = sort(xs);\n  return xs;\n}\n```\n```exec\nprint(json.stringify(mix()));\n```\n"),
        ("respond with a built body", "```fn\nfunction show(req: map): map {\n  let items = [];\n  let i = 0;\n  while (i < 3) {\n    items = push(items, {\"n\": i});\n    i = i + 1;\n  }\n  return respond(201, {\"items\": items, \"count\": len(items)});\n}\n```\n```exec\nprint(json.stringify(show({\"q\": 1})));\n```\n"),
        ("reads a request map", "```fn\nfunction who(req: map): string {\n  let q = get(get(req, \"query\"), \"q\");\n  return str(q) + \"|\" + str(get(req, \"path\"));\n}\n```\n```exec\nprint(who({\"query\": {\"q\": \"x\"}, \"path\": \"/p\"}));\n```\n"),
        ("nested literals and strings", "```fn\nfunction deep(): map {\n  let a = {\"l\": [[1, 2], [3]], \"m\": {\"z\": {\"y\": \"w\"}}, \"s\": \"é\\n\\\"q\\\"\"};\n  return a;\n}\n```\n```exec\nprint(json.stringify(deep()));\n```\n"),
        ("a constant literal is not changed by in-place calls", "```fn\nfunction grow(): list {\n  let xs = [1, 2];\n  xs = push(xs, 3);\n  return xs;\n}\n```\n```exec\nprint(json.stringify(grow()));\nprint(json.stringify(grow()));\nprint(json.stringify(grow()));\n```\n"),
        ("a constant map is not changed by put and del", "```fn\nfunction edit(): map {\n  let m = {\"a\": [1], \"b\": {\"c\": 2}};\n  m = put(m, \"z\", 9);\n  m = del(m, \"a\");\n  return m;\n}\n```\n```exec\nprint(json.stringify(edit()));\nprint(json.stringify(edit()));\n```\n"),
        ("a constant loop-built list and an inner constant", "```fn\nfunction rows(n: number): list {\n  let out = [];\n  let i = 0;\n  while (i < n) {\n    let t = [\"a\", \"b\"];\n    t = push(t, str(i));\n    out = push(out, {\"t\": t, \"k\": [\"x\"]});\n    i = i + 1;\n  }\n  return out;\n}\n```\n```exec\nprint(json.stringify(rows(3)));\nprint(json.stringify(rows(2)));\n```\n"),
        ("constant duplicate keys and empty literals", "```fn\nfunction c(): list {\n  return [{\"a\": 1, \"a\": 2}, [], {}];\n}\n```\n```exec\nprint(json.stringify(c()));\n```\n"),
        ("string literal plus str of several kinds", "```fn\nfunction cat(n: number, s: string): list {\n  return [\"a\" + str(n), \"b\" + str(1.5), \"c\" + str(true), \"d\" + str(s), \"e\" + s, \"f\" + str(0 - 7), \"g\" + str([1, \"x\"]), \"\" + str(n), \"h\" + \"é\" + str(n)];\n}\n```\n```exec\nprint(json.stringify(cat(42, \"zz\")));\n```\n"),
        ("push on lists in a loop with a held alias", "```fn\nfunction pushes(): list {\n  let xs = [];\n  let i = 0;\n  let keep = [];\n  while (i < 4) {\n    xs = push(xs, i);\n    if (i == 1) {\n      keep = xs;\n    }\n    i = i + 1;\n  }\n  return [xs, keep];\n}\n```\n```exec\nprint(json.stringify(pushes()));\n```\n"),
        ("integer overflow error inside a built value", "```fn\nfunction big(): list {\n  let n = 9223372036854775807;\n  return [n + 1];\n}\n```\n```exec\nprint(json.stringify(big()));\n```\n"),
    ];
    for (label, body) in cases {
        let src = program(body);
        agree(&src, label);
        // the answer must exist and not be an artefact of both paths failing the same way
        let (compiled, _) = run_both(&src);
        if !label.contains("error") {
            assert!(compiled.is_ok(), "`{label}` failed on both paths: {compiled:?}");
        }
    }
}
