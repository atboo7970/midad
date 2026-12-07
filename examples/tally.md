---
midad: "0.1"
module: tally
entry: main
permissions: {}
---

# Tally

A map is the record the language has: string keys, one value type, and
`get`/`has`/`keys` to work with it. A map does not promise an order, so this
walks a fixed list of names and asks the map for each count.

```fn
function main() {
  let counts = {"bolt": 3, "nut": 1, "washer": 2};
  let names = ["bolt", "nut", "washer", "gear"];
  let i = 0;
  let total = 0;
  while (i < len(names)) {
    let name = str(at(names, i));
    if (has(counts, name)) {
      let n = int(get(counts, name));
      print(name + ": " + str(n));
      total = total + n;
    } else {
      print(name + ": not counted");
    }
    i = i + 1;
  }
  print("keys: " + str(len(keys(counts))));
  print("total: " + str(total));
}
```
