```fn
function solve(n: number): list {
  let out = [];
  let i = 1;
  while (i <= n) {
    if (i % 15 == 0) {
      push(out, "FizzBuzz");
    } else {
      if (i % 3 == 0) {
        push(out, "Fizz");
      } else {
        if (i % 5 == 0) {
          push(out, "Buzz");
        } else {
          push(out, str(i));
        }
      }
    }
    i = i + 1;
  }
  return out;
}
```
