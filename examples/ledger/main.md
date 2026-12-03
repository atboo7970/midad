---
midad: "0.1"
module: ledger
imports:
  - ./lib/rows.md
  - ./lib/money.md
---

# Ledger

A three-file program. `main.md` imports `lib/rows.md` and `lib/money.md`, and
`lib/rows.md` imports both of those too, so `lib/text.md` is reached twice and
loaded once.

The imports add declarations and nothing else. This file owns the only `exec`
block, so it is the only file that runs, and its frontmatter is the only
permission grant: no imported file can widen it.

```exec
const doc = "coffee:12,paper:7,ink:23";
const lines = split(doc, ",");
let i = 0;
while (i < len(lines)) {
  print(rows.row(str(at(lines, i))));
  i = i + 1;
}
print("total " + str(money.total(doc)));
```
