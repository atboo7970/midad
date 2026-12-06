---
midad: "0.1"
module: ref
---

```exec
let sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";
let parts = split(sentence, " ");
let counts: map = {};
for p in parts {
  let w = lower(p);
  w = replace(w, ".", "");
  w = replace(w, ",", "");
  w = replace(w, ";", "");
  if (has(counts, w)) {
    put(counts, w, int(get(counts, w)) + 1);
  } else {
    put(counts, w, 1);
  }
}
let ks = keys(counts);
sort(ks);
let tw: list = [];
let tc: list = [];
for k in ks {
  let c = int(get(counts, k));
  let j = len(tw);
  push(tw, k);
  push(tc, c);
  while (j > 0 && int(at(tc, j - 1)) < c) {
    set_at(tw, j, at(tw, j - 1));
    set_at(tc, j, at(tc, j - 1));
    j = j - 1;
  }
  set_at(tw, j, k);
  set_at(tc, j, c);
}
print("words " + str(len(parts)));
print("distinct " + str(len(ks)));
let lim = len(tw);
if (lim > 3) {
  lim = 3;
}
let i = 0;
while (i < lim) {
  print("top " + str(at(tw, i)) + " " + str(int(at(tc, i))));
  i = i + 1;
}
```
