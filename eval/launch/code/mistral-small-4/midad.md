---
midad: "0.1"
module: word_report


```fn
function clean(word: string): string {
  let trimmed = trim(word);
  if (contains(trimmed, ".")) {
    trimmed = replace(trimmed, ".", "");
  };
  if (contains(trimmed, ",")) {
    trimmed = replace(trimmed, ",", "");
  };
  if (contains(trimmed, ";")) {
    trimmed = replace(trimmed, ";", "");
  };
  return lower(trimmed);
}


function count_words(sentence: string): list {
  let words = split(sentence, " ");
  let cleaned = [];
  for w in words {
    push(cleaned, clean(str(w)));
  };
  return cleaned;
}


function build_frequency(words: list): map {
  let freq = {};
  for w in words {
    let key = str(w);
    if (has(freq, key)) {
      let current = int(get(freq, key));
      put(freq, key, current + 1);
    } else {
      put(freq, key, 1);
    };
  };
  return freq;
}


function sort_by_frequency(freq: map): list {
  let items = keys(freq);
  let sorted = [];
  for k in items {
    push(sorted, {"word": str(k), "count": int(get(freq, k))});
  };
  let swapped;
  repeat {
    swapped = false;
    for i in 0..(len(sorted) - 1) {
      let a = at(sorted, i);
      let b = at(sorted, i + 1);
      if (int(get(a, "count")) < int(get(b, "count"))) {
        sorted = put(sorted, i, b);
        sorted = put(sorted, i + 1, a);
        swapped = true;
      } else if (int(get(a, "count")) == int(get(b, "count)")) {
        if (str(get(a, "word")) > str(get(b, "word"))) {
          sorted = put(sorted, i, b);
          sorted = put(sorted, i + 1, a);
          swapped = true;
        };
      };
    };
  } while (swapped);
  return sorted;
}
```


```exec
let sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";
let words = count_words(sentence);
let freq = build_frequency(words);
let sorted = sort_by_frequency(freq);


print("words " + str(len(words)));
print("distinct " + str(len(freq)));


let top_count = 3;
if (len(sorted) < top_count) {
  top_count = len(sorted);
};


for i in 0..top_count {
  let item = at(sorted, i);
  print("top " + str(get(item, "word")) + " " + str(get(item, "count")));
};
2nd Opinion
Jump to latest response
Tools

All chats are private. AI can make mistakes.
