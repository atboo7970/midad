#![allow(clippy::expect_used)]
//! The cookie and session helpers in `lib/midad-web/session.md`, tested as they
//! are written: the file is read from the repo, its frontmatter dropped, and its
//! functions run in one program. A module that drifts from what the test
//! exercises is the failure this is here to catch.

use midad_core::runtime::Runtime;

fn module_body() -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lib/midad-web/session.md");
    let text = std::fs::read_to_string(&path).expect("read session.md");
    let mut parts = text.splitn(3, "---\n");
    let _before = parts.next();
    let _front = parts.next();
    parts.next().expect("body after frontmatter").to_string()
}

fn run(exec: &str) -> Result<String, String> {
    run_with("", exec)
}

/// `helpers` goes into its own `fn` block, so a test can define the small
/// printer it asserts through without the module having to carry it.
fn run_with(helpers: &str, exec: &str) -> Result<String, String> {
    let fence = if helpers.is_empty() { String::new() } else { format!("```fn\n{helpers}\n```\n") };
    let src = format!("---\nmidad: \"0.1\"\nmodule: t\n---\n{}\n{fence}```exec\n{exec}\n```\n", module_body());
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

/// A helper that prints an option as its text or `none`, so the assertions read
/// the same way the app would.
const SHOW: &str = r#"
function show(v: option): string {
  if let Some(x) = v {
    return "some:" + str(x);
  }
  return "none";
}
"#;

#[test]
fn a_cookie_is_read_out_of_the_header() {
    let out = run_with(SHOW, r#"
let req = {"headers": {"cookie": "a=1; sid=abc.def; flag"}};
print(show(cookie(req, "a")));
print(show(cookie(req, "sid")));
print(show(cookie(req, "flag")));
print(show(cookie(req, "missing")));
let empty = {"headers": {}};
print(show(cookie(empty, "a")));
let none = {};
print(show(cookie(none, "a")));
"#)
    .expect("run");
    assert_eq!(out, "some:1\nsome:abc.def\nnone\nnone\nnone\nnone\n");
}

/// A value may contain `=`: only the first one separates the name from the value.
#[test]
fn a_cookie_value_keeps_its_equals_signs() {
    let out = run_with(SHOW, r#"
let req = {"headers": {"cookie": "token=a=b=c"}};
print(show(cookie(req, "token")));
"#)
    .expect("run");
    assert_eq!(out, "some:a=b=c\n");
}

#[test]
fn a_set_cookie_header_says_what_it_has_to() {
    let out = run(r#"
print(set_cookie("sid", "abc", "/", 0, false));
print(set_cookie("sid", "abc", "/app", 3600, true));
"#)
    .expect("run");
    assert_eq!(
        out,
        "sid=abc; Path=/; HttpOnly; SameSite=Lax\nsid=abc; Path=/app; HttpOnly; SameSite=Lax; Max-Age=3600; Secure\n"
    );
}

#[test]
fn a_signature_survives_its_own_round_trip_and_nothing_else() {
    let out = run_with(SHOW, r#"
let secret = "s3cret";
let signed = sign(secret, "sid-123");
print(str(len(split(signed, "."))));
print(show(verify(secret, signed)));
print(show(verify("other-secret", signed)));
print(show(verify(secret, "sid-123.deadbeef")));
print(show(verify(secret, "sid-123")));
print(show(verify(secret, ".abc")));
print(show(verify(secret, "a.b.c")));
"#)
    .expect("run");
    assert_eq!(out, "2\nsome:sid-123\nnone\nnone\nnone\nnone\nnone\n");
}

#[test]
fn a_session_is_fresh_inside_its_lifetime() {
    let out = run(r#"
let now = time.now();
print(str(fresh(now, 60)));
print(str(fresh(now - 3600, 60)));
print(str(fresh(now - 3600, 0)));
"#)
    .expect("run");
    assert_eq!(out, "true\nfalse\ntrue\n");
}
