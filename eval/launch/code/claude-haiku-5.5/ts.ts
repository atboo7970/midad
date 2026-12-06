const sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";


const words = sentence
  .split(" ")
  .map((w) => w.replace(/^[.,;]+|[.,;]+$/g, "").toLowerCase());


const counts = new Map<string, number>();
for (const w of words) {
  counts.set(w, (counts.get(w) ?? 0) + 1);
}


const ranked = [...counts.entries()].sort((a, b) => {
  if (b[1] !== a[1]) return b[1] - a[1];
  return a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0;
});


const lines: string[] = [
  `words ${words.length}`,
  `distinct ${counts.size}`,
  ...ranked.slice(0, 3).map(([word, count]) => `top ${word} ${count}`),
];


console.log(lines.join("\n"));
