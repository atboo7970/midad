#![allow(clippy::expect_used)]
use midad_core::analyze;

fn codes(src: &str) -> Vec<(&'static str, usize)> {
    let (_, d) = analyze(src);
    d.iter().map(|d| (d.code, d.line_col(src).0)).collect()
}

const HEAD: &str = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  fs_read: [\"ok.txt\"]\n---\n";

fn with(body: &str) -> String {
    format!("{HEAD}{body}")
}

#[test]
fn reference_example_is_clean() {
    let src = include_str!("../../../examples/greeter.md");
    let (prog, d) = analyze(src);
    assert!(d.is_empty(), "{d:?}");
    let p = prog.is_some_and(|p| p.functions.len() == 2 && p.states.len() == 3 && p.intents.len() == 1);
    assert!(p);
}

#[test]
fn both_version_keys_are_accepted_and_both_at_once_is_an_error() {
    // the spelling every file uses now
    let (p, d) = analyze("---\nmidad: \"0.1\"\nmodule: t\n---\n```exec\nprint(\"x\");\n```\n");
    assert!(d.is_empty(), "{d:?}");
    assert!(p.is_some());
    // the spelling files used before the rename: unchanged behaviour
    let (p, d) = analyze("---\nmdx: \"0.1\"\nmodule: t\n---\n```exec\nprint(\"x\");\n```\n");
    assert!(d.is_empty(), "{d:?}");
    assert!(p.is_some());
    // both at once is a mistake to report, not a preference to guess
    let (_, d) = analyze("---\nmidad: \"0.1\"\nmdx: \"0.1\"\nmodule: t\n---\n");
    assert_eq!(d.first().map(|d| d.code), Some("E0006"));
}

#[test]
fn plain_markdown_is_never_executable() {
    let src = include_str!("../../../examples/plain.md");
    let (prog, d) = analyze(src);
    assert!(prog.is_none());
    assert_eq!(d.first().map(|d| d.code), Some("E0001"));
    // also: frontmatter present but without the `mdx` key
    let src2 = "---\ntitle: blog\n---\n```exec\nprint(\"x\");\n```\n";
    assert_eq!(codes(src2).first().map(|c| c.0), Some("E0001"));
}

#[test]
fn unknown_frontmatter_key_rejected() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\nbogus: 1\n---\n";
    assert_eq!(codes(src), vec![("E0005", 4)]);
}

#[test]
fn type_mismatch_has_line_number() {
    // HEAD is 6 lines; fence is line 7; first body line is line 8
    let src = with("```exec\nlet x = 1;\nx = \"s\";\n```\n");
    assert_eq!(codes(&src), vec![("E0230", 9)]);
}

#[test]
fn const_reassignment_rejected() {
    let src = with("```exec\nconst x = 1;\nx = 2;\n```\n");
    assert_eq!(codes(&src), vec![("E0234", 9)]);
}

#[test]
fn int_literal_not_float() {
    let src = with("```state\nratio: float = 1;\n```\n```exec\nprint(\"x\");\n```\n");
    assert_eq!(codes(&src), vec![("E0230", 8)]);
}

#[test]
fn missing_permission_detected() {
    let src = with("```exec\nlet a = fs.read(\"secret.txt\");\nlet b = fs.read(\"ok.txt\");\n```\n");
    assert_eq!(codes(&src), vec![("E0300", 8)]);
    let net = with("```exec\nlet a = fs.write(\"x\", \"y\");\n```\n");
    assert_eq!(codes(&net), vec![("E0300", 8)]);
}

#[test]
fn computed_target_needs_wildcard() {
    let src = with("```exec\nlet p = \"ok.txt\";\nlet a = fs.read(p);\n```\n");
    assert_eq!(codes(&src), vec![("E0300", 9)]);
}

#[test]
fn ai_and_ffi_need_permissions() {
    let src = with("```ai:intent\nname: m\noutput: string\nprompt: hi\n```\n```native:c\nlib: libm.so\nsymbol: cos\nsig: (float) -> float\n```\n```exec\nprint(\"x\");\n```\n");
    let c: Vec<_> = codes(&src).into_iter().map(|c| c.0).collect();
    assert_eq!(c, vec!["E0301", "E0302"]);
}

#[test]
fn undefined_names_and_arity() {
    let src = with("```exec\nprint(y);\nfoo(1);\nprint(\"a\", \"b\");\n```\n");
    assert_eq!(codes(&src), vec![("E0241", 8), ("E0242", 9), ("E0243", 10)]);
}

