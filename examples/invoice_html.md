---
midad: "0.1"
module: invoice_html
permissions: {}
---

# An invoice page

`html:NAME` blocks are Pug-style templates: indentation is nesting, `{{ expr }}`
inserts a value, and the insertion is escaped unless it is written `{{! expr }}`.
`html("NAME")` renders one to a string, so a program can print a page, write it,
or return it from a route.

```html:line
tr
  td {{ item }}
  td.num {{ amount }} EGP
```

```html:invoice
doctype html
html
  head
    title Invoice {{ number }}
  body
    h1 Invoice {{ number }}
    table
      | {{! lines }}
    p.total Total: {{ total }} EGP
```

```exec
let number = "INV-1042";
let items = ["bolt x 10", "nut x 4"];
let amounts = ["125.00", "13.00"];
let lines = "";
let i = 0;
while (i < len(items)) {
  let item = str(at(items, i));
  let amount = str(at(amounts, i));
  lines = lines + html("line");
  i = i + 1;
}
let total = "138.00";
print(html("invoice"));
```
