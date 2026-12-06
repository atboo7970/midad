#![allow(clippy::expect_used)]
//! The two cheap attacks a server meets first: a client that sends half a
//! request and stops, and a client that opens connections until the box falls
//! over. Both are answered here: a header read timeout, and a connection
//! ceiling that answers 503 instead of queueing.
use std::io::{Read, Write};
use std::net::{TcpStream, SocketAddr};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_midad")
}

struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    let p = l.local_addr().expect("addr").port();
    drop(l);
    p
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

fn start(tag: &str, env: &[(&str, &str)]) -> (Guard, SocketAddr) {
    let port = free_port();
    let d: PathBuf = std::env::temp_dir().join(format!("midad-limits-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    let file = d.join("main.md");
    let src = format!(
        "---\nmidad: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:{port}\"]\n---\n\n```route:GET /ok\nreturn respond(200, {{\"ok\": true}});\n```\n"
    );
    std::fs::write(&file, src).expect("write");
    let mut cmd = Command::new(bin());
    cmd.arg("run").arg(&file).arg("--listen").arg(format!("127.0.0.1:{port}"));
    for (k, v) in env {
        cmd.env(k, v);
    }
    let child = cmd.stdout(Stdio::null()).stderr(Stdio::null()).spawn().expect("spawn");
    let guard = Guard(child);
    let addr: SocketAddr = format!("127.0.0.1:{port}").parse().expect("addr");
    assert!(wait_ready(addr, Duration::from_secs(15)), "the server never accepted a connection");
    (guard, addr)
}

fn get_ok(addr: SocketAddr) -> String {
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).expect("timeout");
    let req = format!("GET /ok HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).expect("write");
    let mut out = String::new();
    s.read_to_string(&mut out).expect("read");
    out
}

/// Half a request must not hold a socket forever: the connection is closed once
/// the header timeout passes, and the server keeps serving afterwards.
#[test]
fn a_half_sent_request_is_closed_by_the_header_timeout() {
    let (_g, addr) = start("slowloris", &[("MIDAD_HEADER_TIMEOUT_MS", "300")]);
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).expect("timeout");
    s.write_all(b"GET /ok HTTP/1.1\r\nHost: x\r\n").expect("partial write");
    let started = Instant::now();
    let mut buf = [0u8; 256];
    // Either the server answers (a 408) or it closes; both end the read.
    let _ = s.read(&mut buf);
    let waited = started.elapsed();
    assert!(waited < Duration::from_secs(5), "the connection was still open after {waited:?}");
    assert!(get_ok(addr).starts_with("HTTP/1.1 200"), "the server stopped serving");
}

/// Past the ceiling the next connection is told 503 at once, and the server is
/// still healthy when the idle ones go away.
#[test]
fn past_the_connection_ceiling_the_next_one_gets_503() {
    let (_g, addr) = start("ceiling", &[("MIDAD_MAX_CONNECTIONS", "2"), ("MIDAD_HEADER_TIMEOUT_MS", "20000")]);
    // The readiness probe opens and closes a connection; let its permit go back
    // before counting on two idle ones holding the whole ceiling.
    std::thread::sleep(Duration::from_millis(400));
    let mut idle = Vec::new();
    for _ in 0..2 {
        let s = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
        s.set_read_timeout(Some(Duration::from_secs(5))).expect("timeout");
        idle.push(s);
    }
    // Give the accept loop a moment to hand out both permits.
    std::thread::sleep(Duration::from_millis(300));
    let mut third = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).expect("connect");
    third.set_read_timeout(Some(Duration::from_secs(5))).expect("timeout");
    let req = format!("GET /ok HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    third.write_all(req.as_bytes()).expect("write");
    let mut out = String::new();
    let _ = third.read_to_string(&mut out);
    assert!(out.starts_with("HTTP/1.1 503"), "{out}");
    drop(idle);
    std::thread::sleep(Duration::from_millis(200));
    assert!(get_ok(addr).starts_with("HTTP/1.1 200"), "the server did not recover");
}
