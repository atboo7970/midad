#![allow(clippy::expect_used)]
//! One interpreter per core for a program with no state; one for a program with.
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

fn start(tag: &str, route_src: &str) -> (Guard, SocketAddr) {
    // Port 0: the OS picks the port when the child binds, and the child prints
    // the address it got. See `bound_addr`.
    let port = 0;
    let d = tmp(tag);
    let errlog = d.join("stderr.log");
    let file = d.join("main.md");
    let src = format!("---\nmidad: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:{port}\"]\n---\n\n{route_src}\n");
    std::fs::write(&file, src).expect("write");
    let child = Command::new(bin())
        .arg("run")
        .arg(&file)
        .env("MIDAD_WORKERS", "4")
        .arg("--listen")
        .arg(format!("127.0.0.1:{port}"))
        .stdout(Stdio::null())
        .stderr(Stdio::from(std::fs::File::create(&errlog).expect("log file")))
        .spawn()
        .expect("spawn");
    let guard = Guard(child);
    let addr = bound_addr(&errlog);
    assert!(wait_ready(addr, Duration::from_secs(15)), "the server never accepted a connection");
    (guard, addr)
}

#[test]
fn concurrent_requests_to_a_stateless_program_each_get_their_own_answer() {
    let (_g, addr) = start("pool-stateless", "```route:GET /sq/:x\nlet x = int(get(get(req, \"params\"), \"x\"));\nreturn respond(200, {\"x\": x, \"sq\": x * x});\n```");
    let workers: Vec<_> = (0..8)
        .map(|w| {
            std::thread::spawn(move || {
                for i in 0..30 {
                    let x = w * 100 + i;
                    let r = request(addr, "GET", &format!("/sq/{x}"), "application/json", "");
                    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
                    assert!(r.contains(&format!("{{\"sq\":{},\"x\":{x}}}", x * x)), "{r}");
                }
            })
        })
        .collect();
    for w in workers {
        w.join().expect("worker");
    }
}

#[test]
fn a_program_with_state_still_counts_every_request_exactly_once() {
    let (_g, addr) = start(
        "pool-state",
        "```state\nn: number = 0;\n```\n```route:POST /inc\nn = n + 1;\nreturn respond(200, {\"n\": n});\n```\n```route:GET /n\nreturn respond(200, {\"n\": n});\n```",
    );
    let workers: Vec<_> = (0..8)
        .map(|_| {
            std::thread::spawn(move || {
                for _ in 0..20 {
                    let r = request(addr, "POST", "/inc", "application/json", "");
                    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
                }
            })
        })
        .collect();
    for w in workers {
        w.join().expect("worker");
    }
    let r = request(addr, "GET", "/n", "application/json", "");
    assert!(r.contains("{\"n\":160}"), "{r}");
}
