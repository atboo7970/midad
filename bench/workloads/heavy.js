let total = 0;
for (let i = 0; i < 2000000000; i++) {
  if (i % 7 === 0) total += i % 13;
  else total += 1;
}
console.log(total);
