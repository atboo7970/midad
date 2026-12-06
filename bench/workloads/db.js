// A group-by over 200,000 records: the CPU side of a query, no storage engine.
const sums = new Map();
const counts = new Map();
for (let i = 0; i < 200000; i++) {
  const key = "r" + (i % 97);
  const amount = (i * 7) % 1000;
  sums.set(key, (sums.get(key) || 0) + amount);
  counts.set(key, (counts.get(key) || 0) + 1);
}
let total = 0;
const out = [];
for (let k = 0; k < 97; k++) {
  const key = "r" + k;
  total += sums.get(key) || 0;
  out.push(key + "=" + (sums.get(key) || 0) + "/" + (counts.get(key) || 0));
}
out.push("total=" + total);
console.log(out.join("\n"));
