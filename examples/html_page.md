---
midad: "0.1"
module: html_page
---

# An HTML page from a template

An `html:NAME` block is a template in the style of Pug: indentation is the
nesting, and `{{ expr }}` inserts a value with HTML escaping on. `html("NAME")`
renders the template to a string, so a program can build a page and print it,
write it, or return it from a route.

```html:row
li.item
  span.name {{ name }}
  |  - {{ price }} EGP
```

```html:page
doctype html
html
  head
    title {{ title }}
  body
    h1#top.title {{ title }}
    ul.items
      | {{! rows }}
    p.note {{ note }}
```

```exec
let title = "Stock report";
let names = ["Bolt M8", "Nut M8"];
let prices = [12.5, 3.25];
let rows = "";
let i = 0;
while (i < len(names)) {
  let name = at(names, i);
  let price = at(prices, i);
  rows = rows + html("row");
  i = i + 1;
}
// escaped, because a template escapes by default
let note = "<b>not bold</b>";
print(html("page"));
```

Running it prints one line of HTML:

```
<!doctype html><html><head><title>Stock report</title></head><body><h1 id="top" class="title">Stock report</h1><ul class="items"><li class="item"><span class="name">Bolt M8</span> - 12.5 EGP</li><li class="item"><span class="name">Nut M8</span> - 3.25 EGP</li></ul><p class="note">&lt;b&gt;not bold&lt;/b&gt;</p></body></html>
```

What the templates do not have: conditionals, loops inside a template, or a way
to include another template from a template. A loop belongs in the program, as
above: render a small template per item and insert the joined result with
`{{! rows }}`.
