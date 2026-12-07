---
midad: "0.1"
module: results
entry: main
permissions: {}
---

# Results

`result` is `Ok(value)` or `Err(message)`. `is_ok` and `is_err` test one, and
`if let Err(message) = ...` takes the message out without a second test.

```fn
function main() {
  let good = Ok(37.5);
  let bad = Err("quantity cannot be negative: -2");
  if is_ok(good) {
    print("total: " + str(unwrap_or(good, 0.0)));
  }
  if is_err(bad) {
    print("the second value is an error");
  }
  if let Err(message) = bad {
    print("refused: " + message);
  }
}
```
