---
format: midad
version: 1
---


```fn
function clean(word: string): string {
  let result = lower(word);
  result = replace(result, ".", "");
  result = replace(result, ",", "");
  result = replace(result, ";", "");
  return result;
}
```

```
const sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";
let counts = {};
let words = split(sentence, " ");
let word\_count = 0;


for raw in words {
  let word = clean(raw);
  let old\_count = int(unwrap\_or(get(counts, word), 0));
  counts = put(counts, word, old\_count + 1);
  word\_count = word\_count + 1;
}


let word\_keys = keys(counts);
print("words " + str(word\_count));
print("distinct " + str(len(word\_keys)));


let chosen = [];
let remaining = len(word\_keys);
let printed = 0;


while (printed < 3 && printed < remaining) {
  let best\_word = "";
  let best\_count = -1;


  for key in word\_keys {
    let word = str(key);
    if (!contains(chosen, word)) {
      let count = int(unwrap\_or(get(counts, word), 0));
      if (count > best\_count || (count == best\_count && (best\_word == "" || word < best\_word))) {
        best\_word = word;
        best\_count = count;
      }
    }
  }


  print("top " + best\_word + " " + str(best\_count));
  chosen = push(chosen, best\_word);
  printed = printed + 1;
}
```

```
