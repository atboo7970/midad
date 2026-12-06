---
title: Views and escaping
description: The view module of the midad web library: escaping, a page layout built from an HTML template, and a list view.
---

Escaping and a layout, so a page is a page and a hole in a template cannot become
a hole in the HTML.

| Function | Answers |
| --- | --- |
| `view.escape(s)` | the string with `&`, `<`, `>` and `"` replaced by their entities |
| `view.page(title, body)` | the layout, from the `view.page` template |
| `view.items(rows, field)` | a `<ul>` of one field from each row, escaped |
| `view.fragment(status, body)` | a response carrying HTML rather than JSON |

`page` calls `html("view.page", {"title": title, "body": body})`, and the
template is the one below, in the same file. The template escapes `title`
itself; `body` is markup the caller built, so it is inserted with `{{! body }}`
rather than escaped a second time.

## Escaped text, a list, and a page

````midad run view-example.md
---
midad: "0.1"
module: view_example
imports:
  - ./view.md
---

```exec
print(view.escape("<b>\"x\" & y</b>"));
print(view.items([{"title": "<hi>"}, {"title": "a & b"}], "title"));
print(view.page("Notes", "<h1>Notes (0)</h1>"));
print(json.stringify(view.fragment(200, "<p>hi</p>")));
```
````

```output
&lt;b&gt;&quot;x&quot; &amp; y&lt;/b&gt;
<ul><li>&lt;hi&gt;</li><li>a &amp; b</li></ul>
<!doctype html><html><head><title>Notes</title></head><body><h1>Notes (0)</h1></body></html>
{"body":"<p>hi</p>","content_type":"text/html; charset=utf-8","status":200}
```

## The module as it ships

The template lives in the same file as the functions, as an `html:page` fence,
which is how `html("view.page", ...)` finds it.

```lib lib/midad-web/view.md
```
