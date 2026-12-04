---
midad: "0.1"
module: report
---

# Order report

Totals are a function. The program is the `exec` block.

```fn
function total(prices: list): number {
  let sum = 0;
  for p in prices {
    sum = sum + int(p);
  }
  return sum;
}

function average(prices: list): float {
  return float(total(prices)) / float(len(prices));
}
```

```exec
let prices = [120, 45, 300, 16];
print("orders: " + str(len(prices)));
print("total: " + str(total(prices)));
print("average: " + str(average(prices)));
let units = idiv(total(prices), len(prices));
print("whole units per order: " + str(units));
```
