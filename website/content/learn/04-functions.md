---
title: "4. Functions"
description: The fourth stage of the path: declaring functions with typed parameters and a return type, recursion, and passing a function name to a fn parameter.
---

# 4. Functions

After this stage you can move code into a function, give it typed parameters and
a return type, and call it from anywhere in the file.

## A function is a fn block

```text
function name(parameter: type, ...): return_type { ... }
```

Every parameter is typed and the return type is required. The return type is
what makes the checker useful: a function that promises a `number` cannot
quietly answer nothing, and one that can fall off its end is `E0210`.

````midad run functions.md
---
midad: "0.1"
module: functions
---

```fn
function square(n: number): number {
  return n * n;
}

function shout(text: string): string {
  return upper(text) + "!";
}
```

```exec
print(str(square(7)));
print(shout("midad"));
```
````
```output
49
MIDAD!
```

A function with nothing to answer is declared `: void` and may use a bare
`return;` to leave early.

## A function can call itself

There is no special form for recursion; the name is in scope inside its own
body, and the depth limit is a runtime error rather than a crash:

````midad run recursion.md
---
midad: "0.1"
module: recursion
---

```fn
function sum_to(n: number): number {
  if (n <= 0) {
    return 0;
  }
  return n + sum_to(n - 1);
}
```

```exec
print(str(sum_to(100)));
```
````
```output
5050
```

The `if (n <= 0)` line is not decoration. Without a case that returns before the
recursive call, the function never stops, and the runtime ends it with a named
error once the stack limit is reached.

## Passing a function by name

A parameter typed `fn` takes the name of a function, with no parentheses. It is
a compile-time feature, not a value: the name cannot be stored in a list, bound
with `let`, returned, or computed at run time, and there are no closures.

````midad run higher.md
---
midad: "0.1"
module: higher
---

```fn
function double(n: number): number {
  return n * 2;
}

function add_one(n: number): number {
  return n + 1;
}

function twice(f: fn, n: number): number {
  return f(f(n));
}
```

```exec
print(str(twice(double, 3)));
print(str(twice(add_one, 3)));
```
````
```output
12
5
```

## Checkpoint

- Say what happens when a function declared `: number` reaches its closing brace
  without returning, and which code reports it.
- Write the signature of a function that takes a list and answers whether it is
  empty.
- Explain why `twice(double, 3)` has no parentheses after `double`.

## Exercise

Write `biggest(xs: list): number`, which answers the largest number in a list
without sorting it. It needs the loop from stage 3, and it needs `int(...)`
around the element it reads: `at(list, i)` answers `any`, and `any` cannot be
compared to a number until it is converted.

````midad run biggest.md
---
midad: "0.1"
module: biggest
---

```fn
function biggest(xs: list): number {
  let best = 0;
  let i = 0;
  while (i < len(xs)) {
    let v = int(at(xs, i));
    if (v > best) {
      best = v;
    }
    i = i + 1;
  }
  return best;
}
```

```exec
print(str(biggest([3, 9, 4])));
print(str(biggest([-5, -2])));
```
````
```output
9
0
```

The second line is the interesting one: it answers `0`, which is wrong, because
`best` started at `0` and every element was smaller. Starting from the first
element instead of from zero is the fix, and it is the kind of bug that a
starting value always hides.

## Where to go deeper

[Functions](../handbook/functions.md) covers the rules around `fn` parameters,
`E0341` and `E0342`, the `W009` warning, and the naming conventions.

Next: [5. Lists, maps and copies](05-lists-and-maps.md).
