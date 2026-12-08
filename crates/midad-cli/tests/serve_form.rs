#![allow(clippy::expect_used)]
//! A real server, a real form post.
//!
//! An HTML form submits `application/x-www-form-urlencoded`, not JSON. Every
//! non-empty body used to be parsed as JSON, so a plain `<form method="post">`
//! answered 400 "invalid JSON body" and a form could not work without
//! JavaScript in front of it. This starts `midad run --listen`, posts a form the
//! way a browser does, and reads the answer.
use std::io::{Read, Write};
use std::net::{TcpStream, SocketAddr};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_midad")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("midad-form-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// The address the server actually bound, read back from the line it prints.
///
/// The child is given port 0, so the operating system picks the port at bind
/// time and the child reports it. Asking the OS for a free port and then handing
/// the number to a child leaves a window in which another test binds that port
/// first, and the connect then fails with ConnectionRefused at random: the test
/// fails for no reason a reader can see, and rerunning teaches the habit of
/// ignoring red. Do not "simplify" this back to a `free_port()` helper.
fn bound_addr(stderr_log: &std::path::Path) -> SocketAddr {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(15) {
        if let Ok(text) = std::fs::read_to_string(stderr_log) {
            if let Some(rest) = text.split("listening on http://").nth(1) {
                if let Some(word) = rest.split_whitespace().next() {
                    if let Ok(addr) = word.parse::<SocketAddr>() {
                        return addr;
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!(
        "the server never said which address it bound; its stderr was: {}",
        std::fs::read_to_string(stderr_log).unwrap_or_default()
    );
}

fn wait_ready(addr: SocketAddr, within: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < within {
        if TcpStream::connect_timeout(&addr, Duration::from_millis(200)).is_ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// One request over a fresh connection, `Connection: close`, and the whole
/// response read back.
fn request(addr: SocketAddr, method: &str, path: &str, content_type: &str, body: &str) -> String {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).expect("timeout");
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).expect("write");
    let mut out = String::new();
    s.read_to_string(&mut out).expect("read");
    out
}

#[test]
fn a_form_post_reaches_the_route_and_a_json_post_still_works() {
    // Port 0: the OS picks the port when the child binds, and the child prints
    // the address it got. See `bound_addr`.
    let port = 0;
    let d = tmp("post");
    let errlog = d.join("stderr.log");
    let file = d.join("main.md");
    let src = format!(
        "---\nmidad: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:{port}\"]\n---\n\n```route:POST /greet\nlet b = get(req, \"body\");\nreturn respond(200, {{\"hello\": get(b, \"name\")}});\n```\n\n```route:POST /json\nlet b = get(req, \"body\");\nreturn respond(200, {{\"n\": get(b, \"n\")}});\n```\n"
    );
    std::fs::write(&file, src).expect("write");
    let child = Command::new(bin())
        .arg("run")
        .arg(&file)
        .arg("--listen")
        .arg(format!("127.0.0.1:{port}"))
        .stdout(Stdio::null())
        .stderr(Stdio::from(std::fs::File::create(&errlog).expect("log file")))
        .spawn()
        .expect("spawn");
    let _guard = Guard(child);
    let addr = bound_addr(&errlog);
    assert!(wait_ready(addr, Duration::from_secs(15)), "the server never accepted a connection");

    // What a browser sends for `<form method="post"><input name="name">`.
    let r = request(addr, "POST", "/greet", "application/x-www-form-urlencoded", "name=Ada+Lovelace");
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(r.contains("{\"hello\":\"Ada Lovelace\"}"), "{r}");

    // A JSON body is unchanged.
    let r = request(addr, "POST", "/json", "application/json", "{\"n\": 7}");
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(r.contains("{\"n\":7}"), "{r}");

    // A body the server cannot read says what it does read.
    let r = request(addr, "POST", "/json", "text/plain", "n=7");
    assert!(r.starts_with("HTTP/1.1 400"), "{r}");
    assert!(r.contains("application/x-www-form-urlencoded"), "{r}");
}

fn start(tag: &str, log: bool) -> (Guard, SocketAddr, PathBuf) {
    // Port 0, and the child says which port it got. See `bound_addr`.
    let port = 0;
    let d = tmp(tag);
    let file = d.join("main.md");
    let src = format!(
        "---\nmidad: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:{port}\"]\n---\n\n```route:GET /plain\nreturn respond(200, {{\"ok\": true}});\n```\n\n```route:GET /own\nreturn respond(200, \"x\", {{\"referrer-policy\": \"origin\"}});\n```\n"
    );
    std::fs::write(&file, src).expect("write");
    let errlog = d.join("stderr.log");
    let mut cmd = Command::new(bin());
    cmd.arg("run").arg(&file).arg("--listen").arg(format!("127.0.0.1:{port}")).stdout(Stdio::null());
    cmd.stderr(Stdio::from(std::fs::File::create(&errlog).expect("log file")));
    if log {
        cmd.env("MIDAD_REQUEST_LOG", "1");
    }
    let guard = Guard(cmd.spawn().expect("spawn"));
    let addr = bound_addr(&errlog);
    assert!(wait_ready(addr, Duration::from_secs(15)), "the server never accepted a connection");
    (guard, addr, errlog)
}

#[test]
fn responses_carry_security_headers_unless_the_route_sets_its_own() {
    let (_g, addr, _log) = start("hdr", false);
    let r = request(addr, "GET", "/plain", "text/plain", "").to_ascii_lowercase();
    assert!(r.contains("x-content-type-options: nosniff"), "{r}");
    assert!(r.contains("referrer-policy: no-referrer"), "{r}");
    assert!(r.contains("content-security-policy: default-src 'self'"), "a page midad renders forbids inline script: {r}");
    assert!(r.contains("frame-ancestors 'none'"), "{r}");
    let r = request(addr, "GET", "/own", "text/plain", "").to_ascii_lowercase();
    assert!(r.contains("referrer-policy: origin"), "{r}");
    assert!(!r.contains("referrer-policy: no-referrer"), "{r}");
    assert!(r.contains("content-security-policy: default-src 'self'"), "a route's own header must not cost it the policy: {r}");
    let r = request(addr, "GET", "/missing", "text/plain", "").to_ascii_lowercase();
    assert!(r.contains("x-content-type-options: nosniff"), "a 404 is hardened too: {r}");
    assert!(r.contains("content-security-policy:"), "a 404 is hardened too: {r}");
}

#[test]
fn the_request_log_is_off_by_default() {
    let (_g, addr, log) = start("lognone", false);
    let _ = request(addr, "GET", "/plain", "text/plain", "");
    std::thread::sleep(Duration::from_millis(200));
    let text = std::fs::read_to_string(log).expect("read log");
    assert!(!text.contains("GET /plain"), "{text}");
}

#[test]
fn the_request_log_has_method_path_status_time_and_id_and_no_query() {
    let (_g, addr, log) = start("logon", true);
    let r = request(addr, "GET", "/plain?token=secret123", "text/plain", "").to_ascii_lowercase();
    assert!(r.contains("x-request-id: mid-"), "{r}");
    // a caller's own id is kept when it is safe, and a hostile one is replaced
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).expect("timeout");
    s.write_all(format!("GET /plain HTTP/1.1\r\nHost: {addr}\r\nx-request-id: abc-123\r\nConnection: close\r\n\r\n").as_bytes()).expect("write");
    let mut out = String::new();
    s.read_to_string(&mut out).expect("read");
    assert!(out.to_ascii_lowercase().contains("x-request-id: abc-123"), "{out}");
    std::thread::sleep(Duration::from_millis(300));
    let text = std::fs::read_to_string(log).expect("read log");
    assert!(text.contains("GET /plain 200 "), "{text}");
    assert!(text.contains("id=abc-123"), "{text}");
    assert!(!text.contains("secret123"), "the query string must not be logged: {text}");
    assert!(!text.contains("token="), "{text}");
}

#[test]
fn head_runs_a_get_route_and_sends_no_body() {
    let (_g, addr, _log) = start("head", false);
    let r = request(addr, "HEAD", "/plain", "", "");
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(r.to_lowercase().contains("content-type: application/json"), "{r}");
    let body = r.split("\r\n\r\n").nth(1).unwrap_or("");
    assert!(body.is_empty(), "HEAD must not carry a body: {body:?}");
    let g = request(addr, "GET", "/plain", "", "");
    assert!(g.contains("\"ok\""), "{g}");
}

#[test]
fn a_malformed_or_oversized_query_is_a_400() {
    let (_g, addr, _log) = start("badq", false);
    for q in ["/plain?a=100%", "/plain?a=%zz", "/plain?a=%ff"] {
        let r = request(addr, "GET", q, "", "");
        assert!(r.starts_with("HTTP/1.1 400"), "{q}: {r}");
        assert!(r.contains("bad request"), "{q}: {r}");
    }
    let many: String = (0..200).map(|i| format!("k{i}=1")).collect::<Vec<_>>().join("&");
    let r = request(addr, "GET", &format!("/plain?{many}"), "", "");
    assert!(r.starts_with("HTTP/1.1 400"), "{r}");
    let long = format!("/plain?a={}", "x".repeat(9000));
    let r = request(addr, "GET", &long, "", "");
    assert!(r.starts_with("HTTP/1.1 400"), "{r}");
    let ok = request(addr, "GET", "/plain?a=%41&b=2", "", "");
    assert!(ok.starts_with("HTTP/1.1 200"), "{ok}");
}

#[test]
fn a_malformed_form_body_is_a_400() {
    let (_g, addr, _log) = start("badf", false);
    let r = request(addr, "POST", "/plain", "application/x-www-form-urlencoded", "a=100%");
    assert!(r.starts_with("HTTP/1.1 400"), "{r}");
}

/// A file handed over from the static directory is the site's own document. It
/// gets `nosniff` like everything else, but not the page policy: a policy that
/// forbids inline script could break a page midad did not write, and the marker
/// that says "this came from disk" must not reach the client.
#[test]
fn a_static_file_is_served_without_the_page_policy() {
    // Port 0, and the child says which port it got. See `bound_addr`.
    let port = 0;
    let d = tmp("static");
    let errlog = d.join("stderr.log");
    std::fs::create_dir_all(d.join("public")).expect("mkdir");
    std::fs::write(d.join("public/index.html"), "<h1>hi</h1><script>alert(1)</script>").expect("write");
    let file = d.join("main.md");
    let pubdir = d.join("public").display().to_string();
    let src = format!(
        "---\nmidad: \"0.1\"\nmodule: t\nstatic: \"{pubdir}\"\npermissions:\n  listen: [\"127.0.0.1:{port}\"]\n  fs_read: [\"{pubdir}/\"]\n---\n\n```route:GET /ping\nreturn respond(200, \"pong\");\n```\n"
    );
    std::fs::write(&file, src).expect("write");
    let child = Command::new(bin())
        .arg("run")
        .arg(&file)
        .arg("--listen")
        .arg(format!("127.0.0.1:{port}"))
        .stdout(Stdio::null())
        .stderr(Stdio::from(std::fs::File::create(&errlog).expect("log file")))
        .spawn()
        .expect("spawn");
    let guard = Guard(child);
    let addr = bound_addr(&errlog);
    assert!(wait_ready(addr, Duration::from_secs(15)), "the server never accepted a connection");
    let r = request(addr, "GET", "/index.html", "text/html", "").to_ascii_lowercase();
    assert!(r.starts_with("http/1.1 200"), "{r}");
    assert!(r.contains("x-content-type-options: nosniff"), "{r}");
    assert!(!r.contains("content-security-policy"), "a served file keeps its own policy: {r}");
    assert!(!r.contains("x-midad-static"), "the marker must not reach a client: {r}");
    // #52: no cache header and no validator are added, so an edit is visible on
    // the next request; a program that wants caching sets the header itself.
    assert!(!r.contains("cache-control"), "#52: a served file carries no cache header: {r}");
    assert!(!r.contains("etag"), "#52: a served file carries no validator: {r}");
    drop(guard);
}

/// #50: a `before` block is a route body's scope, so it can call an imported
/// module function, and the value it gets is that function's answer.
#[test]
fn a_before_block_calls_an_imported_function() {
    let port = 0;
    let d = tmp("before_import");
    let errlog = d.join("stderr.log");
    std::fs::create_dir_all(d.join("lib")).expect("mkdir");
    std::fs::write(
        d.join("lib/mw.md"),
        "---\nmidad: \"0.1\"\nmodule: mw\n---\n\n```fn\nfunction stamp(): string {\n  return \"stamped\";\n}\n```\n",
    )
    .expect("write");
    let file = d.join("main.md");
    let src = format!(
        "---\nmidad: \"0.1\"\nmodule: main\nimports: [\"./lib/mw.md\"]\npermissions:\n  listen: [\"127.0.0.1:{port}\"]\n---\n\n```before\nlet t = mw.stamp();\n```\n\n```route:GET /x\nreturn respond(200, t);\n```\n"
    );
    std::fs::write(&file, src).expect("write");
    let child = Command::new(bin())
        .arg("run")
        .arg(&file)
        .arg("--listen")
        .arg(format!("127.0.0.1:{port}"))
        .stdout(Stdio::null())
        .stderr(Stdio::from(std::fs::File::create(&errlog).expect("log file")))
        .spawn()
        .expect("spawn");
    let guard = Guard(child);
    let addr = bound_addr(&errlog);
    assert!(wait_ready(addr, Duration::from_secs(15)), "the server never accepted a connection");
    let r = request(addr, "GET", "/x", "text/plain", "");
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(r.contains("stamped"), "the before block should have called the imported function: {r}");
    drop(guard);
}

/// The same call resolves in all three places, which is the bug in #50: it
/// resolved in a route and a function and not in `before`.
#[test]
fn an_imported_call_resolves_in_before_a_route_and_a_function() {
    let d = tmp("before_three");
    std::fs::create_dir_all(d.join("lib")).expect("mkdir");
    std::fs::write(
        d.join("lib/mw.md"),
        "---\nmidad: \"0.1\"\nmodule: mw\n---\n\n```fn\nfunction stamp(): string {\n  return \"s\";\n}\n```\n",
    )
    .expect("write");
    let file = d.join("main.md");
    let src = "---\nmidad: \"0.1\"\nmodule: main\nimports: [\"./lib/mw.md\"]\npermissions:\n  listen: [\"127.0.0.1:8999\"]\n---\n\n```fn\nfunction go(): string {\n  return mw.stamp();\n}\n```\n\n```before\nlet t = mw.stamp();\n```\n\n```route:GET /x\nlet u = mw.stamp();\nreturn respond(200, u);\n```\n";
    std::fs::write(&file, src).expect("write");
    let out = Command::new(bin()).arg("check").arg(&file).output().expect("run check");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("E0242"), "an imported function should resolve in all three places:\n{err}");
    assert!(out.status.success(), "check failed:\n{err}");
}
