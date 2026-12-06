---
format: midad/1
---


```fn
function clean(word: string): string {
  let trimmed = trim(word);
  if (contains(trimmed, ".")) {
    trimmed = replace(trimmed, ".", "");
  }
  if (contains(trimmed, ",")) {
    trimmed = replace(trimmed, ",", "");
  }
  if (contains(trimmed, ";")) {
    trimmed = replace(trimmed, ";", "");
  }
  return lower(trimmed);
}


function count_words(sentence: string): map {
  let words = split(sentence, " ");
  let counts = {};
  for word in words {
    let cleaned = clean(word);
    if (has(counts, cleaned)) {
      counts = put(counts, cleaned, int(get(counts, cleaned)) + 1);
    } else {
      counts = put(counts, cleaned, 1);
    }
  }
  return counts;
}


function top_words(counts: map): list {
  let items = keys(counts);
  let list = [];
  for item in items {
    list = push(list, {
      "word": str(item),
      "count": int(get(counts, item))
    });
  }
  let sorted = [];
  while (len(list) > 0) {
    let max = 0;
    let max_index = 0;
    for i in 0..len(list) {
      if (int(get(list, i).count) > max) {
        max = int(get(list, i).count);
        max_index = i;
      } else if (int(get(list, i).count) == max) {
        if (str(get(list, max_index).word) > str(get(list, i).word)) {
          max_index = i;
        }
      }
    }
    sorted = push(sorted, get(list, max_index));
    list = push(list.slice(0, max_index), list.slice(max_index + 1));
  }
  return sorted;
}
```


```exec
let sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";
let counts = count_words(sentence);
let total_words = len(split(sentence, " "));
let distinct_words = len(counts);
let top = top_words(counts);


print("words " + str(total_words));
print("distinct " + str(distinct_words));
for i in 0..len(top) {
  if (i < 3) {
    print("top " + str(get(top, i).word) + " " + str(get(top, i).count));
  }
}
```
