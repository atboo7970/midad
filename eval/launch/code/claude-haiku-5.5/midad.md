---
midad: "0.1"
module: word_report
---


```fn
function is_punct(c: string): boolean {
  return c == "." || c == "," || c == ";";
}


function clean(w: string): string {
  let cs = chars(w);
  let lo = 0;
  let hi = len(cs) - 1;
  while (lo <= hi && is_punct(str(at(cs, lo)))) {
    lo = lo + 1;
  }
  while (hi >= lo && is_punct(str(at(cs, hi)))) {
    hi = hi - 1;
  }
  let out = "";
  let i = lo;
  while (i <= hi) {
    out = out + str(at(cs, i));
    i = i + 1;
  }
  return lower(out);
}
```


```exec
let sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";


let words = [];
for w in split(sentence, " ") {
  words = push(words, clean(str(w)));
}


let counts = {};
let distinct = 0;
for w in words {
  let k = str(w);
  let c = int(unwrap_or(get(counts, k), 0));
  if (c == 0) {
    distinct = distinct + 1;
  }
  counts = put(counts, k, c + 1);
}


print("words " + str(len(words)));
print("distinct " + str(distinct));


let taken = {};
let shown = 0;
while (shown < 3 && shown < distinct) {
  let best = "";
  let bestc = -1;
  let ks = keys(counts);
  for k in ks {
    let kk = str(k);
    if (has(taken, kk) == false) {
      let kc = int(unwrap_or(get(counts, kk), 0));
      if (kc > bestc || (kc == bestc && kk < best)) {
        best = kk;
        bestc = kc;
      }
    }
  }
  print("top " + best + " " + str(bestc));
  taken = put(taken, best, true);
  shown = shown + 1;
}
```
