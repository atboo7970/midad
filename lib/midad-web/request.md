---
midad: "0.1"
module: request
---

# Request

Reading a request without writing `get(get(req, "params"), "id")` every time.
Each helper answers with a plain value, so a route stays readable.

```fn
function param(req: map, name: string): string {
  let params = get(req, "params");
  if (type_of(params) != "map") {
    return "";
  }
  if (not has(params, name)) {
    return "";
  }
  return str(get(params, name));
}

function id(req: map, name: string): number {
  return int_or(param(req, name), -1);
}

function body(req: map): map {
  if (not has(req, "body")) {
    return {};
  }
  let b = get(req, "body");
  if (type_of(b) != "map") {
    return {};
  }
  return b;
}

function field(req: map, name: string): option {
  let b = body(req);
  if (not has(b, name)) {
    return None;
  }
  return Some(get(b, name));
}

function text(req: map, name: string): string {
  let v = field(req, name);
  if let Some(x) = v {
    if (type_of(x) == "string") {
      return trim(str(x));
    }
  }
  return "";
}
function query(req: map, name: string): string {
  let q = get(req, "query");
  if (type_of(q) != "map") {
    return "";
  }
  if (not has(q, name)) {
    return "";
  }
  return str(get(q, name));
}

// What a `before` block declared, for a route answered by a handler: a handler
// only receives the request, so middleware state has to be read from it.
function ctx(req: map, name: string): option {
  let c = get(req, "ctx");
  if (type_of(c) != "map") {
    return None;
  }
  if (not has(c, name)) {
    return None;
  }
  return Some(get(c, name));
}

function ctx_text(req: map, name: string): string {
  let v = ctx(req, name);
  if let Some(x) = v {
    if (type_of(x) == "string") {
      return str(x);
    }
  }
  return "";
}

function ctx_id(req: map, name: string): number {
  let v = ctx(req, name);
  if let Some(x) = v {
    if (type_of(x) == "int" || type_of(x) == "float") {
      return int(x);
    }
  }
  return -1;
}
