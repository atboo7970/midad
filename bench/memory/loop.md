---
midad: "0.1"
module: loop
---

# loop

Allocates a map, a list and a string on every iteration and keeps none of them.
Run for minutes and the resident set should not move; `bench/memory/run.sh`
samples it while it runs and quotes the numbers in [docs/MEMORY.md](../../docs/MEMORY.md).

The count below is a one-second run. The driver rewrites that line for the long
run, so this file stays runnable as it is:

```exec
let n = 1000000;
let i = 0;
let total = 0;
while (i < n) {
  let m = {"k": i, "j": i + 1};
  let l = [i, i + 1, i + 2];
  let s = "abc" + str(i);
  total = total + len(l) + get(m, "k") + len(s);
  i = i + 1;
}
print(str(total));
```
