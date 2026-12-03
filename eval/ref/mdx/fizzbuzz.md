```fn
function solve(n: number): list {
  let out = [];
  let i = 1;
  while (i <= n) {
    if (i % 15 == 0) {
      out = push(out, "FizzBuzz");
    } else {
      if (i % 3 == 0) {
        out = push(out, "Fizz");
      } else {
        if (i % 5 == 0) {
          out = push(out, "Buzz");
        } else {
          out = push(out, str(i));
        }
      }
    }
    i = i + 1;
  }
  return out;
}
```
