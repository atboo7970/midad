//! The same requests through the interpreter and through compiled handlers, over
//! a real socket, byte for byte. Needs `--features native-handlers` and a C
//! compiler; without either it does not build or skips.
#![cfg(all(feature = "native-handlers", unix))]
#![allow(clippy::expect_used)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn cc_available() -> bool {
    Command::new("cc").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

fn free_port() -> u16 {
    let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    l.local_addr().expect("addr").port()
}

struct Server {
    child: Child,
    port: u16,
    banner: String,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn start(src: &str, extra: &[&str], tag: &str) -> Server {
    // Port 0: the OS picks the port when the child binds, and the child prints
    // the address it got. Picking a port here and handing the number over leaves
    // a window in which something else binds it first, and the test then fails at
    // random with a connection refused that has nothing to do with the code under
    // test. See the same note in `serve_form.rs`.
    let port = 0;
    let dir = std::env::temp_dir().join(format!("midad-nh-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("app.md");
    std::fs::write(&file, src.replace("PORT", &port.to_string())).expect("write app");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_midad"));
    cmd.arg("run").arg(&file);
    for a in extra {
        cmd.arg(a);
    }
    let mut child = cmd.stdout(Stdio::null()).stderr(Stdio::piped()).spawn().expect("spawn midad");
    // The child's stderr is kept: it carries the line that names the bound
    // address, and it is what a failure has to show.
    let log = Arc::new(Mutex::new(String::new()));
    let sink = Arc::clone(&log);
    let mut pipe = child.stderr.take().expect("stderr");
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        while let Ok(n) = pipe.read(&mut buf) {
            if n == 0 {
                break;
            }
            sink.lock().expect("stderr log").push_str(&String::from_utf8_lossy(&buf[..n]));
        }
    });
    let started = Instant::now();
    let mut bound: Option<SocketAddr> = None;
    while started.elapsed() < Duration::from_secs(30) {
        let seen = log.lock().expect("stderr log").clone();
        if let Some(rest) = seen.split("listening on http://").nth(1) {
            if let Some(word) = rest.split_whitespace().next() {
                if let Ok(addr) = word.parse::<SocketAddr>() {
                    bound = Some(addr);
                    break;
                }
            }
        }
        if let Ok(Some(status)) = child.try_wait() {
            let err = log.lock().expect("stderr log").clone();
            panic!("midad exited early with {status}: {err}");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let addr = match bound {
        Some(addr) => addr,
        None => {
            let err = log.lock().expect("stderr log").clone();
            panic!("midad never said which address it bound; its stderr was: {err}")
        }
    };
    // the banner is the child's stderr, kept for a failing assertion to read
    let banner = log.lock().expect("stderr log").clone();
    Server { child, port: addr.port(), banner }
}

/// One request, one response, `date` removed: it is the only header that
/// differs between two runs.
fn http(port: u16, req: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(10))).expect("timeout");
    s.write_all(req.as_bytes()).expect("send");
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    out.lines().filter(|l| !l.to_ascii_lowercase().starts_with("date:")).collect::<Vec<_>>().join("\n")
}

const APP: &str = r#"---
midad: "0.1"
module: nh
permissions:
  listen: ["127.0.0.1:PORT"]
---
```fn
function show(req: map): map {
  let id = str(get(get(req, "params"), "id"));
  let q = str(get(get(req, "query"), "q"));
  let n = str(len(str(get(req, "body"))));
  return respond(200, id + "|" + q + "|" + n);
}
function items(req: map): map {
  return respond(201, {"ok": true, "n": 3, "xs": [1, 2, 3], "name": "a", "pi": 1.5, "nested": {"k": "v"}});
}
function boom(req: map): map {
  let z = len(str(get(req, "path"))) - len(str(get(req, "path")));
  return respond(200, str(idiv(10, z)));
}
function echo(req: map): map {
  return respond(200, get(req, "body"));
}
// The body's size without parsing it: the same number on both paths, and on
// the compiled path no parse happens at all because this program never names
// `body`.
function lenof(req: map): map {
  return respond(200, {"n": get(req, "body_len")});
}
function headers(req: map): map {
  return respond(200, "hi", {"x-made-by": "native", "content-type": "text/plain"});
}
function rich(req: map): map {
  let third = 10.0 / 3.0;
  let big = 1000000.0 * 1000000.0 * 1000000.0 * 1000.0;
  let small = 1.0 / 3000000.0;
  return respond(201, {"zeta": 1, "alpha": [1.5, 0.1, third, big, small, -0.0, "eé \"q\" \\ \n\t", true, false, {"b": 2, "a": "x", "": []}, []], "m": {}, "name": "漢字 </script>", "n": 0 - 9007199254740993});
}
function rich2(req: map): map {
  let third = 10.0 / 3.0;
  let xs = [];
  let i = 0;
  while i < 40 {
    push(xs, {"id": i, "k" + str(i): [third, 0.1, 1.5, 2.0, 0.0 - 7.25, 1000000.0 * 1000000.0 * 1000000.0 * 1000.0, 1.0 / 3000000.0], "s": "a\"b\\c\nd\te", "z": [true, false, {"b": 1, "a": {}}, []], "n": 0 - i});
    i = i + 1;
  }
  return respond(200, {"zeta": xs, "alpha": 0 - 9007199254740993, "m": {}, "e": ""});
}
function rest(req: map): map {
  return respond(200, {"rest": get(get(req, "params"), "*"), "ua": get(get(req, "headers"), "x-agent")});
}
function mutate(req: map): map {
  let r2 = put(req, "path", "changed");
  return respond(200, str(get(r2, "path")) + "|" + str(get(get(req, "query"), "q")));
}
```
```route:GET /links/:id show
```
```route:POST /items items
```
```route:GET /boom boom
```
```route:POST /echo echo
```
```route:POST /len lenof
```
```route:GET /headers headers
```
```route:GET /rich rich
```
```route:GET /rich2 rich2
```
```route:GET /files/* rest
```
```route:GET /mutate mutate
```
"#;

#[test]
fn compiled_handlers_answer_a_real_server_like_the_interpreter() {
    if !cc_available() {
        eprintln!("skipping: no C compiler on PATH");
        return;
    }
    let interp = start(APP, &["--no-native-handlers"], "i");
    let native = start(APP, &["--native-handlers"], "n");
    let reqs = [
        "GET /links/42?q=x HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "GET /links/a%20b?q=%C3%A9 HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "POST /items HTTP/1.1\r\nhost: t\r\nconnection: close\r\ncontent-type: application/json\r\ncontent-length: 7\r\n\r\n{\"a\":1}",
        "GET /boom HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "POST /echo HTTP/1.1\r\nhost: t\r\nconnection: close\r\ncontent-type: application/json\r\ncontent-length: 41\r\n\r\n{\"a\":[1,2.5,true,null,\"s\"],\"b\":{\"c\":\"d\"}}  ",
        "POST /echo HTTP/1.1\r\nhost: t\r\nconnection: close\r\ncontent-type: application/x-www-form-urlencoded\r\ncontent-length: 7\r\n\r\na=1&b=2",
        "POST /len HTTP/1.1\r\nhost: t\r\nconnection: close\r\ncontent-type: application/json\r\ncontent-length: 41\r\n\r\n{\"a\":[1,2.5,true,null,\"s\"],\"b\":{\"c\":\"d\"}}  ",
        "GET /headers HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "GET /files/a/b.txt HTTP/1.1\r\nhost: t\r\nx-agent: probe\r\nconnection: close\r\n\r\n",
        "GET /rich HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "GET /rich2 HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "GET /mutate?q=1 HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "GET /mutate?q=2 HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "GET /nope HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
        "DELETE /items HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n",
    ];
    for r in reqs {
        let want = http(interp.port, r);
        let got = http(native.port, r);
        assert!(!want.is_empty(), "no response from the interpreter for {r:?}");
        assert_eq!(got, want, "compiled handler and interpreter disagree on {r:?}");
    }
    // a trapped handler must not end the server: it answers the next request
    let after = http(native.port, reqs[0]);
    assert!(after.contains("42|x|4"), "server did not survive a handler error: {after}");
    // and the native server really is running compiled code
    let maps = std::fs::read_to_string(format!("/proc/{}/maps", native.child.id())).unwrap_or_default();
    if !maps.is_empty() {
        assert!(maps.contains("handlers.so"), "the handlers library is not mapped into the server");
    }
    let _ = &native.banner;
}

/// A program that serves gets compiled handlers without being asked: the flag
/// used to be opt-in, and a server that silently ran the interpreter was the
/// slow path nobody chose.
#[test]
fn the_default_serving_path_compiles_the_handlers() {
    if !cc_available() {
        eprintln!("skipping: no C compiler on PATH");
        return;
    }
    let default = start(APP, &[], "d");
    let maps = std::fs::read_to_string(format!("/proc/{}/maps", default.child.id())).unwrap_or_default();
    if !maps.is_empty() {
        assert!(maps.contains("handlers.so"), "the handlers library is not mapped into the default server");
    }
    let got = http(default.port, "GET /links/42?q=x HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n");
    assert!(got.contains("42|x|4"), "the default server did not answer through the compiled handler: {got}");
}

/// Run `midad run app.md --native-handlers` and return its exit status and stderr.
fn run_refused(src: &str, tag: &str) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("midad-nh-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("app.md");
    std::fs::write(&file, src.replace("PORT", &free_port().to_string())).expect("write app");
    let out = Command::new(env!("CARGO_BIN_EXE_midad"))
        .arg("run")
        .arg(&file)
        .arg("--native-handlers")
        .stdin(Stdio::null())
        .output()
        .expect("run midad");
    (out.status.success(), String::from_utf8_lossy(&out.stderr).to_string())
}

/// A native library has no permission table to check a computed path against,
/// so a `*` grant is refused by name instead of compiling unbounded access.
#[test]
fn a_wildcard_grant_is_refused_instead_of_widening_the_gate() {
    if !cc_available() {
        return;
    }
    let src = r#"---
midad: "0.1"
module: nh
permissions:
  listen: ["127.0.0.1:PORT"]
  fs_read: ["*"]
---
```fn
function show(req: map): map {
  let p = str(get(get(req, "query"), "f"));
  return respond(200, str(unwrap_or(read_file(p), "")));
}
```
```route:GET /f show
```
"#;
    let (ok, err) = run_refused(src, "wild");
    assert!(!ok, "a wildcard grant must not start a native server");
    assert!(err.contains("cannot enforce"), "unexpected refusal: {err}");
}

/// A literal path the program is granted reads the same through both paths; the
/// checker refuses one it is not granted before anything compiles.
#[test]
fn a_granted_literal_read_matches_and_an_ungranted_one_never_compiles() {
    if !cc_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("midad-nh-{}-data", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let data = dir.join("hello.txt");
    std::fs::write(&data, "from disk").expect("write data");
    let granted = format!(
        r#"---
midad: "0.1"
module: nh
permissions:
  listen: ["127.0.0.1:PORT"]
  fs_read: ["{p}"]
---
```fn
function show(req: map): map {{
  return respond(200, unwrap_or(read_file("{p}"), "missing"));
}}
```
```route:GET /f show
```
"#,
        p = data.display()
    );
    let interp = start(&granted, &["--no-native-handlers"], "fi");
    let native = start(&granted, &["--native-handlers"], "fn");
    let r = "GET /f HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n";
    let want = http(interp.port, r);
    assert!(want.contains("from disk"), "{want}");
    assert_eq!(http(native.port, r), want);

    let ungranted = granted.replace(&format!("fs_read: [\"{}\"]", data.display()), "fs_read: [\"/nowhere\"]");
    let (ok, err) = run_refused(&ungranted, "deny");
    assert!(!ok && err.contains("not permitted"), "an ungranted read must be a check error: {err}");
}

/// The grant table is fixed when the program starts, not re-resolved per call.
///
/// A grant's location is resolved once, at startup. If the check resolved it
/// again on every read, a link swapped after startup would silently move the
/// grant to a directory the program was never granted.
#[cfg(unix)]
#[test]
fn a_link_swapped_after_startup_is_denied() {
    if !cc_available() {
        eprintln!("skipping: no C compiler on PATH");
        return;
    }
    let dir = std::env::temp_dir().join(format!("midad-nh-{}-swap", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("real/data")).expect("real dir");
    std::fs::create_dir_all(dir.join("other/data")).expect("other dir");
    std::fs::write(dir.join("real/data/ok.txt"), "from the link").expect("write real");
    std::fs::write(dir.join("other/data/ok.txt"), "swapped in").expect("write other");
    std::os::unix::fs::symlink(dir.join("real"), dir.join("link")).expect("link");

    let granted = dir.join("link/data/ok.txt");
    let p = granted.to_str().expect("utf-8 path");
    let src = format!(
        r#"---
midad: "0.1"
module: nh
permissions:
  listen: ["127.0.0.1:PORT"]
  fs_read: ["{p}"]
---
```fn
function show(req: map): map {{
  return respond(200, unwrap_or(read_file("{p}"), "missing"));
}}
```
```route:GET /f show
```
"#
    );
    let native = start(&src, &["--native-handlers"], "swap");
    let r = "GET /f HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n";
    let first = http(native.port, r);
    assert!(first.contains("from the link"), "a granted read through a link must work: {first}");

    std::fs::remove_file(dir.join("link")).expect("unlink");
    std::os::unix::fs::symlink(dir.join("other"), dir.join("link")).expect("relink");
    let second = http(native.port, r);
    assert!(!second.contains("swapped in"), "the grant table followed the swapped link: {second}");
}

const BUDGET: &str = r#"---
midad: "0.1"
module: nhb
permissions:
  listen: ["127.0.0.1:PORT"]
---
```fn
function spin(req: map): map {
  let i = 0;
  while (true) {
    i = i + 1;
  }
  return respond(200, {"i": i});
}
function spin_continue(req: map): map {
  let i = 0;
  while (true) {
    i = i + 1;
    if (i > 0) {
      continue;
    }
  }
  return respond(200, {"i": i});
}
function work(req: map): map {
  let i = 0;
  let s = 0;
  while (i < 100000) {
    s = s + i;
    i = i + 1;
  }
  return respond(200, {"s": s});
}
function ok(req: map): map {
  return respond(200, "ok");
}
```
```route:GET /spin spin
```
```route:GET /spin2 spin_continue
```
```route:GET /work work
```
```route:GET /ok ok
```
"#;

/// A compiled handler that never returns is bounded by the same budget the
/// interpreter spends, and the server keeps answering: the request that spins
/// gets a 500 and the next request on the same server is served.
#[test]
fn a_spinning_compiled_handler_is_bounded_and_the_server_keeps_serving() {
    if !cc_available() {
        eprintln!("skipping: no C compiler on PATH");
        return;
    }
    let native = start(BUDGET, &["--native-handlers"], "spin");
    let get = |path: &str| format!("GET {path} HTTP/1.1\r\nhost: t\r\nconnection: close\r\n\r\n");

    for path in ["/spin", "/spin2"] {
        let spun = http(native.port, &get(path));
        assert!(spun.starts_with("HTTP/1.1 500"), "{path} was not bounded: {spun}");
        assert!(
            spun.contains("step budget exhausted"),
            "{path} did not report the budget: {spun}"
        );
        let after = http(native.port, &get("/ok"));
        assert!(after.starts_with("HTTP/1.1 200") && after.contains("ok"), "the server stopped serving after {path}: {after}");
    }

    // A loop that ends well inside the budget still answers, with the number the
    // interpreter gives: the tick must not refuse real work.
    let interp = start(BUDGET, &["--no-native-handlers"], "spini");
    let want = http(interp.port, &get("/work"));
    let got = http(native.port, &get("/work"));
    assert!(want.contains("4999950000"), "the interpreter got the loop wrong: {want}");
    assert_eq!(got, want, "a bounded loop answers differently when compiled");
}
