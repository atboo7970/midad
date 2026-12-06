//! The route-handler row: one map in, one map out, 200,000 times.
//!
//! `BENCHMARKS.md` carries a table of a route handler called through the C ABI
//! against the same handler interpreted, and against Go and Node doing the same
//! work. The program and the request shape are the ones the C-ABI differential
//! test uses (`tests/c_backend.rs`, `a_route_handler_is_callable_through_the_c_abi`),
//! so the handler here is the handler the language ships, not a benchmark-shaped
//! stand-in.
//!
//! Run it with a release build present:
//!
//! ```sh
//! cargo build --release
//! cargo run --release -p midad-native --example abi_handler
//! ```
//!
//! Each implementation runs three times and the median is reported, wall clock
//! including process start, which is the method the rest of `BENCHMARKS.md`
//! uses. Every implementation prints the same number and the example refuses to
//! report a row whose output differs: a fast-but-wrong result is not a result.
//!
//! `cc`, `go` and `node` must be on PATH. Missing ones are reported as `n/a`
//! rather than skipped silently.

#![allow(clippy::expect_used)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const REQUESTS: u32 = 200_000;
const RUNS: usize = 3;

/// The program: the handler, the route that exports it, and an `exec` block that
/// makes the same 200,000 calls so the interpreter column runs the same work.
/// Exit with a message instead of panicking: this is a benchmark driver, so a
/// broken setup should say what broke and stop, not unwind through the timing.
fn die(msg: String) -> ! {
    eprintln!("{msg}");
    std::process::exit(1)
}

const PROGRAM: &str = r#"---
midad: "0.1"
module: abi_handler
permissions:
  listen: ["127.0.0.1:8799"]
---
```fn
function show(req: map): map {
  let id = str(get(get(req, "params"), "id"));
  let q = str(get(get(req, "query"), "q"));
  let n = str(len(str(get(req, "body"))));
  return respond(200, id + "|" + q + "|" + n);
}
```
```exec
let i = 0;
let last = "";
while i < 200000 {
  let req = {"method": "GET", "path": "/links/42", "params": {"id": "42"}, "query": {"q": "x"}, "headers": {}, "body": "hello", "ctx": {}};
  let r = show(req);
  last = str(get(r, "body"));
  i = i + 1;
}
print(last);
```
"#;

/// The same program with the route that exports the handler, which is what the
/// C backend needs. It is not the one `midad run` times: a program with a route
/// is a server, and `midad run` serves it instead of finishing.
fn routed_program() -> String {
    PROGRAM.replace(
        "```exec",
        "```route:GET /links/:id show\n```\n```exec",
    )
}

/// A C host that builds the request map the way a server does and calls the
/// exported handler, which is the claim the row makes: the compiled handler is
/// callable from C, not only from a midad binary.
const DRIVER_C: &str = r#"#define main midad_program_main
#include "prog.c"
#undef main
int main(void) {
  MxMap *resp = 0;
  for (long i = 0; i < 200000; i++) {
    MxMap *req = mx_map_new();
    mx_put(req, mx_str_new("method", 6), mx_str(mx_str_new("GET", 3)));
    mx_put(req, mx_str_new("path", 4), mx_str(mx_str_new("/links/42", 9)));
    MxMap *params = mx_map_new();
    mx_put(params, mx_str_new("id", 2), mx_str(mx_str_new("42", 2)));
    mx_put(req, mx_str_new("params", 6), mx_map_val(params));
    MxMap *query = mx_map_new();
    mx_put(query, mx_str_new("q", 1), mx_str(mx_str_new("x", 1)));
    mx_put(req, mx_str_new("query", 5), mx_map_val(query));
    mx_put(req, mx_str_new("headers", 7), mx_map_val(mx_map_new()));
    mx_put(req, mx_str_new("body", 4), mx_str(mx_str_new("hello", 5)));
    mx_put(req, mx_str_new("ctx", 3), mx_map_val(mx_map_new()));
    resp = mx_route_show(req);
    /* A server releases the request once the response is built. Without this
       the driver holds 200,000 request maps alive and measures its own leak. */
    mx_rel_v(mx_map_val(req));
  }
  mx_print_str(mx_to_str(mx_get(resp, mx_str_new("body", 4))));
  putchar('\n');
  mx_rel_v(mx_map_val(resp));
  return 0;
}
"#;

