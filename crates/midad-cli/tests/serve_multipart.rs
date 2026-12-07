#![allow(clippy::expect_used)]
//! Multipart uploads: a photo arrives, is written where the program says, and
//! comes back byte for byte.
//!
//! Four things this holds down, because each one is a way the feature could be
//! wrong without anybody noticing:
//!
//! 1. A file part's bytes reach a path the program names, and the bytes that
//!    come back are the bytes that went in. A handle that quietly carried the
//!    wrong part would still look like a working upload from the route's side.
//! 2. A body whose delimiter disagrees with the boundary in the header is a
//!    400, not a 200 with a truncated file and not a JSON parse error.
//! 3. A handle is valid only inside the request that produced it. Reusing one
//!    in the next request must fail rather than write the previous request's
//!    bytes.
//! 4. `upload` outside the program's `fs_write` grant is refused by name, the
//!    same way `fs.write` is, so the message says which grant is missing.
use std::io::{Read, Write};
use std::net::{TcpStream, SocketAddr};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_midad")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("midad-upload-{}-{}", std::process::id(), tag));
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

/// One request whose body is raw bytes, because a multipart body is not text.
fn request_bytes(addr: SocketAddr, method: &str, path: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).expect("timeout");
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).expect("write head");
    s.write_all(body).expect("write body");
    let mut out = Vec::new();
    s.read_to_end(&mut out).expect("read");
    out
}

fn status_of(response: &[u8]) -> u16 {
    let text = String::from_utf8_lossy(response);
    text.split_whitespace().nth(1).and_then(|s| s.parse().ok()).expect("a status line")
}

fn body_of(response: &[u8]) -> Vec<u8> {
    let text = response;
    let at = text.windows(4).position(|w| w == b"\r\n\r\n").expect("a header block");
    text[at + 4..].to_vec()
}

/// A multipart body with one file part and one text field, built the way a
/// browser builds it.
fn multipart_body(boundary: &str, field: &str, filename: &str, content_type: &str, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    out.extend_from_slice(
        format!("Content-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\n").as_bytes(),
    );
    out.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
    out.extend_from_slice(bytes);
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    out.extend_from_slice(b"Content-Disposition: form-data; name=\"caption\"\r\n\r\n");
    out.extend_from_slice(b"a caption");
    out.extend_from_slice(b"\r\n");
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    out
}

/// A tiny program that takes one upload and serves it back from `public/`.
fn upload_program(dir: &std::path::Path, write_dir: &std::path::Path) -> PathBuf {
    let program = dir.join("app.md");
    let source = format!(
        r#"---
midad: "0.1"
module: app
permissions:
  listen: ["127.0.0.1:0"]
  fs_write: ["{}/"]
---

# Upload

```route:POST /upload
let body = get(req, "body");
let photo = get(body, "photo");
let part = int_or(str(get(photo, "part")), 0);
let name = str(get(photo, "filename"));
let ok = upload(part, "{}/" + name);
if (not ok) {{
  return respond(500, {{"error": "the write failed"}});
}}
return respond(201, {{"name": name, "caption": str(get(body, "caption")), "size": get(photo, "size")}});
```

```route:POST /escape
let body = get(req, "body");
let photo = get(body, "photo");
let part = int_or(str(get(photo, "part")), 0);
// Computed on purpose: a literal path outside the grant is a static error, the
// same way it is for fs.write, and this test is about the run-time refusal.
let ok = upload(part, "/etc/" + "midad-should-never-write-here");
return respond(201, {{"ok": ok}});
```

```route:POST /reuse
let body = get(req, "body");
// Takes a handle from the body and tries to write it, which is what a client
// sending a number it kept from an earlier response would do.
let part = int_or(str(get(body, "part")), 0);
let ok = upload(part, "{}/reused.bin");
return respond(201, {{"ok": ok}});
```
"#,
        write_dir.display(),
        write_dir.display(),
        write_dir.display()
    );
    std::fs::write(&program, source).expect("write program");
    program
}

fn serve(program: &std::path::Path, log: &std::path::Path) -> (Guard, SocketAddr) {
    let stderr = std::fs::File::create(log).expect("log");
    let child = Command::new(bin())
        .arg("run")
        .arg(program)
        .stderr(Stdio::from(stderr))
        .stdout(Stdio::null())
        .spawn()
        .expect("spawn midad run");
    let guard = Guard(child);
    let addr = bound_addr(log);
    assert!(wait_ready(addr, Duration::from_secs(10)), "the server never accepted a connection");
    (guard, addr)
}

