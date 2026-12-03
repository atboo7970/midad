---
midad: "0.1"
module: links_app
imports:
  - ./lib/store.md
  - ./lib/web/responses.md
  - ./lib/web/request.md
  - ./lib/web/validate.md
  - ./lib/web/view.md
permissions:
  listen: ["127.0.0.1:8797"]
---

# Links

A second app on [midad-web](../../lib/midad-web), with a different shape from
the notes app: it answers with a redirect, it generates a short code, and it
counts visits. If the framework only fit the app it was written for, this is
where it would show.

    curl -s -X POST 127.0.0.1:8797/links -d '{"url":"https://example.com/a"}'
    curl -s 127.0.0.1:8797/links
    curl -s -o /dev/null -w '%{http_code} %{redirect_url}\n' 127.0.0.1:8797/2
    curl -s 127.0.0.1:8797/links/2/stats
    curl -s 127.0.0.1:8797/

## Routes

```route:GET /
return view.fragment(200, view.page("Links", "<h1>Links (" + str(len(store.all_links())) + ")</h1>" + view.items(store.all_links(), "url")));
```

```route:GET /links
return responses.ok(store.all_links());
```

```route:POST /links
let problem = validate.check_text(req, "url", 500);
if (problem != "") {
  return responses.bad_request(problem);
}
let url = request.text(req, "url");
if (not (starts_with(url, "http://") or starts_with(url, "https://"))) {
  return responses.bad_request("`url` must start with http:// or https://");
}
return responses.created(store.add_link(url));
```

```route:GET /links/:code/stats
let found = store.find_code(request.param(req, "code"));
if (is_none(found)) {
  return responses.not_found("link");
}
let link = unwrap_or(found, {});
return responses.ok({"code": get(link, "code"), "url": get(link, "url"), "hits": get(link, "hits")});
```

```route:GET /:code
let code = request.param(req, "code");
let found = store.find_code(code);
if (is_none(found)) {
  return responses.not_found("link");
}
store.visit(code);
let link = unwrap_or(found, {});
return respond(302, {}, {"location": str(get(link, "url"))});
```
