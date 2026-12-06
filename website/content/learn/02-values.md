---
title: "2. Values and types"
description: The second stage of the path: the eight kinds of value, why nothing converts on its own, and how to convert on purpose.
---

# 2. Values and types

After this stage you can say what kind every value is, and convert on purpose
instead of hoping something does it for you.

## Eight kinds of value

Every value in midad is one of these:

| type | what it holds |
| --- | --- |
| `number` | a 64-bit integer |
| `float` | a 64-bit float |
| `string` | UTF-8 text |
| `boolean` | `true` or `false` |
| `list` | an ordered sequence |
| `map` | string keys to values |
| `option` | `Some(value)` or `None` |
| `result` | `Ok(value)` or `Err(reason)` |

`option` and `result` are stage 6. The other six are enough to write programs
with.

A literal tells you which type it is, and the spelling is the whole
distinction: `42` is a `number`, `42.0` is a `float`, `"42"` is a `string`.
They are three different values and none of them is the others.

## Nothing converts on its own

This is the rule that shapes the language, and it is enforced before the
program runs rather than at the line where it would have gone wrong:

````midad check:E0230
---
midad: "0.1"
module: mixed
---

```exec
const pages = 412;
print("pages: " + pages);
```
````

The same holds inside arithmetic. `1 + 1.0` is not `2.0` and it is not `2`; it
is an error, because adding an integer to a float would have to pick one, and
picking one silently is how a rounding bug gets written. Write `1.0`, or
convert with `float(1)`.

Division follows the same logic. `/` answers a `float` on every path, so `7 / 2`
is `3.5`, and integer division is a call with a name: `idiv(7, 2)` is `3`.

## Converting on purpose

Four calls cover almost everything you will do:

| call | answers |
| --- | --- |
| `str(x)` | a string, for any value |
| `int(x)` | a number, and refuses a string that is not a whole number |
| `float(x)` | a float |
| `type_of(x)` | a string naming the runtime kind of the value |

````midad run types.md
---
midad: "0.1"
module: types
---

```exec
print(str(7 / 2));
print(str(idiv(7, 2)));
print(str(1 + int("41")));
print("pages: " + str(412));
print(type_of(42));
print(type_of(42.0));
print(type_of("42"));
print(type_of(true));
```
````
```output
3.5
3
42
pages: 412
int
float
string
bool
```

Two things in that output are worth stopping on. `type_of` names the runtime
kind, and its names are not the type names: a `number` reports `int` and a
`boolean` reports `bool`. And `int("41")` worked because `"41"` is a whole
number; `int("41.5")` is a runtime error, not a rounding, so when the input
might be anything else use `int.parse` and handle the empty case in stage 6, or
`int_or` and take a default.

## Checkpoint

- Say which of `7`, `7.0` and `"7"` can be added to a `float` without a
  conversion, and which call converts each one.
- Predict the two lines `print(str(9 / 2)); print(str(idiv(9, 2)));` writes.
- Explain why `print("n: " + 1)` fails before it runs rather than printing
  `n: 1`.

## Exercise

Print three lines, each giving a value and the type `type_of` reports for it, in
the form `7 is int`: the integer `7`, the float `7.5`, and the string `"7"`.

````midad run labels.md
---
midad: "0.1"
module: labels
---

```exec
print(str(7) + " is " + type_of(7));
print(str(7.5) + " is " + type_of(7.5));
print("7 is " + type_of("7"));
```
````
```output
7 is int
7.5 is float
7 is string
```

The first line needs `str(7)` because `type_of` answers a string and a number
cannot join it on its own - the rule of the stage, used to solve the exercise
about the rule of the stage.

## Where to go deeper

The full type table, `null`, the `any` type and every conversion call are on
[Types and values](../handbook/types.md). The names the parser accepts are in
the generated [types reference](../reference/types.md), which is read out of the
binary at build time.
