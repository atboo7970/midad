---
midad: "0.1"
module: view
---

# View

Escaping and a layout, so a page is a page and a hole in a template cannot
become a hole in the HTML.

```fn
function escape(s: string): string {
  let out = replace(s, "&", "&amp;");
  out = replace(out, "<", "&lt;");
  out = replace(out, ">", "&gt;");
  out = replace(out, "\"", "&quot;");
  return out;
}

function page(title: string, body: string): string {
  // The template escapes `title` itself; `body` is markup the caller built.
  return html("view.page", {"title": title, "body": body});
}

function items(rows: list, field: string): string {
  let out = "<ul>";
  let i = 0;
  while (i < len(rows)) {
    out = out + "<li>" + escape(str(get(at(rows, i), field))) + "</li>";
    i = i + 1;
  }
  return out + "</ul>";
}

function fragment(status: number, body: string): map {
  return respond_html(status, body);
}
```

```html:page
doctype html
html
  head
    title {{ title }}
  body
    | {{! body }}
```
