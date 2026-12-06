---
midad: "0.1"
module: word_report
---
```exec
const sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";
let raw_words = split(sentence, " ");
let counts = {};
let total = 0;


for raw in raw_words {
  let word = lower(str(raw));
  let letters = chars(word);
  let first = 0;
  let last = len(letters) - 1;


  while (first < len(letters) && contains(".,;", str(at(letters, first)))) {
    first = first + 1;
  }
  while (last >= first && contains(".,;", str(at(letters, last)))) {
    last = last - 1;
  }


  let clean = "";
  let j = first;
  while (j <= last) {
    clean = clean + str(at(letters, j));
    j = j + 1;
  }


  counts = put(counts, clean, unwrap_or(get(counts, clean), 0) + 1);
  total = total + 1;
}


let selected = {};
let distinct = len(keys(counts));
print("words " + str(total));
print("distinct " + str(distinct));


let rank = 0;
while (rank < 3 && rank < distinct) {
  let best = "";
  let best_count = -1;


  for candidate in keys(counts) {
    let name = str(candidate);
    let count = int(unwrap_or(get(counts, name), 0));
    if (!has(selected, name) && (count > best_count || (count == best_count && name < best))) {
      best = name;
      best_count = count;
    }
  }


  print("top " + best + " " + str(best_count));
  selected = put(selected, best, true);
  rank = rank + 1;
}
```
