const sentence =
  "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";


// Split on single spaces, strip leading/trailing '.', ',', ';', and lowercase.
const words: string[] = sentence
  .split(" ")
  .map((raw) => raw.replace(/^[.,;]+/, "").replace(/[.,;]+$/, "").toLowerCase());


// Count occurrences of each distinct word.
const counts = new Map<string, number>();
for (const word of words) {
  counts.set(word, (counts.get(word) ?? 0) + 1);
}


// Most frequent first; ties broken alphabetically (a before b).
const ranked: [string, number][] = [...counts.entries()].sort((a, b) => {
  if (b[1] !== a[1]) {
    return b[1] - a[1];
  }
  return a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0;
});


console.log(`words ${words.length}`);
console.log(`distinct ${counts.size}`);
for (const [word, count] of ranked.slice(0, 3)) {
  console.log(`top ${word} ${count}`);
}
