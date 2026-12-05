use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Incoming;
use hyper::header;
use hyper::service::service_fn;
use hyper::StatusCode;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use midad_core::runtime::{Key, Runtime, Value};
use std::collections::BTreeMap;
use std::convert::Infallible;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The interpreters that answer requests. A program with no `state:` keeps
/// nothing between requests, so any number of identical interpreters can
/// answer at once (one per core); a program with state has exactly one, which
/// is the only way every request sees the same state.
pub struct Pool {
    slots: Vec<tokio::sync::Mutex<Runtime<'static>>>,
    next: std::sync::atomic::AtomicUsize,
}

impl Pool {
    fn try_lock(&self) -> Option<tokio::sync::MutexGuard<'_, Runtime<'static>>> {
        let n = self.slots.len();
        let start = self.next.fetch_add(1, Ordering::Relaxed);
        (0..n).find_map(|i| self.slots[(start + i) % n].try_lock().ok())
    }
}

type Shared = Arc<Pool>;
type Reply = Response<Full<Bytes>>;

const REQUEST_FUEL: u64 = 50_000_000;
/// How long one request may hold the runtime.
const REQUEST_BUDGET: Duration = Duration::from_secs(2);
/// How long a request may wait for the runtime before it is refused.
const QUEUE_WAIT: Duration = Duration::from_secs(5);
/// A handler slower than this means the program does real work, so requests go
/// back through the blocking pool: a slow route must not hold the only worker.
const SLOW_HANDLER: Duration = Duration::from_millis(1);
/// How many requests keep using the pool after a slow handler was seen.
const SLOW_COOLDOWN: u32 = 1000;

fn pct_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let h = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok());
                match h {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn json_response(status: u16, body: &Value) -> Reply {
    json_text_response(status, body.to_json_string())
}

fn json_text_response(status: u16, text: String) -> Reply {
    let mut r = Response::new(Full::new(Bytes::from(text)));
    *r.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    r.headers_mut().insert(header::CONTENT_TYPE, header::HeaderValue::from_static("application/json"));
    r
}

/// The JSON body for a request the server could not run.
fn error_response(code: u16) -> Reply {
    let msg = if code == 503 { "server busy" } else { "route failed" };
    json_response(code, &Value::Map(Arc::new(BTreeMap::from([("error".into(), Value::Str(msg.to_string()))]))))
}

fn text_response(status: u16, body: Bytes, content_type: &'static str) -> Reply {
    let mut r = Response::new(Full::new(body));
    *r.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    r.headers_mut().insert(header::CONTENT_TYPE, header::HeaderValue::from_static(content_type));
    r
}

/// An HTML form's body (`application/x-www-form-urlencoded`) as a map.
///
/// Without this a form submission had nowhere to go: every non-empty body was
/// parsed as JSON, so a plain `<form method="post">` answered 400 "invalid JSON
/// body". A repeated name keeps the last value, the same rule the query string
/// uses, and a name with no `=` is an empty string, as in the query string.
fn form_body(bytes: &[u8]) -> Value {
    let text = String::from_utf8_lossy(bytes);
    let mut m = BTreeMap::new();
    for kv in text.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        m.insert(Key::from(pct_decode(k)), Value::Str(pct_decode(v)));
    }
    Value::Map(Arc::new(m))
}

/// The media type of a `content-type` header, lowercased and without its
/// parameters: `application/x-www-form-urlencoded; charset=utf-8` is a form.
fn media_type(headers: &BTreeMap<Key, Value>) -> String {
    match headers.get("content-type") {
        Some(Value::Str(s)) => s.split(';').next().unwrap_or("").trim().to_ascii_lowercase(),
        _ => String::new(),
    }
}