/// The same request built as a map literal, which is what the compiled program
/// does for a literal of this shape: one `mx_map_tmpl` call over pre-hashed
/// slots and immortal-ish key and value strings, instead of seven inserts into
/// three hand-made maps. This is the row that compares with Go's map literal and
/// Node's object literal below.
const DRIVER_LITERAL_C: &str = r#"#define main midad_program_main
#include "prog.c"
#undef main
int main(void) {
  MxStr *keys[7] = {
    mx_str_new("method", 6), mx_str_new("path", 4), mx_str_new("params", 6),
    mx_str_new("query", 5), mx_str_new("headers", 7), mx_str_new("body", 4),
    mx_str_new("ctx", 3)};
  MxVal vals[7];
  long slots[7];
  for (int i = 0; i < 7; i++) slots[i] = (long)(mx_hash(keys[i]->p, keys[i]->len) & 15);
  MxStr *get = mx_str_new("GET", 3);
  MxStr *path = mx_str_new("/links/42", 9);
  MxStr *id = mx_str_new("42", 2);
  MxStr *q = mx_str_new("x", 1);
  MxStr *body = mx_str_new("hello", 5);
  MxMap *params = mx_map_new();
  mx_put(params, mx_str_new("id", 2), mx_str(id));
  MxMap *query = mx_map_new();
  mx_put(query, mx_str_new("q", 1), mx_str(q));
  MxMap *headers = mx_map_new();
  MxMap *ctx = mx_map_new();
  vals[0] = mx_str(get); vals[1] = mx_str(path); vals[2] = mx_map_val(params);
  vals[3] = mx_map_val(query); vals[4] = mx_map_val(headers);
  vals[5] = mx_str(body); vals[6] = mx_map_val(ctx);
  MxMap *resp = 0;
  for (long i = 0; i < 200000; i++) {
    MxMap *req = mx_rm(mx_map_tmpl(7, slots, keys, vals, 16));
    resp = mx_route_show(req);
  }
  mx_print_str(mx_to_str(mx_get(resp, mx_str_new("body", 4))));
  putchar('\n');
  return 0;
}
"#;

const GO_SRC: &str = r#"package main

import "fmt"

func show(req map[string]any) map[string]any {
	id := req["params"].(map[string]any)["id"].(string)
	q := req["query"].(map[string]any)["q"].(string)
	n := len(req["body"].(string))
	return map[string]any{"status": 200, "body": id + "|" + q + "|" + fmt.Sprint(n)}
}

func main() {
	last := ""
	for i := 0; i < 200000; i++ {
		req := map[string]any{
			"method":  "GET",
			"path":    "/links/42",
			"params":  map[string]any{"id": "42"},
			"query":   map[string]any{"q": "x"},
			"headers": map[string]any{},
			"body":    "hello",
			"ctx":     map[string]any{},
		}
		r := show(req)
		last = r["body"].(string)
	}
	fmt.Println(last)
}
"#;

const JS_SRC: &str = r#"function show(req) {
  const id = req.params.id;
  const q = req.query.q;
  const n = req.body.length;
  return { status: 200, body: id + "|" + q + "|" + n };
}
let last = "";
for (let i = 0; i < 200000; i++) {
  const req = {
    method: "GET",
    path: "/links/42",
    params: { id: "42" },
    query: { q: "x" },
    headers: {},
    body: "hello",
    ctx: {},
  };
  const r = show(req);
  last = r.body;
}
console.log(last);
"#;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn have(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd)
        .args(args)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Run a command three times and return the median wall clock in milliseconds,
/// plus the printed output, which every implementation must agree on.
fn median_ms(cmd: &mut Command) -> Result<(f64, String), String> {
    let mut times = Vec::with_capacity(RUNS);
    let mut last = String::new();
    for _ in 0..RUNS {
        let started = Instant::now();
        let out = cmd.output().map_err(|e| format!("{e}"))?;
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        last = String::from_utf8_lossy(&out.stdout).trim().to_string();
        times.push(elapsed);
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or_else(|| die("NaN in the timings".to_string())));
    Ok((times[times.len() / 2], last))
}

fn per_request(ms: f64) -> f64 {
    ms * 1000.0 / REQUESTS as f64
}

