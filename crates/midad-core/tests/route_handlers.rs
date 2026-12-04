//! Routes that name a handler: ```route:GET /items api.list```.
//!
//! The entry file decides what is served; a library offers functions that
//! answer a request. This file is the definition of that contract.
#![allow(clippy::expect_used)]
use midad_core::analyze;
use midad_core::runtime::{Runtime, Value};
use std::collections::BTreeMap;

const HEAD: &str = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:1\"]\n---\n";

fn runtime(body: &str) -> Runtime<'static> {
    let src: &'static str = Box::leak(format!("{HEAD}{body}").into_boxed_str());
    let (prog, d) = analyze(src);
    assert!(d.is_empty(), "static errors: {d:?}");
    Runtime::new(Box::leak(Box::new(prog.expect("program")))).expect("runtime")
}

fn codes(body: &str) -> Vec<&'static str> {
    let src = format!("{HEAD}{body}");
    let (_, d) = analyze(&src);
    d.iter().map(|d| d.code).collect()
}

#[test]
fn a_handler_answers_the_route_and_sees_the_request() {
    let mut rt = runtime(
        r#"```fn
function list(req: map): map {
  return respond(201, {"path": get(req, "path")});
}
```

```route:GET /items list
```
"#,
    );
    let r = rt.handle("GET", "/items", BTreeMap::new(), BTreeMap::new(), Value::Null);
    assert_eq!(r.status, 201);
    assert_eq!(r.body.to_json().to_string(), "{\"path\":\"/items\"}");
}

/// The middleware still runs for a route answered by a handler: `before` is
/// about the request, not about who answers it.
#[test]
fn a_before_block_still_runs_before_a_handler() {
    let mut rt = runtime(
        r#"```before
if not has(get(req, "headers"), "x-ok") {
  return respond(401, "no");
}
```

```fn
function list(req: map): map {
  return respond(200, {"ok": true});
}
```

```route:GET /items list
```
"#,
    );
    assert_eq!(rt.handle("GET", "/items", BTreeMap::new(), BTreeMap::new(), Value::Null).status, 401);
    let headers = BTreeMap::from([("x-ok".to_string(), Value::Str("1".to_string()))]);
    assert_eq!(rt.handle("GET", "/items", BTreeMap::new(), headers, Value::Null).status, 200);
}

#[test]
fn a_handler_that_is_not_a_function_is_an_error() {
    let c = codes("```route:GET /items nope\n```\n");
    assert_eq!(c, vec!["E0256"]);
}

#[test]
fn a_handler_must_take_one_map_and_return_a_map() {
    let c = codes(
        "```fn\nfunction bad(req: map): string {\n  return \"x\";\n}\n```\n```route:GET /items bad\n```\n",
    );
    assert_eq!(c, vec!["E0257"]);
    let c = codes("```fn\nfunction two(a: map, b: map): map {\n  return respond(200, null);\n}\n```\n```route:GET /items two\n```\n");
    assert_eq!(c, vec!["E0257"]);
}

#[test]
fn a_route_cannot_have_both_a_handler_and_a_body() {
    // Two answers to one request is a mistake, not a preference.
    let c = codes(
        "```fn\nfunction list(req: map): map {\n  return respond(200, null);\n}\n```\n```route:GET /items list\nreturn respond(204, null);\n```\n",
    );
    assert_eq!(c, vec!["E0173"]);
}

#[test]
fn a_handler_named_with_a_module_resolves_through_the_alias() {
    // The path from a library to a mounted route, which is the point of the
    // feature: `api.list` is a function in an imported file.
    let dir = std::env::temp_dir().join(format!("midad-handler-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("lib")).expect("dir");
    std::fs::write(
        dir.join("lib/api.md"),
        "---\nmidad: \"0.1\"\nmodule: api\n---\n\n```fn\nfunction list(req: map): map {\n  return respond(200, {\"ok\": true});\n}\n```\n",
    )
    .expect("write lib");
    std::fs::write(
        dir.join("main.md"),
        "---\nmidad: \"0.1\"\nmodule: main\nimports:\n  - ./lib/api.md\npermissions:\n  listen: [\"127.0.0.1:1\"]\n---\n\n```route:GET /items api.list\n```\n",
    )
    .expect("write main");
    let (sources, import_diags) = midad_core::project::load(&dir.join("main.md"));
    assert!(import_diags.is_empty(), "{import_diags:?}");
    let sources: &'static midad_core::project::Sources = Box::leak(Box::new(sources));
    let (prog, diags) = midad_core::project::analyze(sources);
    assert!(diags.is_empty(), "{diags:?}");
    let prog: &'static midad_core::ast::Program<'static> = Box::leak(Box::new(prog.expect("program")));
    let mut rt = Runtime::new(prog).expect("runtime");
    let r = rt.handle("GET", "/items", BTreeMap::new(), BTreeMap::new(), Value::Null);
    assert_eq!(r.status, 200);
    assert_eq!(r.body.to_json().to_string(), "{\"ok\":true}");
}