async fn handler(state: AppState, req: Request<Incoming>) -> Reply {
    let rt: Shared = state.rt.clone();
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let mut query = BTreeMap::new();
    if let Some(q) = req.uri().query() {
        for kv in q.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            query.insert(Key::from(pct_decode(k)), Value::Str(pct_decode(v)));
        }
    }
    let mut headers = BTreeMap::new();
    for (k, v) in req.headers().iter() {
        if let Ok(v) = v.to_str() {
            headers.insert(Key::from(k.as_str()), Value::Str(v.to_string()));
        }
    }
    // A request that no route claims and that names a file is answered from
    // disk without touching the interpreter, so static files do not queue
    // behind a route that is busy.
    if state.static_root.is_some() && matches!(method.as_str(), "GET" | "HEAD") && !state.routes.matches(&method, &path) {
        if let Some(root) = state.static_root.as_deref() {
            if let Some((bytes, ct)) = read_static(root, &path) {
                let body = if method == "HEAD" { Bytes::new() } else { Bytes::from(bytes) };
                return text_response(200, body, ct);
            }
        }
    }
    let timing = std::env::var_os("MX_TIMING").is_some();
    let t_read = Instant::now();
    let bytes = match Limited::new(req.into_body(), 1 << 20).collect().await {
        Ok(c) => c.to_bytes(),
        Err(_) => return error_response(413),
    };
    if timing {
        eprintln!("mx-timing: read {} bytes in {:?}", bytes.len(), t_read.elapsed());
    }
    // A compiled handler reads the body's bytes itself, so the parse here is
    // skipped for it. If the compiled path declines, `handle_raw` parses the
    // bytes before the interpreter sees the request, so nothing is lost.
    let body_deferred = !bytes.is_empty()
        && state.routes.native_matches(&method, &path)
        && matches!(media_type(&headers).as_str(), "" | "application/json");
    let body = if bytes.is_empty() || body_deferred {
        Value::Null
    } else if media_type(&headers) == "application/x-www-form-urlencoded" {
        // An HTML form posts this, with no JavaScript involved.
        form_body(&bytes)
    } else {
        match serde_json::from_slice::<serde_json::Value>(&bytes) {
            Ok(j) => Value::from_json(&j),
            Err(_) => {
                return json_response(
                    400,
                    &Value::Map(Arc::new(BTreeMap::from([("error".into(),
                        Value::Str(if media_type(&headers) == "application/json" {
                            "invalid JSON body".to_string()
                        } else {
                            // Naming the types is the point: a client that sent
                            // `multipart/form-data` or `text/plain` learns what
                            // the server does read.
                            "invalid JSON body: send `content-type: application/json` or `application/x-www-form-urlencoded`".to_string()
                        }),
                    )]))),
                )
            }
        }
    };
    // A route body is synchronous and CPU-bound, and one shared interpreter
    // means handlers run one at a time. There are two ways to get there:
    //
    //   inline  the interpreter is free, so the handler runs on this task.
    //           That saves the thread hop, which measured 4.2 to 5.0 us of CPU
    //           per request here - 28% of the whole request.
    //   pool    the interpreter is busy, or the program has already shown a
    //           handler slower than SLOW_HANDLER. The wait and the call go to
    //           the blocking pool, so the runtime keeps accepting connections
    //           and serving static files. Before that, one slow route stopped
    //           the whole server on a one-core box: a static file took 433 ms
    //           behind a 481 ms route, because the only worker thread was
    //           inside the interpreter.
    let t_disp = Instant::now();
    let resp = if state.slow.load(Ordering::Relaxed) == 0 {
        match rt.try_lock() {
            Some(mut guard) => {
                let started = Instant::now();
                guard.fuel = REQUEST_FUEL;
                guard.deadline = Some(started + REQUEST_BUDGET);
                let r = guard.handle_raw(&method, &path, query, headers, body, &bytes);
                drop(guard);
                if started.elapsed() > SLOW_HANDLER {
                    state.slow.store(SLOW_COOLDOWN, Ordering::Relaxed);
                }
                r
            }
            None => match in_pool(rt.clone(), PoolRequest { method: method.clone(), path: path.clone(), query, headers, body, raw: bytes.clone() }, Arc::clone(&state.slow)).await {
                Ok(r) => r,
                Err(code) => return error_response(code),
            },
        }
    } else {
        state.slow.fetch_sub(1, Ordering::Relaxed);
        match in_pool(rt.clone(), PoolRequest { method: method.clone(), path: path.clone(), query, headers, body, raw: bytes.clone() }, Arc::clone(&state.slow)).await {
            Ok(r) => r,
            Err(code) => return error_response(code),
        }
    };
    if timing {
        eprintln!("mx-timing: dispatch {:?}", t_disp.elapsed());
    }
    // a route can ask for a non-JSON body (respond_html sets this);
    // everything else stays JSON
    let extra_headers = resp.headers.clone();
    if let Some(ct) = resp.content_type.clone() {
        let text = match (&resp.body_json, &resp.body) {
            (Some(j), _) => j.clone(),
            (None, Value::Str(s)) => s.clone(),
            (None, other) => other.to_json_string(),
        };
        let mut r = Response::new(Full::new(Bytes::from(text)));
        *r.status_mut() = StatusCode::from_u16(u16::try_from(resp.status).unwrap_or(500))
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        if let Ok(v) = header::HeaderValue::from_str(&ct) {
            r.headers_mut().insert(header::CONTENT_TYPE, v);
        }
        for (k, v) in &extra_headers {
            if k.eq_ignore_ascii_case("content-type") {
                continue;
            }
            if let (Ok(name), Ok(val)) = (header::HeaderName::from_bytes(k.as_bytes()), header::HeaderValue::from_str(v)) {
                r.headers_mut().insert(name, val);
            }
        }
        return r;
    }
    // nothing matched: serve a static file if the program declared a directory
    if resp.not_found {
        if let (Some(root), "GET" | "HEAD") = (state.static_root.as_deref(), method.as_str()) {
            if let Some((bytes, ct)) = read_static(root, &path) {
                let body = if method == "HEAD" { Bytes::new() } else { Bytes::from(bytes) };
                return text_response(200, body, ct);
            }
        }
    }
    let status = u16::try_from(resp.status).unwrap_or(500);
    let mut r = match resp.body_json {
        Some(j) => json_text_response(status, j),
        None => json_response(status, &resp.body),
    };
    for (k, v) in &resp.headers {
        if k.eq_ignore_ascii_case("content-type") {
            continue;
        }
        if let (Ok(name), Ok(val)) = (header::HeaderName::from_bytes(k.as_bytes()), header::HeaderValue::from_str(v)) {
            r.headers_mut().insert(name, val);
        }
    }
    r
}