#[test]
fn missing_return_path() {
    let src = with("```fn\nfunction f(n: number): number {\n  if (n > 0) {\n    return 1;\n  }\n}\n```\n```exec\nprint(str(f(1)));\n```\n");
    assert_eq!(codes(&src), vec![("E0210", 8)]);
}

#[test]
fn unterminated_blocks_and_strings() {
    let src = with("```exec\nif (true) {\nprint(\"a\");\n```\n");
    assert_eq!(codes(&src), vec![("E0162", 8)]);
    let s2 = with("```exec\nprint(\"abc)\n```\n");
    assert_eq!(codes(&s2), vec![("E0100", 8), ("E0222", 1)]);
}

#[test]
fn entry_point_rules() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\nentry: nope\n---\n```fn\nfunction a() {\n  print(\"x\");\n}\n```\n";
    assert_eq!(codes(src).first().map(|c| c.0), Some("E0220"));
}

#[test]
fn type_declarations_are_recorded() {
    let src = with("```types\ntype UserId = number;\ninterface User {\n  id: number;\n}\n```\n```exec\nprint(\"x\");\n```\n");
    let (prog, d) = analyze(&src);
    assert!(d.is_empty(), "{d:?}");
    let p = prog.expect("program");
    assert_eq!(p.type_decls.len(), 2);
}

#[test]
fn never_panics_on_garbage() {
    let mut seed: u64 = 0x9E3779B97F4A7C15;
    let alphabet: Vec<char> = "---\n`:=()[]{}\"\\+*/<>letsifndwhrk0123456789 .\u{0627}é".chars().collect();
    for _ in 0..3000 {
        let mut s = String::from(if seed & 1 == 0 { "---\nmdx: \"0.1\"\nmodule: m\n---\n```exec\n" } else { "" });
        for _ in 0..(seed % 120) {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            s.push(alphabet[(seed % alphabet.len() as u64) as usize]);
        }
        let (_, d) = analyze(&s);
        for x in d {
            let _ = x.line_col(&s);
        }
    }
}

#[test]
fn question_mark_rejected_on_non_option() {
    let src = with("```fn\nfunction bad(): string? {\n  return Some(len(\"abc\")?);\n}\n```\n```exec\nprint(\"x\");\n```\n");
    let c = codes(&src);
    assert!(c.iter().any(|(code, _)| *code == "E0245"), "{c:?}");
}

#[test]
fn question_mark_rejected_in_non_option_function() {
    let src = with("```fn\nfunction bad(): string {\n  let v = read_file(\"/definitely/missing-mdx-file\")?;\n  return v;\n}\n```\n```exec\nprint(\"x\");\n```\n");
    let c = codes(&src);
    assert!(c.iter().any(|(code, _)| *code == "E0246"), "{c:?}");
}

#[test]
fn file_and_net_builtins_need_permission() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```exec\nprint(unwrap_or(read_file(\"/etc/passwd\"), \"x\"));\nprint(str(write_file(\"/tmp/x\", \"y\")));\nprint(unwrap_or(http_get(\"https://example.com\"), \"x\"));\n```\n";
    let c = codes(src);
    let n = c.iter().filter(|(code, _)| *code == "E0300").count();
    assert_eq!(n, 3, "{c:?}");
}

#[test]
fn computed_file_target_needs_wildcard() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  fs_read: [\"ok.txt\"]\n---\n```fn\nfunction f(p: string): string? {\n  return read_file(p);\n}\n```\n```exec\nprint(\"x\");\n```\n";
    let c = codes(src);
    assert!(c.iter().any(|(code, _)| *code == "E0300"), "{c:?}");
}

#[test]
fn net_grant_covers_paths_under_the_host() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  net: [\"https://example.com\"]\n---\n```exec\nprint(unwrap_or(http_get(\"https://example.com/a/b\"), \"x\"));\n```\n";
    let c = codes(src);
    assert!(c.is_empty(), "{c:?}");
}

#[test]
fn net_grant_does_not_cover_another_host() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  net: [\"https://example.com\"]\n---\n```exec\nprint(unwrap_or(http_get(\"https://evil.test/a\"), \"x\"));\n```\n";
    let c = codes(src);
    assert!(c.iter().any(|(code, _)| *code == "E0300"), "{c:?}");
}
