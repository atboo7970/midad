use axum::body::{to_bytes, Body};
use axum::extract::State;
use axum::http::{header, Request, StatusCode};
use axum::response::Response;
use axum::Router;
use mdx_core::runtime::{Runtime, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

type Shared = Arc<tokio::sync::Mutex<Runtime<'static>>>;

const REQUEST_FUEL: u64 = 50_000_000;
/// How long one request may hold the runtime.
const REQUEST_BUDGET: Duration = Duration::from_secs(2);
/// How long a request may wait for the runtime before it is refused.
const QUEUE_WAIT: Duration = Duration::from_secs(5);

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

fn json_response(status: u16, body: &Value) -> Response {
    let mut r = Response::new(Body::from(body.to_json().to_string()));
    *r.status_mut() = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    r.headers_mut().insert(header::CONTENT_TYPE, header::HeaderValue::from_static("application/json"));
    r
}

async fn handler(State(rt): State<Shared>, req: Request<Body>) -> Response {
    let method = req.method().as_str().to_string();
    let path = req.uri().path().to_string();
    let mut query = BTreeMap::new();
    if let Some(q) = req.uri().query() {
        for kv in q.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            query.insert(pct_decode(k), Value::Str(pct_decode(v)));
        }
    }
    let bytes = match to_bytes(req.into_body(), 1 << 20).await {
        Ok(b) => b,
        Err(_) => return json_response(413, &Value::Map(Arc::new(BTreeMap::from([("error".to_string(), Value::Str("body too large".to_string()))])))),
    };
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        match serde_json::from_slice::<serde_json::Value>(&bytes) {
            Ok(j) => Value::from_json(&j),
            Err(_) => return json_response(400, &Value::Map(Arc::new(BTreeMap::from([("error".to_string(), Value::Str("invalid JSON body".to_string()))])))),
        }
    };
    let resp = {
        // One runtime is shared by every request, so a request that waits too
        // long for it is refused instead of piling up behind it.
        let mut guard = match tokio::time::timeout(QUEUE_WAIT, rt.lock()).await {
            Ok(g) => g,
            Err(_) => {
                return json_response(
                    503,
                    &Value::Map(Arc::new(BTreeMap::from([("error".to_string(), Value::Str("server busy".to_string()))]))),
                )
            }
        };
        guard.fuel = REQUEST_FUEL;
        guard.deadline = Some(Instant::now() + REQUEST_BUDGET);
        guard.handle(&method, &path, query, body)
    };
    // a route can ask for a non-JSON body (respond_html sets this);
    // everything else stays JSON
    if let Some(ct) = resp.content_type.clone() {
        let text = match &resp.body {
            Value::Str(s) => s.clone(),
            other => other.to_json().to_string(),
        };
        let mut r = Response::new(Body::from(text));
        *r.status_mut() = StatusCode::from_u16(u16::try_from(resp.status).unwrap_or(500))
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        if let Ok(v) = header::HeaderValue::from_str(&ct) {
            r.headers_mut().insert(header::CONTENT_TYPE, v);
        }
        return r;
    }
    json_response(u16::try_from(resp.status).unwrap_or(500), &resp.body)
}

pub fn serve(rt: Runtime<'static>, addr: &str) -> Result<(), String> {
    let shared: Shared = Arc::new(tokio::sync::Mutex::new(rt));
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().map_err(|e| e.to_string())?;
    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(addr).await.map_err(|e| format!("cannot bind {addr}: {e}"))?;
        eprintln!("mdx: listening on http://{addr}");
        let app = Router::new().fallback(handler).with_state(shared);
        axum::serve(listener, app).await.map_err(|e| e.to_string())
    })
}
