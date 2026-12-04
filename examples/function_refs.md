---
midad: "0.1"
module: function_refs
---

# Passing functions by name

A parameter typed `fn` takes the name of a function. There are no closures and
no function values: the compiler writes one ordinary copy of the callee for each
function name it is called with, so every backend runs plain code, and the
program's permissions apply to the function you pass like to any other call.

```fn
function double(n: number): number {
  return n * 2;
}

function square(n: number): number {
  return n * n;
}

function shout(s: string): string {
  return s + "!";
}

function twice(f: fn, x: number): number {
  return f(f(x));
}

function twice_text(f: fn, x: string): string {
  return f(f(x));
}

function sum_to(n: number, f: fn): number {
  let total = 0;
  let i = 1;
  while (i <= n) {
    total = total + f(i);
    i = i + 1;
  }
  return total;
}

function sum_list(xs: list, f: fn): number {
  let total = 0;
  for x in xs {
    total = total + f(int(x));
  }
  return total;
}

function show(f: fn, n: number): string {
  return f(n);
}

function sum_squares_via(n: number, g: fn): number {
  return sum_to(n, g);
}
```

```exec
print(str(twice(double, 3)));
print(str(twice(square, 3)));
print(twice_text(shout, "hi"));
print(str(sum_to(4, square)));
print(str(sum_squares_via(4, double)));
print(str(sum_list([1, 2, 3], square)));
print(show(str, 42));
```
