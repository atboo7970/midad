---
title: "5. Lists, maps and copies"
description: The fifth stage of the path: building lists and maps, the builtins that change them in place, what each one answers, and why a second binding never sees the change.
---

# 5. Lists, maps and copies

After this stage you can build a list or a map, change it with the builtin that
fits, and say what each of those calls answers.

## Two shapes

```text
[1, 2, 3]                       a list, ordered, elements are any
{"title": "Dune", "pages": 412} a map, string keys
```

`len` counts either one, `at` reads a list by position, `get` reads a map by key,
and `keys` lists a map's keys. What comes back out is `any`: the checker will not
let you add it to a number until you convert it, which is the `int(...)` from the
last stage.

## Six calls that change the value

These change the list or map you hand them, in place. No assignment is needed,
and none of them returns a new collection:

| call | what it changes | what it answers |
| --- | --- | --- |
| `push(xs, x)` | adds `x` to the end | nothing |
| `set_at(xs, i, v)` | replaces the element at `i` | nothing |
| `sort(xs)` | orders the list | nothing |
| `remove_at(xs, i)` | takes the element at `i` out | the element it removed |
| `put(m, k, v)` | nothing: it answers a new map with that key added or replaced | the new map |
| `del(m, k)` | nothing: it answers a new map without that key | the new map |

The first three answer nothing, so using the answer is a diagnostic rather than
a value:

````midad check:E0260
---
midad: "0.1"
module: voidcall
---

```exec
let xs = [1];
let r = push(xs, 2);
print(str(r));
```
````

That is a real trap coming from languages where `push` returns the list. Here
the call is a statement on its own line, and the variable you already have is
the one that changed.

````midad run mutate.md
---
midad: "0.1"
module: mutate
---

```exec
let xs = ["b", "a"];
sort(xs);
print(str(xs));

let gone = remove_at(xs, 0);
print(gone);
print(str(xs));

let m = {"pages": 412};
m = put(m, "read", true);
print(str(keys(m)));
```
````
```output
["a","b"]
a
["b"]
["pages","read"]
```

## Assignment copies

`let b = a;` copies the value. A second binding never sees a change made through
the first, which removes a whole class of bug:

````midad run copies.md
---
midad: "0.1"
module: copies
---

```exec
let u = [1];
let v = u;
push(v, 2);
print(str(u));
print(str(v));
```
````
```output
[1]
[1,2]
```

The rule to hold on to: a builtin changes the value behind the name you pass it,
and it never changes a copy that another name holds. If you want two independent
lists, copy by assigning; if you want one list that two parts of the program
share, pass the same name.

## Checkpoint

- Say what `push` answers, and what happens if you use that answer.
- Predict `let a = [1]; let b = a; push(b, 2); print(str(a));`.
- Name the call that reads a map's keys, and the call that reads one value by
  key.

## Exercise

Start with `["tea", "coffee"]`, add `"water"`, sort the list, then take the first
element out and print both the element you took and what is left.

````midad run drinks.md
---
midad: "0.1"
module: drinks
---

```exec
let drinks = ["tea", "coffee"];
push(drinks, "water");
sort(drinks);
let gone = remove_at(drinks, 0);
print(gone);
print(str(drinks));
```
````
```output
coffee
["tea","water"]
```

## Where to go deeper

[Mutation and copying](../handbook/mutation.md) lists the same six calls and the
one place where `midad spec` and the runtime disagree about them; the
[builtins reference](../reference/builtins.md) has every list and map call with
its parameter sets.

Next: [6. Missing values and errors](06-missing-and-errors.md).
