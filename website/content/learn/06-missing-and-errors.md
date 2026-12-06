---
title: "6. Missing values and errors"
description: The sixth stage of the path: option for a value that may be missing, result for a call that may fail, and the three ways to look inside one.
---

# 6. Missing values and errors

After this stage you can say, in a function's signature, that it might have no
answer or might fail, and handle both without a crash.

## Two types, no exceptions

There are no exceptions in midad. A function that may have nothing to answer
says so in its return type, and one that may fail says that instead:

| type | the two values it holds |
| --- | --- |
| `option` | `Some(value)` or `None` |
| `result` | `Ok(value)` or `Err(reason)` |

`option` is for absence - a missing key, a file that is not there, a search that
found nothing. `result` is for failure - a call that could not do what it
promised, with a reason you can print.

Because the type is in the signature, the checker knows. A caller that ignores
the empty case is not making a mistake the program finds at three in the morning;
it is making one the checker finds before the program runs.

## Three ways to look inside

There is no `match`. You look inside with `if let`, you ask `is_none` / `is_ok`,
or you take a default with `unwrap_or`. And `?` inside a function hands the empty
case straight back to the caller.

````midad run options.md
---
midad: "0.1"
module: options
---

```fn
function parse_pages(text: string): option {
  const n = int.parse(text)?;
  if (n < 1) {
    return None;
  }
  return Some(n);
}

function ratio(a: number, b: number): result {
  if (b == 0) {
    return Err("cannot divide by zero");
  }
  return Ok(idiv(a, b));
}
```

```exec
print(str(unwrap_or(parse_pages("412"), 0)));
print(str(is_none(parse_pages("many"))));

if let Ok(v) = ratio(412, 4) {
  print("ratio " + str(v));
}
if let Err(e) = ratio(412, 0) {
  print(e);
}
```
````
```output
412
true
ratio 103
cannot divide by zero
```

Four things in that program are worth naming.

`int.parse(text)?` is the `?`. If the text is not a whole number it answers
`None`, and the `?` returns `None` from `parse_pages` on the spot - the `if (n <
1)` line is never reached. Inside a function returning `result`, the same `?`
returns the `Err` instead. A `?` in a function that returns neither is a compile
error.

`unwrap_or(x, 0)` is the shortest way to handle the empty case when a default is
honest. It works on both types: an `option` gives its value or the default, a
`result` gives its `Ok` value or the default.

`if let Ok(v) = ...` runs its block only when the call succeeded, and binds `v`
inside it. The `if let Err(e) = ...` line after it is the other branch, written
as a second test rather than an `else`.

`is_none` and `is_ok` answer a `boolean` when you only need to know which case
you are in and do not need the value.

## Checkpoint

- Say which type you would put on a function that reads a setting which may not
  be there, and which on one that connects to a database.
- Explain what `?` does in a function declared `: option`, in one sentence.
- Name the three ways to get a value out of an `option`.

## Exercise

Write `half(n: number): result` that answers `Ok(n / 2)` for an even number and
`Err("odd")` for an odd one, then print the result for `8` and for `7`.

````midad run half.md
---
midad: "0.1"
module: half
---

```fn
function half(n: number): result {
  if (idiv(n, 2) * 2 != n) {
    return Err("odd");
  }
  return Ok(n / 2);
}
```

```exec
if let Ok(v) = half(8) {
  print("half " + str(v));
}
if let Err(e) = half(7) {
  print("7 is " + e);
}
```
````
```output
half 4
7 is odd
```

## Where to go deeper

`option`, `result`, `null` and the difference between `null` and `None` are on
[Types and values](../handbook/types.md). Two more worked recipes are in the
[Cookbook](../cookbook.md): a function that can fail with `?`, and one that may
have no answer.

Next: [7. Files and grants](07-files-and-grants.md).
