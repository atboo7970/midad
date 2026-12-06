---
title: Validation
description: The validate module of the midad web library: each check answers one sentence naming the field, so every 400 a client sees reads the same way.
---

Each check answers `""` when the request is fine, or one sentence that names the
field and what is wrong with it. A route turns that sentence into a 400 and never
invents its own wording, so every error a client sees reads the same way.

| Function | Answers |
| --- | --- |
| `validate.check_text(req, name, max_len)` | `""`, or a sentence about a missing, empty or over-long field |
| `validate.check_int(req, name)` | `""`, or a sentence about a value that is not a whole number |
| `validate.check_first(problems)` | the first sentence that is not `""` |

`check_int` accepts a JSON integer and a numeric string, because a form body
carries everything as a string. It refuses `3.5`: `type_of` names the two kinds
of number apart, `int` and `float`, and there is no `number` value to test for.
A JSON `3` is an `int` and passes.

## Each check, and what it says

````midad run validate-example.md
---
midad: "0.1"
module: validate_example
imports:
  - ./request.md
  - ./validate.md
---

```exec
let empty: map = {"body": {}};
let blank: map = {"body": {"title": "   "}};
let good: map = {"body": {"title": "buy ink", "n": 3}};
let frac: map = {"body": {"n": 3.5}};
let strn: map = {"body": {"n": "12"}};
let long_title = "";
let i = 0;
while (i < 201) {
  long_title = long_title + "x";
  i = i + 1;
}
let long: map = {"body": {"title": long_title}};
print("[" + validate.check_text(empty, "title", 200) + "]");
print("[" + validate.check_text(blank, "title", 200) + "]");
print("[" + validate.check_text(long, "title", 200) + "]");
print("[" + validate.check_text(good, "title", 200) + "]");
print("[" + validate.check_int(good, "n") + "]");
print("[" + validate.check_int(frac, "n") + "]");
print("[" + validate.check_int(strn, "n") + "]");
print("[" + validate.check_first(["", "`a` is required", "`b` must be a whole number"]) + "]");
```
````

```output
[`title` is required]
[`title` must not be empty]
[`title` must be 200 characters or fewer]
[]
[]
[`n` must be a whole number]
[]
[`a` is required]
```

## The module as it ships

```lib lib/midad-web/validate.md
```