/// Run one request through the blocking pool: wait for the interpreter there,
/// then call it. Used when the interpreter is busy or when the program does
/// slow work, so a long handler never holds an async worker.
struct PoolRequest {
    method: String,
    path: String,
    query: BTreeMap<Key, Value>,
    headers: BTreeMap<Key, Value>,
    body: Value,
    raw: Bytes,
}

async fn in_pool(rt: Shared, req: PoolRequest, slow: Arc<AtomicU32>) -> Result<midad_core::runtime::Response, u16> {
    let PoolRequest { method, path, query, headers, body, raw } = req;
    let job = tokio::task::spawn_blocking(move || {
        let queued = Instant::now();
        let mut guard = loop {
            match rt.try_lock() {
                Some(g) => break g,
                None if queued.elapsed() >= QUEUE_WAIT => return None,
                None => std::thread::sleep(Duration::from_millis(1)),
            }
        };
        let started = Instant::now();
        guard.fuel = REQUEST_FUEL;
        guard.deadline = Some(started + REQUEST_BUDGET);
        let r = guard.handle_raw(&method, &path, query, headers, body, &raw);
        // A program that is slow in the pool stays in the pool: re-arming here
        // is what keeps a slow route from coming back inline every so often to
        // stall the only worker again.
        Some((r, started.elapsed() > SLOW_HANDLER))
    });
    match job.await {
        Ok(Some((r, was_slow))) => {
            if was_slow {
                slow.store(SLOW_COOLDOWN, Ordering::Relaxed);
            }
            Ok(r)
        }
        Ok(None) => Err(503),
        Err(_) => Err(500),
    }
}

/// Does a route in the program claim this method and path? Cheap enough to run
/// before the interpreter is touched, so a request that no route claims can be
/// answered from disk without waiting for the runtime lock.
#[derive(Clone)]
struct Routes {
    /// (method, segments, answered by a compiled handler); a segment starting
    /// with ':' matches any one segment
    rules: Vec<(String, Vec<String>, bool)>,
}

