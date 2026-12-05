let found = 0, n = 2, out = [];
while (found < 10) {
  let isP = true;
  for (let d = 2; d * d <= n; d++) if (n % d === 0) isP = false;
  if (isP) { out.push(String(n)); found++; }
  n++;
}
console.log(out.join(" "));
