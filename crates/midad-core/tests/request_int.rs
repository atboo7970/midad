#![allow(clippy::expect_used)]
//! `request.int_field` in `lib/midad-web/request.md`, run as written: the file is
//! read from the repo, its frontmatter dropped, and its functions run in one program.

use midad_core::runtime::Runtime;

fn module_body() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lib/midad-web/request.md");
    let text = std::fs::read_to_string(&path).expect("read request.md");
    // Drop the frontmatter: the block between the first two `---` lines.
    let mut parts = text.splitn(3, "---\n");
    let _before = parts.next();
    let _front = parts.next();
    // request.md leaves its last fence open at the end of the file; close it.
    let body = parts.next().expect("body after frontmatter");
    if body.trim_end().ends_with("```") { body.to_string() } else { format!("{body}\n```") }
}

fn run(exec: &str) -> Result<String, String> {
    let src = format!("---\nmidad: \"0.1\"\nmodule: t\n---\n{}\n```exec\n{exec}\n```\n", module_body());
    let (p, d) = midad_core::analyze(&src);
    let errs: Vec<_> = d.iter().filter(|x| !x.is_warning()).collect();
    if !errs.is_empty() {
        return Err(format!("{:?}", errs.first().map(|e| e.message.clone())));
    }
    let p = p.expect("program");
    let mut rt = Runtime::new(&p).expect("runtime");
    rt.capture = Some(String::new());
    rt.vm_disabled = false;
    match rt.run_main() {
        Ok(()) => Ok(rt.capture.clone().unwrap_or_default()),
        Err(e) => Err(e.message.to_string()),
    }
}

#[test]
fn int_field_reads_a_json_integer_a_form_string_and_falls_back_otherwise() {
    let out = run(r#"
print(str(int_field({"body": {"n": 5}}, "n", -1)));
print(str(int_field({"body": {"n": "7"}}, "n", -1)));
print(str(int_field({"body": {"n": "x"}}, "n", -1)));
print(str(int_field({"body": {"n": 1.5}}, "n", -1)));
print(str(int_field({"body": {"n": true}}, "n", -1)));
print(str(int_field({"body": {}}, "n", -1)));
print(str(int_field({}, "n", -2)));
"#)
    .expect("run");
    assert_eq!(out, "5\n7\n-1\n-1\n-1\n-1\n-2\n");
}