#[test]
fn a_photo_arrives_and_comes_back_byte_for_byte() {
    let dir = tmp("roundtrip");
    let write_dir = dir.join("public");
    std::fs::create_dir_all(&write_dir).expect("public dir");
    let program = upload_program(&dir, &write_dir);
    let log = dir.join("stderr.log");
    let (_guard, addr) = serve(&program, &log);

    // Not valid UTF-8 on purpose: a JPEG header's first bytes are fine as text,
    // but the payload is not, and a feature that only carries text would pass a
    // text-only test and fail the first real photo.
    let bytes: Vec<u8> = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, 0x4A, 0x46, 0x49, 0x46, 0x80, 0xFE];
    let body = multipart_body("----midadBoundary", "photo", "cat.jpg", "image/jpeg", &bytes);
    let response = request_bytes(addr, "POST", "/upload", "multipart/form-data; boundary=----midadBoundary", &body);
    assert_eq!(status_of(&response), 201, "body was {}", String::from_utf8_lossy(&response));

    let written = std::fs::read(write_dir.join("cat.jpg")).expect("the upload wrote cat.jpg");
    assert_eq!(written, bytes, "the bytes on disk are not the bytes that were sent");

    let answer = String::from_utf8_lossy(&body_of(&response)).to_string();
    assert!(answer.contains("\"caption\":\"a caption\""), "the text field did not reach the body map: {answer}");
    assert!(answer.contains(&format!("\"size\":{}", bytes.len())), "the size is not the part's: {answer}");
}

#[test]
fn a_boundary_that_disagrees_with_the_body_is_a_400() {
    let dir = tmp("boundary");
    let write_dir = dir.join("public");
    std::fs::create_dir_all(&write_dir).expect("public dir");
    let program = upload_program(&dir, &write_dir);
    let log = dir.join("stderr.log");
    let (_guard, addr) = serve(&program, &log);

    // The header names one boundary and the body delimits with another.
    let body = multipart_body("----someOtherBoundary", "photo", "cat.jpg", "image/jpeg", b"junk");
    let response = request_bytes(addr, "POST", "/upload", "multipart/form-data; boundary=----midadBoundary", &body);
    assert_eq!(
        status_of(&response),
        400,
        "a body with no delimiter for the declared boundary must be a 400, body was {}",
        String::from_utf8_lossy(&response)
    );
    assert!(
        !write_dir.join("cat.jpg").exists(),
        "a rejected body wrote a file anyway"
    );
}

#[test]
fn a_handle_from_another_request_is_refused() {
    let dir = tmp("handle");
    let write_dir = dir.join("public");
    std::fs::create_dir_all(&write_dir).expect("public dir");
    let program = upload_program(&dir, &write_dir);
    let log = dir.join("stderr.log");
    let (_guard, addr) = serve(&program, &log);

    // The first request uploads, so its handle is spent by the time it answers.
    let body = multipart_body("----b1", "photo", "first.jpg", "image/jpeg", b"first");
    let first = request_bytes(addr, "POST", "/upload", "multipart/form-data; boundary=----b1", &body);
    assert_eq!(status_of(&first), 201, "the first upload failed: {}", String::from_utf8_lossy(&first));

    // A second request that sends a bare number as the part: whatever the first
    // request's handle was, it must not name a part in this one.
    let mut reused = 1;
    while reused < 64 {
        let answer = request_bytes(
            addr,
            "POST",
            "/reuse",
            "application/json",
            format!("{{\"part\":{reused}}}").as_bytes(),
        );
        assert_ne!(
            status_of(&answer),
            201,
            "handle {reused} written from a request that never carried it: {}",
            String::from_utf8_lossy(&answer)
        );
        reused += 1;
    }
    assert!(!write_dir.join("reused.bin").exists(), "a stale handle wrote a file");
}

#[test]
fn upload_outside_the_grant_is_refused_by_name() {
    let dir = tmp("grant");
    let write_dir = dir.join("public");
    std::fs::create_dir_all(&write_dir).expect("public dir");
    let program = upload_program(&dir, &write_dir);
    let log = dir.join("stderr.log");
    let (_guard, addr) = serve(&program, &log);

    let body = multipart_body("----b2", "photo", "cat.jpg", "image/jpeg", b"jpegbytes");
    let response = request_bytes(addr, "POST", "/escape", "multipart/form-data; boundary=----b2", &body);
    let text = String::from_utf8_lossy(&response).to_string();
    assert_eq!(status_of(&response), 500, "an unpermitted write must fail, body was {text}");
    assert!(
        text.contains("fs_write"),
        "the refusal must name the grant that is missing, and it said: {text}"
    );
    assert!(
        !std::path::Path::new("/etc/midad-should-never-write-here").exists(),
        "the file was written outside the grant"
    );
}
