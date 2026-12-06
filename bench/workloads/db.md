---
midad: "0.1"
module: bench_db
---

# db

```exec
let sums = {};
let counts = {};
let i = 0;
while (i < 200000) {
  let key = "r" + str(i % 97);
  let amount = (i * 7) % 1000;
  let s = 0;
  if (has(sums, key)) { s = get(sums, key); }
  sums = put(sums, key, s + amount);
  let c = 0;
  if (has(counts, key)) { c = get(counts, key); }
  counts = put(counts, key, c + 1);
  i = i + 1;
}
let k = 0;
let total = 0;
while (k < 97) {
  let key = "r" + str(k);
  let s = 0;
  if (has(sums, key)) { s = get(sums, key); }
  let c = 0;
  if (has(counts, key)) { c = get(counts, key); }
  total = total + s;
  print(key + "=" + str(s) + "/" + str(c));
  k = k + 1;
}
print("total=" + str(total));
