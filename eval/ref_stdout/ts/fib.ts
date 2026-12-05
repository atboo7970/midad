let a: number = 1, b: number = 1;
for (let i: number = 3; i <= 20; i++) { const c: number = a + b; a = b; b = c; }
console.log(b);