impl Routes {
    fn from_program(prog: &midad_core::ast::Program<'_>, native_loaded: bool) -> Self {
        // A route is answered by compiled code when it names a handler and no
        // `before` block has to see `req` as a value first. With
        // `--native-handlers` every handler is compiled or the server refuses
        // to start, so the name is enough here.
        let before_empty = native_loaded && prog.before.is_empty();
        let rules = prog
            .routes
            .iter()
            .map(|r| {
                (
                    r.method.to_string(),
                    r.path.split('/').filter(|s| !s.is_empty()).map(str::to_string).collect(),
                    before_empty && r.handler.is_some(),
                )
            })
            .collect();
        Routes { rules }
    }

    /// Whether a compiled handler answers this request. The body's bytes then
    /// go to the runtime unparsed: the server's own parse would be work the
    /// handler never reads.
    fn native_matches(&self, method: &str, path: &str) -> bool {
        let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        self.rules.iter().any(|(m, rule, native)| {
            *native
                && m == method
                && rule.len() == segs.len()
                && rule.iter().zip(&segs).all(|(r, s)| r.starts_with(':') || r == s)
        })
    }

    fn matches(&self, method: &str, path: &str) -> bool {
        let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        self.rules.iter().any(|(m, rule, _)| {
            m == method
                && rule.len() == segs.len()
                && rule.iter().zip(&segs).all(|(r, s)| r.starts_with(':') || r == s)
        })
    }
}

fn content_type_of(p: &std::path::Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") | Some("mjs") => "text/javascript; charset=utf-8",
        Some("json") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("txt") | Some("md") => "text/plain; charset=utf-8",
        Some("pdf") => "application/pdf",
        Some("wasm") => "application/wasm",
        _ => "application/octet-stream",
    }
}

/// Serve one file from the static root. Returns None for anything that is not a
/// regular file inside the root, so `..`, symlinks out of the tree and missing
/// files all fall through to the 404.
fn read_static(root: &std::path::Path, url_path: &str) -> Option<(Vec<u8>, &'static str)> {
    let rel = url_path.trim_start_matches('/');
    let mut p = root.to_path_buf();
    for seg in rel.split('/').filter(|s| !s.is_empty()) {
        if seg == ".." || seg == "." || seg.contains('\\') || seg.contains('\0') {
            return None;
        }
        p.push(seg);
    }
    if rel.is_empty() || url_path.ends_with('/') {
        p.push("index.html");
    }
    let canon = std::fs::canonicalize(&p).ok()?;
    if !canon.starts_with(root) || !canon.is_file() {
        return None;
    }
    let bytes = std::fs::read(&canon).ok()?;
    let ct = content_type_of(&canon);
    Some((bytes, ct))
}

#[derive(Clone)]
struct AppState {
    rt: Shared,
    static_root: Option<Arc<std::path::PathBuf>>,
    routes: Routes,
    /// requests left to route through the blocking pool after a slow handler
    slow: Arc<AtomicU32>,
    /// `MIDAD_REQUEST_LOG` was set at startup: one stderr line per request.
    /// Read once here, not per request, and off by default because a write per
    /// request costs throughput on a small box.
    log: bool,
}

/// Headers every response carries unless the route set its own. A browser given
/// no `content-type` guess can sniff a JSON or text body into HTML, and a link
/// followed from a midad page would send the full URL as the referrer.
fn harden(r: &mut Reply) {
    let h = r.headers_mut();
    if !h.contains_key("x-content-type-options") {
        h.insert("x-content-type-options", header::HeaderValue::from_static("nosniff"));
    }
    if !h.contains_key(header::REFERRER_POLICY) {
        h.insert(header::REFERRER_POLICY, header::HeaderValue::from_static("no-referrer"));
    }
}

/// An id for one request: the caller's `x-request-id` when it is short and made
/// of safe characters (so a log line cannot be forged with a newline), else a
/// fresh one from a counter.
fn request_id(incoming: Option<&header::HeaderValue>, seq: u64) -> String {
    if let Some(v) = incoming.and_then(|v| v.to_str().ok()) {
        if !v.is_empty() && v.len() <= 64 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.') {
            return v.to_string();
        }
    }
    format!("mid-{:x}-{seq:x}", std::process::id())
}

