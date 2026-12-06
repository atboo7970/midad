#![allow(clippy::expect_used)]
//! A route that calls out to a slow host degrades one request, not the server.
//!
//! `http_get` blocks, and it used to run while the request held its interpreter
//! slot with the deadline checked only between interpreter steps, so nothing
//! stopped it: a slow third party held the slot for the client's own 30 s
//! timeout, and a route that called back into the same server never returned.
//! The call now waits no longer than the request budget, so the slot comes back
//! and the rest of the server keeps answering.
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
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

/// A listener that accepts connections and never answers, the way a host that
/// has stopped responding behaves.
fn silent_host() -> (u16, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind silent host");
    let port = l.local_addr().expect("addr").port();
    let handle = std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in l.incoming() {
            if let Ok(s) = stream {
                held.push(s);
            }
            if held.len() > 8 {
                break;
            }
        }
        std::thread::sleep(Duration::from_secs(30));
    });
    (port, handle)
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

/// One GET, with the whole exchange bounded by `timeout`.
fn get(addr: SocketAddr, path: &str, timeout: Duration) -> Option<String> {
    let mut s = TcpStream::connect_timeout(&addr, timeout).ok()?;
    s.set_read_timeout(Some(timeout)).ok()?;
    s.set_write_timeout(Some(timeout)).ok()?;
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    Some(out)
}

fn start(tag: &str, src: &str) -> (Guard, SocketAddr) {
    // Port 0: the OS picks the port when the child binds, and the child prints
    // the address it got. See `bound_addr`.
    let port = 0;
    let d: PathBuf = std::env::temp_dir().join(format!("midad-httpget-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    let file = d.join("main.md");
    std::fs::write(&file, src.replace("PORT", &port.to_string())).expect("write");
    let errlog = d.join("stderr.log");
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
    (guard, addr)
}

#[test]
fn a_slow_host_holds_one_request_and_not_the_server() {
    let (slow_port, silent) = silent_host();
    let src = format!(
        "---\nmidad: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:PORT\"]\n  net: [\"http://127.0.0.1:{slow_port}\"]\n---\n\n```route:GET /slow\nreturn respond(200, unwrap_or(http_get(\"http://127.0.0.1:{slow_port}/x\"), \"none\"));\n```\n\n```route:GET /fast\nreturn respond(200, {{\"ok\": true}});\n```\n"
    );
    let (_guard, addr) = start("slow", &src);

    let stuck = std::thread::spawn(move || get(addr, "/slow", Duration::from_secs(12)));
    std::thread::sleep(Duration::from_millis(400));

    let fast_started = Instant::now();
    let fast = get(addr, "/fast", Duration::from_secs(6));
    let fast_took = fast_started.elapsed();
    assert!(fast.is_some(), "the server stopped answering while one route waited on a slow host");
    assert!(fast.unwrap_or_default().contains("ok"), "the other route answered the wrong thing");
    // The request budget is 2 s, so the slot comes back well inside this.
    assert!(fast_took < Duration::from_secs(5), "the unrelated route waited {fast_took:?}");

    let answered = stuck.join().expect("join the slow request");
    assert!(answered.is_some(), "the slow request never got an answer");
    drop(silent);
}

#[test]
fn a_route_that_calls_back_into_the_server_answers_instead_of_deadlocking() {
    let src = "---\nmidad: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:PORT\"]\n  net: [\"http://127.0.0.1:PORT\"]\n---\n\n```route:GET /go\nreturn respond(200, unwrap_or(http_get(\"http://127.0.0.1:PORT/redir\"), \"none\"));\n```\n\n```route:GET /redir\nreturn respond(200, \"redirected\");\n```\n";
    let (_guard, addr) = start("selfcall", src);

    let go = std::thread::spawn(move || get(addr, "/go", Duration::from_secs(12)));
    std::thread::sleep(Duration::from_millis(300));
    let other = get(addr, "/redir", Duration::from_secs(6));
    assert!(other.is_some(), "the server stopped answering while one route called itself");
    let answered = go.join().expect("join the self-call");
    assert!(answered.is_some(), "the self-call never got an answer");
}
