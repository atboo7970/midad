let a = 1, b = 1;
for (let i = 3; i <= 20; i++) { const c = a + b; a = b; b = c; }
console.log(b);
