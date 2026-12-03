---
midad: "0.1"
module: fizzbuzz
---

```exec
let i = 1;
while (i <= 15) {
  if (i % 15 == 0) {
    print("FizzBuzz");
  } else {
    if (i % 3 == 0) {
      print("Fizz");
    } else {
      if (i % 5 == 0) {
        print("Buzz");
      } else {
        print(str(i));
      }
    }
  }
  i = i + 1;
}
```
