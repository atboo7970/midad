const sentence: string = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";
const parts: string[] = sentence.split(" ");
const counts: Map<string, number> = new Map();
for (const p of parts) {
  const w = p.toLowerCase().replace(/[.,;]/g, "");
  counts.set(w, (counts.get(w) ?? 0) + 1);
}
const order = Array.from(counts.entries()).sort((a, b) => {
  if (a[1] !== b[1]) return b[1] - a[1];
  return a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0;
});
console.log(`words ${parts.length}`);
console.log(`distinct ${counts.size}`);
for (const [w, c] of order.slice(0, 3)) console.log(`top ${w} ${c}`);
