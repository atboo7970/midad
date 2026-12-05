let found: number = 0;
let n: number = 2;
const out: string[] = [];
while (found < 10) {
  let isP: boolean = true;
  for (let d: number = 2; d * d <= n; d++) if (n % d === 0) isP = false;
  if (isP) {
    out.push(String(n));
    found++;
  }
  n++;
}
console.log(out.join(" "));
