//! `before` blocks: code that runs on every matched request, in the same scope
//! the route body then runs in. That one construct is the language's answer to
//! middleware and to per-request state, and these tests are the definition of
//! what it does.
#![allow(clippy::expect_used)]
use midad_core::analyze;
use midad_core::runtime::{Runtime, Value};
use std::collections::BTreeMap;

const HEAD: &str = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:1\"]\n---\n";

fn program(body: &str) -> Runtime<'static> {
    let src: &'static str = Box::leak(format!("{HEAD}{body}").into_boxed_str());
    let (prog, d) = analyze(src);
    assert!(d.is_empty(), "static errors: {d:?}");
    let prog = prog.expect("program");
    Runtime::new(Box::leak(Box::new(prog))).expect("runtime")
}

fn get(rt: &mut Runtime<'_>, path: &str, headers: BTreeMap<midad_core::runtime::Key, Value>) -> (i64, String) {
    let r = rt.handle("GET", path, BTreeMap::new(), headers, Value::Null);
    (r.status, r.body.to_json().to_string())
}

fn auth_headers(token: &str) -> BTreeMap<midad_core::runtime::Key, Value> {
    BTreeMap::from([("authorization".into(), Value::Str(token.to_string()))])
}

/// The middleware below answers 401 itself. If the route ran anyway, the body
/// would say so, and that is what this asserts against.
#[test]
fn a_before_block_can_answer_the_request_and_the_route_never_runs() {
    let mut rt = program(
        r#"```before
let headers = unwrap_or(get(req, "headers"), {});
let token = unwrap_or(get(headers, "authorization"), "");
if token != "secret" {
  return respond(401, "no token");
}
```

```route:GET /me
return respond(200, {"who": "alice"});
```
"#,
    );
    let (status, body) = get(&mut rt, "/me", BTreeMap::new());
    assert_eq!(status, 401);
    assert_eq!(body, "\"no token\"");
    let (status, body) = get(&mut rt, "/me", auth_headers("secret"));
    assert_eq!((status, body.as_str()), (200, "{\"who\":\"alice\"}"));
}

/// What the middleware declares is in scope for the route body. This is
/// per-request state: the route does not have to be handed it as a parameter,
/// and no function signature has to grow one.
#[test]
fn what_a_before_block_declares_is_the_requests_state() {
    let mut rt = program(
        r#"```before
let who = "alice";
let seen = 1 + 1;
```

```route:GET /me
return respond(200, {"who": who, "seen": seen});
```
"#,
    );
    let (status, body) = get(&mut rt, "/me", BTreeMap::new());
    assert_eq!(status, 200);
    assert_eq!(body, "{\"seen\":2,\"who\":\"alice\"}");
}

/// Once per request, not once per process: a counter the middleware bumps has
/// to move on every call.
/// A route answered by a handler only receives the request, so middleware state
/// has to reach it through `req["ctx"]`: that is what a handler can read without
/// the route's scope.
#[test]
fn middleware_state_reaches_a_handler_through_the_requests_ctx() {
    let mut rt = program(
        r#"```before
let user = "alice";
let count = 2;
```

```fn
function who(req: map): map {
  let c = get(req, "ctx");
  return respond(200, {"user": get(c, "user"), "count": get(c, "count")});
}
```

```route:GET /who who
```
"#,
    );
    let (status, body) = get(&mut rt, "/who", BTreeMap::new());
    assert_eq!(status, 200);
    assert_eq!(body, "{\"count\":2,\"user\":\"alice\"}");
}

/// `ctx` is there before any `before` block runs, empty, so a route or a handler
/// can read it unconditionally instead of guarding every access.
#[test]
fn the_requests_ctx_is_an_empty_map_without_middleware() {
    let mut rt = program(
        r#"```fn
function shape(req: map): map {
  return respond(200, {"kind": type_of(get(req, "ctx")), "size": len(get(req, "ctx"))});
}
```

```route:GET /shape shape
```
"#,
    );
    let (status, body) = get(&mut rt, "/shape", BTreeMap::new());
    assert_eq!(status, 200);
    assert_eq!(body, "{\"kind\":\"map\",\"size\":0}");
}

/// A later `before` block sees what an earlier one declared, through the request
/// as well as through the variable: both are the same state.
#[test]
fn a_later_before_block_sees_the_earlier_ones_state_in_ctx() {
    let mut rt = program(
        r#"```before
let user = "alice";
```

```before
let seen = get(get(req, "ctx"), "user");
```

```fn
function who(req: map): map {
  let c = get(req, "ctx");
  return respond(200, {"user": get(c, "user"), "seen": get(c, "seen")});
}
```

```route:GET /who who
```
"#,
    );
    let (status, body) = get(&mut rt, "/who", BTreeMap::new());
    assert_eq!(status, 200);
    assert_eq!(body, "{\"seen\":\"alice\",\"user\":\"alice\"}");
}

#[test]
fn a_before_block_runs_on_every_request() {
    let mut rt = program(
        r#"```state
n: number = 0;
```

```before
n = n + 1;
```

```route:GET /count
return respond(200, {"n": n});
```
"#,
    );
    assert_eq!(get(&mut rt, "/count", BTreeMap::new()), (200, "{\"n\":1}".to_string()));
    assert_eq!(get(&mut rt, "/count", BTreeMap::new()), (200, "{\"n\":2}".to_string()));
    assert_eq!(get(&mut rt, "/count", BTreeMap::new()), (200, "{\"n\":3}".to_string()));
}

/// A middleware name is a default, not a reserved word: a route can shadow it.
#[test]
fn a_route_may_shadow_a_name_the_middleware_declared() {
    let mut rt = program(
        r#"```before
let who = "middleware";
```

```route:GET /me
let who = "route";
return respond(200, {"who": who});
```
"#,
    );
    assert_eq!(get(&mut rt, "/me", BTreeMap::new()), (200, "{\"who\":\"route\"}".to_string()));
}

/// Middleware runs for a matched route only. An unmatched path is a 404 without
/// running it, which is what makes an auth check in `before` cheap.
#[test]
fn an_unmatched_path_does_not_run_the_middleware() {
    let mut rt = program(
        r#"```state
n: number = 0;
```

```before
n = n + 1;
```

```route:GET /count
return respond(200, {"n": n});
```
"#,
    );
    assert_eq!(get(&mut rt, "/missing", BTreeMap::new()).0, 404);
    assert_eq!(get(&mut rt, "/count", BTreeMap::new()), (200, "{\"n\":1}".to_string()));
}

fn codes(body: &str) -> Vec<&'static str> {
    let src = format!("{HEAD}{body}");
    let (_, d) = analyze(&src);
    d.iter().map(|d| d.code).collect()
}

#[test]
fn a_before_block_without_a_route_is_an_error() {
    // Otherwise the block compiles and silently never runs.
    let c = codes("```before\nlet x = 1;\n```\n```exec\nprint(\"hi\");\n```\n");
    assert_eq!(c, vec!["E0255"]);
}

#[test]
fn a_route_cannot_read_a_name_nobody_declared() {
    let c = codes("```before\nlet who = \"a\";\n```\n```route:GET /x\nreturn respond(200, {\"w\": other});\n```\n");
    assert_eq!(c, vec!["E0241"]);
}

#[test]
fn the_middleware_cannot_be_typed_as_returning_nothing() {
    // `before` answers with a response map, so a bare `return;` is the same
    // mistake it would be in a route body.
    let c = codes("```before\nreturn;\n```\n```route:GET /x\nreturn respond(200, null);\n```\n");
    assert_eq!(c, vec!["E0232"]);
}
