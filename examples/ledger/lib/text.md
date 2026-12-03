---
midad: "0.1"
module: text
---

# Text helpers

A library file: declarations only. It has no `exec`, no routes and no
commands, so importing it cannot run anything.

```fn
function pad(s: string, width: number): string {
  let out = s;
  while (len(out) < width) {
    out = out + " ";
  }
  return out;
}
```
