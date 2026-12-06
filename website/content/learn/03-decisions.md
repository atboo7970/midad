---
title: "3. Decisions and loops"
description: The third stage of the path: if and else, while with break and continue, for over a list, and why a condition has to be a boolean.
---

# 3. Decisions and loops

After this stage you can make a program take one path or another, and repeat work
over a list without writing the same line ten times.

## A condition is a boolean

```text
if (n > 5) { ... } else { ... }
```

`n > 5` is a `boolean`, and that is the only thing an `if` accepts. There is no
truthiness here: a number is not true when it is not zero, and a string is not
true when it is not empty. This is refused before the program runs:

````midad check:E0230
---
midad: "0.1"
module: truthy
---

```exec
const n = 1;
if (n) { print("yes"); }
```
````

Write the comparison you mean - `if (n != 0)`, or `if (len(name) > 0)` - and
the checker can tell you when it is not a boolean at all.

Branches chain the way you would expect, and the first one that matches wins:

````midad run branches.md
---
midad: "0.1"
module: branches
---

```exec
const n = 3;
if (n > 5) {
  print("five");
} else if (n > 2) {
  print("two");
} else {
  print("none");
}
```
````
```output
two
```

## Loops that stop

`while` repeats while its condition is a boolean, and `break` and `continue` do
what they say. Both are statements, so they sit inside the block:

````midad run while.md
---
midad: "0.1"
module: while
---

```exec
let i = 0;
let kept = 0;
while (i < 6) {
  i = i + 1;
  if (i == 2) { continue; }
  if (i == 5) { break; }
  kept = kept + i;
}
print(str(kept));
```
````
```output
8
```

Read that output carefully, because it is the whole of loop control in one
number: `1` and `3` and `4` were added, `2` was skipped by `continue`, and the
loop ended at `5` before `5` itself was added.

## Loops over a list

`for x in xs` visits each element, in order, once:

````midad run foreach.md
---
midad: "0.1"
module: foreach
---

```exec
let total = 0;
for price in [120, 45, 300] {
  total = total + price;
}
print(str(total));
```
````
```output
465
```

A map is not iterable directly. Ask for its keys, then look each value up:
`for k in keys(m) { print(k + " " + str(get(m, k))); }`.

There is also `par`, for a loop whose iterations do not depend on each other:
`par k in 0..100 with sum { sum = sum + k; }`. It is in
[Control flow](../handbook/control-flow.md), and it is not needed until a loop is
slow enough to measure.

## Checkpoint

- Write the condition that runs a block only when a list is empty.
- Say what `continue` does differently from `break`, in one sentence each.
- Predict what `for x in [2, 4, 6] { if (x > 3) { break; } print(str(x)); }`
  prints.

## Exercise

Print the total of `[120, 45, 300, 20]`, but stop before adding the first value
over `200`. The answer is `165`: `120` and `45` are added, `300` ends the loop,
and `20` is never reached.

````midad run cutoff.md
---
midad: "0.1"
module: cutoff
---

```exec
let prices = [120, 45, 300, 20];
let total = 0;
for price in prices {
  if (price > 200) { break; }
  total = total + price;
}
print(str(total));
```
````
```output
165
```

`continue` would have been wrong there: it skips one value and keeps going, so
the `20` would have been added and the answer would have been `185`. `break`
ends the loop.

## Where to go deeper

[Control flow](../handbook/control-flow.md) has `par`, the operator precedence
table and the rest of the expression grammar.

Next: [4. Functions](04-functions.md).
