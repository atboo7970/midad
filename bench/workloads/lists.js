const xs = [];
for (let i = 0; i < 20000; i++) xs.push(i);
let sum = 0;
for (const v of xs) sum += v;
console.log(sum);
