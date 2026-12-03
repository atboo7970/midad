//! The playground sandbox: no permissions, bounded steps, bounded depth.

#[test]
fn runs_a_snippet_without_a_header() {
    let r = midad_core::sandbox::run("```exec\nprint(str(6 * 7));\n```", 10_000, 800, 4096);
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.output, "42\n");
}

#[test]
fn a_full_header_is_accepted_too() {
    let src = "---\nmdx: \"0.1\"\nmodule: p\n---\n```exec\nprint(\"hi\");\n```";
    let r = midad_core::sandbox::run(src, 10_000, 800, 4096);
    assert!(r.ok, "{}", r.error);
    assert_eq!(r.output, "hi\n");
}

#[test]
fn file_access_without_a_grant_is_a_check_error() {
    let src = "```exec\nprint(unwrap_or(read_file(\"/etc/hostname\"), \"x\"));\n```";
    let r = midad_core::sandbox::run(src, 10_000, 800, 4096);
    assert!(!r.ok);
    assert!(r.error.contains("E0300"), "{}", r.error);
}

#[test]
fn a_source_that_grants_itself_access_is_still_denied() {
    // the sandbox replaces the frontmatter permissions, so the runtime refuses
    let src = "---\nmdx: \"0.1\"\nmodule: p\npermissions:\n  fs_read: [\"*\"]\n  net: [\"*\"]\n---\n```exec\nprint(unwrap_or(read_file(\"/etc/hostname\"), \"x\"));\n```";
    let r = midad_core::sandbox::run(src, 10_000, 800, 4096);
    assert!(!r.ok, "output was {:?}", r.output);
    assert!(r.error.contains("denied"), "{}", r.error);
}

#[test]
fn an_endless_loop_runs_out_of_steps() {
    let r = midad_core::sandbox::run("```exec\nlet i = 0;\nwhile (i < 100000000) {\n  i = i + 1;\n}\nprint(str(i));\n```", 5_000, 800, 4096);
    assert!(!r.ok);
    assert!(r.error.contains("step budget"), "{}", r.error);
}

#[test]
fn deep_recursion_hits_the_depth_limit() {
    let src = "```fn\nfunction f(n: number): number {\n  return f(n + 1);\n}\n```\n```exec\nprint(str(f(1)));\n```";
    let r = midad_core::sandbox::run(src, 100_000, 800, 4096);
    assert!(!r.ok);
    assert!(r.error.contains("call depth limit"), "{}", r.error);
}

#[test]
fn output_is_capped() {
    let r = midad_core::sandbox::run("```exec\nlet i = 0;\nwhile (i < 400) {\n  print(\"0123456789\");\n  i = i + 1;\n}\n```", 100_000, 800, 200);
    assert!(r.output.len() < 260, "{}", r.output.len());
    assert!(r.output.ends_with("output truncated"), "{}", &r.output[r.output.len().saturating_sub(40)..]);
}