pub fn serve(rt: Runtime<'static>, extra: Vec<Runtime<'static>>, addr: &str, static_dir: Option<&str>) -> Result<(), String> {
    let static_root = match static_dir {
        Some(d) => {
            let p = std::fs::canonicalize(d).map_err(|e| format!("static: cannot use {d}: {e}"))?;
            if !p.is_dir() {
                return Err(format!("static: {d} is not a directory"));
            }
            Some(Arc::new(p))
        }
        None => None,
    };
    let routes = Routes::from_program(rt.prog, rt.route_backend.is_some());
    let mut slots = vec![tokio::sync::Mutex::new(rt)];
    slots.extend(extra.into_iter().map(tokio::sync::Mutex::new));
    let shared: Shared = Arc::new(Pool { slots, next: std::sync::atomic::AtomicUsize::new(0) });
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(|e| e.to_string())?;
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| format!("cannot bind {addr}: {e}"))?;
        eprintln!("midad: listening on http://{addr}");
        let state = AppState {
            rt: shared,
            static_root,
            routes,
            slow: Arc::new(AtomicU32::new(0)),
            log: std::env::var_os("MIDAD_REQUEST_LOG").is_some_and(|v| v != "0" && !v.is_empty()),
        };
        let seq = Arc::new(std::sync::atomic::AtomicU64::new(0));
        loop {
            let (stream, _) = match listener.accept().await {
                Ok(s) => s,
                Err(_) => continue,
            };
            // Responses are small and keep-alive is the common case, so a
            // request's bytes should leave as soon as the handler returns.
            let _ = stream.set_nodelay(true);
            let state = state.clone();
            let seq = seq.clone();
            tokio::spawn(async move {
                let io = TokioIo::new(stream);
                let svc = service_fn(move |req: Request<Incoming>| {
                    let state = state.clone();
                    let seq = seq.clone();
                    async move {
                        // The path is logged without its query string: a query
                        // often carries tokens or personal data.
                        let meta = state.log.then(|| {
                            let id = request_id(req.headers().get("x-request-id"), seq.fetch_add(1, Ordering::Relaxed) + 1);
                            (req.method().as_str().to_string(), req.uri().path().to_string(), id, Instant::now())
                        });
                        let mut reply = handler(state, req).await;
                        harden(&mut reply);
                        if let Some((method, path, id, started)) = meta {
                            if let Ok(v) = header::HeaderValue::from_str(&id) {
                                reply.headers_mut().insert("x-request-id", v);
                            }
                            eprintln!("midad: {method} {path} {} {}ms id={id}", reply.status().as_u16(), started.elapsed().as_millis());
                        }
                        Ok::<Reply, Infallible>(reply)
                    }
                });
                let _ = hyper::server::conn::http1::Builder::new().serve_connection(io, svc).await;
            });
        }
        #[allow(unreachable_code)]
        Ok::<(), String>(())
    })
}

#[cfg(test)]
mod form_tests {
    use super::*;

    fn as_json(bytes: &str) -> String {
        form_body(bytes.as_bytes()).to_json().to_string()
    }

    #[test]
    fn a_form_body_becomes_a_map_of_fields() {
        assert_eq!(as_json("title=buy+ink&count=2"), "{\"count\":\"2\",\"title\":\"buy ink\"}");
    }

    #[test]
    fn percent_escapes_decode_in_both_the_name_and_the_value() {
        assert_eq!(as_json("na%6De=Ada%40example.com"), "{\"name\":\"Ada@example.com\"}");
    }

    #[test]
    fn a_name_without_an_equals_is_an_empty_string() {
        assert_eq!(as_json("remember"), "{\"remember\":\"\"}");
    }

    #[test]
    fn a_repeated_name_keeps_the_last_value() {
        assert_eq!(as_json("a=1&a=2"), "{\"a\":\"2\"}");
    }

    #[test]
    fn an_empty_body_is_an_empty_map() {
        assert_eq!(as_json(""), "{}");
    }

    #[test]
    fn a_broken_escape_stays_literal_instead_of_dropping_the_field() {
        assert_eq!(as_json("a=100%"), "{\"a\":\"100%\"}");
    }

    #[test]
    fn the_media_type_ignores_parameters_and_case() {
        let h = BTreeMap::from([(
            Key::from("content-type"),
            Value::Str("Application/X-WWW-Form-Urlencoded; charset=utf-8".to_string()),
        )]);
        assert_eq!(media_type(&h), "application/x-www-form-urlencoded");
    }

    #[test]
    fn a_missing_content_type_is_not_a_form() {
        assert_eq!(media_type(&BTreeMap::new()), "");
    }
}
