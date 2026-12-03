const m = new Map();
for (let i = 0; i < 20000; i++) m.set("k" + i, i);
console.log(m.size);
