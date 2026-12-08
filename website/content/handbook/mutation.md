---
title: Mutation and copying
description: Which builtins change a list or map in place, what each one answers, why a second binding never sees the change, and how E0260 catches a result that does not exist.
---

# Mutation and copying

A binding holds a value. Some builtins change the value a binding holds without
an assignment, which is why `push(xs, x);` is a statement and not `xs = push(...)`.
This page lists exactly which ones do that, what each one answers, and the rule
that changed on 2026-12-08: a map value is copied on put and on del.

## Which builtins change their argument

| builtin | what it changes | what it answers |
| --- | --- | --- |
| `push(xs, x)` | adds `x` to the end of the list | nothing |
| `set_at(xs, i, v)` | replaces the element at `i` | nothing |
| `sort(xs)` | orders the list in place | nothing |
| `remove_at(xs, i)` | takes the element at `i` out | the element it removed |
| `put(m, k, v)` | nothing: it answers a new map with that key added or replaced | the new map |
| `del(m, k)` | nothing: it answers a new map without that key | the new map |

The first three answer nothing, so using their result is a diagnostic (`E0260`)
rather than a value. `remove_at` answers the element it took out. `put` and
`del` answer a new map and leave the one you passed alone, because a map value
is copied on put and on del (2026-12-08), so their answer has to be used:
`m = put(m, key, value)`. A bare `put(m, key, value)` statement is `E0261`.

````exec
let xs = ["b", "a"];
sort(xs);
print(str(xs));

let gone = remove_at(xs, 0);
print(gone);
print(str(xs));

let m = {"pages": 412};
m = put(m, "read", true);
print(str(keys(m)));
````

```output
["a","b"]
a
["b"]
["pages","read"]
```

Using the answer of a builtin that has none is an error, not a silent `void`:

````exec
let xs = [1];
let r = push(xs, 2);
````

```error
E0260
```

## Assignment copies

`let b = a;` copies the value. Changing `b` afterwards leaves `a` alone, so a
list or a map cannot be changed through another binding by accident.

````exec
let u = [1];
let v = u;
push(v, 2);
print(str(u));
print(str(v));

let m = {"a": 1};
let n = m;
n = put(n, "b", 2);
print(str(keys(m)));
print(str(keys(n)));
````

```output
[1]
[1,2]
["a"]
["a","b"]
```

The rule to hold on to: a builtin changes the value behind the name you pass it.
It never changes a copy that another binding holds.

## Where this used to disagree

Until 2026-12-08 `midad spec --json` reported `mutates: false` for `put` and
`del` while the interpreter changed the map it was given and answered that same
map. The runtime was the side that was wrong. A map value is copied on put and
on del now, so `m = put(m, k, v)` is how a change is made, and a bare
`put(...)` statement is `E0261`.

Next: [functions](functions.md).