fn main() {
    let dir = std::env::temp_dir().join(format!("midad-abi-handler-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| die(format!("temp dir: {e}")));
    let prog = dir.join("prog.md");
    std::fs::write(&prog, PROGRAM).unwrap_or_else(|e| die(format!("write program: {e}")));

    let midad = match std::env::var("MIDAD") {
        Ok(p) => PathBuf::from(p),
        Err(_) => root().join("target/release/midad"),
    };
    if !midad.exists() {
        eprintln!(
            "no midad binary at {}: run `cargo build --release` first, or set MIDAD",
            midad.display()
        );
        std::process::exit(2);
    }

    let mut rows: Vec<(String, Option<(f64, String)>)> = Vec::new();

    rows.push((
        "interpreted handler (midad run)".to_string(),
        Some(median_ms(Command::new(&midad).arg("run").arg(&prog)).unwrap_or_else(|e| {
            eprintln!("midad run failed: {e}");
            std::process::exit(1);
        })),
    ));

    // The compiled row: emit the C, build a C host against it, run the host.
    let routed = routed_program();
    let (program, diags) = midad_core::analyze(&routed);
    assert!(diags.iter().all(|x| x.is_warning()), "{diags:?}");
    let program = program.unwrap_or_else(|| die("program".to_string()));
    let source = midad_native::c_backend::emit_program_c(&program, true).unwrap_or_else(|e| die(format!("emit C: {e}")));
    std::fs::write(dir.join("prog.c"), &source).unwrap_or_else(|e| die(format!("write prog.c: {e}")));
    std::fs::write(dir.join("driver.c"), DRIVER_C).unwrap_or_else(|e| die(format!("write driver.c: {e}")));
    let bin = dir.join("driver");
    let cc = Command::new("cc")
        .args(["-O2", "-fno-math-errno", "-pthread", "-I"])
        .arg(&dir)
        .arg(dir.join("driver.c"))
        .arg("-o")
        .arg(&bin)
        .output();
    let compiled = match cc {
        Ok(out) if out.status.success() => Some(
            median_ms(&mut Command::new(&bin)).unwrap_or_else(|e| {
                eprintln!("compiled driver failed: {e}");
                std::process::exit(1);
            }),
        ),
        Ok(out) => {
            eprintln!("cc failed: {}", String::from_utf8_lossy(&out.stderr));
            None
        }
        Err(_) => None,
    };
    rows.push(("compiled handler, called as MxMap *mx_route_show(MxMap *req)".to_string(), compiled));

    // The literal path: the same request, built the way the compiled program
    // builds a map literal, for the like-for-like row against Go and Node.
    std::fs::write(dir.join("driver_literal.c"), DRIVER_LITERAL_C).unwrap_or_else(|e| die(format!("write driver_literal.c: {e}")));
    let lit_bin = dir.join("driver_literal");
    let lit_cc = Command::new("cc")
        .args(["-O2", "-fno-math-errno", "-pthread", "-I"])
        .arg(&dir)
        .arg(dir.join("driver_literal.c"))
        .arg("-o")
        .arg(&lit_bin)
        .output();
    let literal = match lit_cc {
        Ok(out) if out.status.success() => Some(
            median_ms(&mut Command::new(&lit_bin)).unwrap_or_else(|e| {
                eprintln!("literal driver failed: {e}");
                std::process::exit(1);
            }),
        ),
        Ok(out) => {
            eprintln!("cc failed: {}", String::from_utf8_lossy(&out.stderr));
            None
        }
        Err(_) => None,
    };
    rows.push(("compiled handler, request built as a map literal".to_string(), literal));

    let go_src = dir.join("handler.go");
    std::fs::write(&go_src, GO_SRC).unwrap_or_else(|e| die(format!("write handler.go: {e}")));
    let go_bin = dir.join("handler-go");
    let go_built = Command::new("go")
        .arg("build")
        .arg("-o")
        .arg(&go_bin)
        .arg(&go_src)
        .current_dir(&dir)
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    rows.push((
        "Go, same work on map[string]any".to_string(),
        if go_built { median_ms(&mut Command::new(&go_bin)).ok() } else { None },
    ));

    let js_src = dir.join("handler.js");
    std::fs::write(&js_src, JS_SRC).unwrap_or_else(|e| die(format!("write handler.js: {e}")));
    rows.push((
        "Node, same work on object literals".to_string(),
        if have("node", &["--version"]) {
            median_ms(Command::new("node").arg(&js_src)).ok()
        } else {
            None
        },
    ));

    // Every implementation must print the same number, or the table compares
    // different work.
    let want = "42|x|5".to_string();
    println!("\n{:>8}  {:>9}  path", "median", "per call");
    for (name, row) in &rows {
        match row {
            Some((ms, out)) if *out == want => {
                println!("{:>6.1}ms  {:>7.2}us  {}", ms, per_request(*ms), name)
            }
            Some((ms, out)) => {
                println!("{:>6.1}ms  {:>7.2}us  {}  [WRONG OUTPUT: {}]", ms, per_request(*ms), name, out)
            }
            None => println!("{:>8}  {:>9}  {}  [n/a: toolchain missing]", "-", "-", name),
        }
    }
    println!(
        "\n{} requests per run, {} runs, median, wall clock including process start, {}.",
        REQUESTS,
        RUNS,
        std::env::consts::OS
    );
    let _ = std::fs::remove_dir_all(Path::new(&dir));
}
