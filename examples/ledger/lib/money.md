---
midad: "0.1"
module: money
---

# Money

Reads the `name:value` lines the ledger is written in. A function here takes a
`string`, not a `list`: the native backends still type `list` parameters as
lists of numbers, so a list of strings is refused at build time by the
Cranelift path. The library splits the document itself, which works on all
three paths.

```fn
function amount(line: string): number {
  const parts = split(line, ":");
  if (len(parts) != 2) {
    return 0;
  }
  return int(at(parts, 1));
}

function total(doc: string): number {
  const lines = split(doc, ",");
  let sum = 0;
  let i = 0;
  while (i < len(lines)) {
    sum = sum + amount(str(at(lines, i)));
    i = i + 1;
  }
  return sum;
}
```
