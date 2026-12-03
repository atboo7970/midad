---
midad: "0.1"
module: mdx_site
permissions:
  listen: ["127.0.0.1:8787"]
  fs_read: ["landing.html"]
  fs_write: ["index.html"]
  eval: true
---

# midad landing page

The landing page for midad: `landing.html` is the template, this file serves it
and fills in the request counter.

Two ways to use it:

    midad run site.md            # serve it at http://127.0.0.1:8787
    midad run site.md export     # write a static index.html (for Netlify etc.)

## State

```state
served: number = 0;
```

## Helpers

```fn
function render(): string {
  const template = unwrap_or(read_file("landing.html"), "<h1>landing.html is missing</h1>");
  return replace(template, "{{served}}", str(served));
}
```

## Routes

```route:GET /
served = served + 1;
return respond_html(200, render());
```

```route:GET /health
return respond(200, {"ok": true, "served": served});
```

```route:POST /api/run
const raw = get(get(req, "body"), "source");
if (is_null(raw)) {
  return respond(200, {"ok": false, "output": "", "error": "no source in the request body"});
}
const src = str(raw);
if (len(src) > 4000) {
  return respond(200, {"ok": false, "output": "", "error": "source is too long (4000 characters max)"});
}
return respond(200, eval_source(src));
```

```route:GET /robots.txt
return respond_html(200, "User-agent: *\nDisallow:\n");
```

## Commands

```command:export
const template = unwrap_or(read_file("landing.html"), "");
if (len(template) == 0) {
  print("landing.html not found");
} else {
  const ok = write_file("index.html", replace(template, "{{served}}", "0"));
  print(str(ok));
}
```
