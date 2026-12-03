---
midad: "0.1"
module: rows
imports:
  - ./text.md
  - ./money.md
---

# Rows

Formats one line of the ledger. This file imports the two libraries it calls
itself; `main.md` imports it and `lib/money.md` directly, so the graph has a
diamond in it and every file is still loaded exactly once.

```fn
function row(line: string): string {
  const parts = split(line, ":");
  return text.pad(str(at(parts, 0)), 10) + str(money.amount(line));
}
```
