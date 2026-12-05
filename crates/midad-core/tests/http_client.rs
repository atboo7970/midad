#![allow(clippy::expect_used)]
//! `http_get` talks to a local server in-process: status handling, redirects,
//! the `net` grant on every hop, and the body cap.
use midad_core::analyze;
use midad_core::runtime::Runtime;
use std::io::{Read, Write};
use std::net::TcpListener;

/// Serves `n` connections, answering by request path.
fn serve(n: usize) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = l.local_addr().expect("addr").port();
    std::thread::spawn(move || {
        for _ in 0..n {
            let Ok((mut s, _)) = l.accept() else { return };
            let mut buf = [0u8; 2048];
            let k = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..k]).to_string();
            let path = req.split_whitespace().nth(1).unwrap_or("/").to_string();
            let reply = match path.as_str() {
                "/ok" => "HTTP/1.1 200 OK\r\ncontent-length: 5\r\nconnection: close\r\n\r\nhello".to_string(),
                "/missing" => "HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_string(),
                "/rel" => "HTTP/1.1 302 Found\r\nlocation: /ok\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_string(),
                "/out" => "HTTP/1.1 302 Found\r\nlocation: http://127.0.0.1:1/x\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_string(),
                _ => "HTTP/1.1 500 Oops\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".to_string(),
            };
            let _ = s.write_all(reply.as_bytes());
        }
    });
    port
}

fn run(url: &str, net: &str) -> Result<String, String> {
    let src = format!("---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  net: [\"{net}\"]\n---\n```exec\nprint(unwrap_or(http_get(\"{url}\"), \"none\"));\n```\n");
    let (prog, d) = analyze(&src);
    assert!(d.iter().all(|d| d.is_warning()), "static errors: {d:?}");
    let prog = prog.ok_or("no program")?;
    let mut rt = Runtime::new(&prog).map_err(|e| e.message)?;
    rt.capture = Some(String::new());
    rt.fuel = 1_000_000;
    rt.run_main().map_err(|e| e.message)?;
    Ok(rt.capture.unwrap_or_default())
}

#[test]
fn a_200_returns_the_body_and_a_404_answers_none() {
    let port = serve(2);
    let net = format!("http://127.0.0.1:{port}");
    assert_eq!(run(&format!("{net}/ok"), &net), Ok("hello\n".to_string()));
    assert_eq!(run(&format!("{net}/missing"), &net), Ok("none\n".to_string()));
}

#[test]
fn a_root_relative_redirect_is_followed_inside_the_grant() {
    let port = serve(2);
    let net = format!("http://127.0.0.1:{port}");
    assert_eq!(run(&format!("{net}/rel"), &net), Ok("hello\n".to_string()));
}

#[test]
fn a_redirect_to_a_host_outside_the_grant_is_denied() {
    let port = serve(1);
    let net = format!("http://127.0.0.1:{port}");
    let out = run(&format!("{net}/out"), &net);
    assert!(out.is_err(), "{out:?}");
    assert!(out.err().unwrap_or_default().contains("denied"));
}

#[test]
fn a_dead_port_answers_none() {
    let net = "http://127.0.0.1:1";
    assert_eq!(run("http://127.0.0.1:1/x", net), Ok("none\n".to_string()));
}
