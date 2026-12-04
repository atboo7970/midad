---
midad: "0.1"
module: bench_template
---

# template

Render a table of 50 rows and three columns 200 times, and print the last
render. The loop is inside the template, which is the path a page takes.

```html:table
table
  for r in rows
    tr
      td {{ r }}
      for n in ns
        td {{ n }}
```

```exec
let rows = split("row", "o");
let ns = [1, 2, 3];
let k = 0;
let last = "";
while k < 200000 {
  last = html("table");
  k = k + 1;
}
print(last);
```
