const sentence =
  "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox.";


const words = sentence
  .split(" ")
  .map((word) => word.replace(/^[.,;]+|[.,;]+$/g, "").toLowerCase());


const counts = new Map<string, number>();
for (const word of words) {
  counts.set(word, (counts.get(word) ?? 0) + 1);
}


const topWords = [...counts.entries()]
  .sort(([wordA, countA], [wordB, countB]) =>
    countB - countA || (wordA < wordB ? -1 : wordA > wordB ? 1 : 0),
  )
  .slice(0, 3);


console.log(`words ${words.length}`);
console.log(`distinct ${counts.size}`);
for (const [word, count] of topWords) {
  console.log(`top ${word} ${count}`);
}
