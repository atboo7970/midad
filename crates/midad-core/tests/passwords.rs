#![allow(clippy::expect_used)]
//! The password and session helpers in `lib/midad-web/passwords.md`, tested as
//! they are written: the file is read from the repo, its frontmatter dropped,
//! and its functions run in one program. A module that drifts from what the
//! test exercises is the failure this is here to catch.

use midad_core::runtime::Runtime;

fn module_body() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lib/midad-web/passwords.md");
    let text = std::fs::read_to_string(&path).expect("read passwords.md");
    // Drop the frontmatter: the block between the first two `---` lines.
    let mut parts = text.splitn(3, "---\n");
    let _before = parts.next();
    let _front = parts.next();
    parts.next().expect("body after frontmatter").to_string()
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
fn a_password_verifies_and_a_wrong_one_does_not() {
    let out = run(r#"
let h = hash_password_with("correct horse", 4096);
print(str(verify_password("correct horse", h)));
print(str(verify_password("wrong horse", h)));
print(str(len(split(h, "$"))));
print(str(starts_with(h, "pbkdf2-sha256$4096$")));
"#)
    .expect("run");
    assert_eq!(out, "true\nfalse\n4\ntrue\n");
}

/// The same password hashed twice answers two different strings, because the
/// salt is fresh each time, and both still verify.
#[test]
fn the_salt_makes_each_hash_different() {
    let out = run(r#"
let a = hash_password_with("same password", 4096);
let b = hash_password_with("same password", 4096);
print(str(a == b));
print(str(verify_password("same password", a)));
print(str(verify_password("same password", b)));
"#)
    .expect("run");
    assert_eq!(out, "false\ntrue\ntrue\n");
}

/// A stored value that is not in the format is a false answer, never a crash
/// and never a pass.
#[test]
fn a_corrupt_stored_hash_is_refused() {
    let out = run(r#"
print(str(verify_password("x", "")));
print(str(verify_password("x", "pbkdf2-sha256$0$aa$bb")));
print(str(verify_password("x", "md5$1$aa$bb")));
print(str(verify_password("x", "pbkdf2-sha256$4096$aa")));
"#)
    .expect("run");
    assert_eq!(out, "false\nfalse\nfalse\nfalse\n");
}

#[test]
fn a_session_id_is_32_random_bytes_and_expiry_is_checked() {
    let out = run(r#"
let a = session_id();
let b = session_id();
print(str(len(a)));
print(str(a == b));
print(str(session_fresh(time.now(), 60000)));
print(str(session_fresh(time.now() - 120000, 60000)));
print(str(session_fresh(0, 60000)));
"#)
    .expect("run");
    assert_eq!(out, "64\nfalse\ntrue\nfalse\nfalse\n");
}
