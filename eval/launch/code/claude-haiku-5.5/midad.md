---
midad: 1
---


```fn
function clean(raw: string): string {
  let cs = chars(lower(trim(raw)));
  let lo = 0;
  let hi = len(cs);
  while (lo < hi && contains(".,;", str(at(cs, lo)))) {
    lo = lo + 1;
  }
  while (hi > lo && contains(".,;", str(at(cs, hi - 1)))) {
    hi = hi - 1;
  }
  let out = "";
  let j = lo;
  while (j < hi) {
    out = out + str(at(cs, j));
    j = j + 1;
  }
  return out;
}
```


```exec
let sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";
let parts = split(sentence, " ");
let counts = {};
for p in parts {
  let w = clean(str(p));
  let c = 0;
  if let Some(v) = get(counts, w) {
    c = int(v);
  }
  counts = put(counts, w, c + 1);
}


let words = keys(counts);
let distinct = len(words);
print("words " + str(len(parts)));
print("distinct " + str(distinct));


let taken = {};
let round = 0;
while (round < 3 && round < distinct) {
  let found = false;
  let best = "";
  let bestc = 0;
  for k in words {
    let key = str(k);
    if (!has(taken, key)) {
      let c = int(unwrap_or(get(counts, key), 0));
      if (!found || c > bestc || (c == bestc && key < best)) {
        best = key;
        bestc = c;
        found = true;
      }
    }
  }
  taken = put(taken, best, true);
  print("top " + best + " " + str(bestc));
  round = round + 1;
}
```
