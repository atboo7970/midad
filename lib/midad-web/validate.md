---
midad: "0.1"
module: validate
imports:
  - ./request.md
---

# Validate

Each check returns `""` when the request is fine, or one sentence that names the
field and what is wrong with it. A route turns that sentence into a 400 and never
invents its own wording, so every error a client sees reads the same way.

```fn
function check_text(req: map, name: string, max_len: number): string {
  let v = request.field(req, name);
  if (is_none(v)) {
    return "`" + name + "` is required";
  }
  let text = request.text(req, name);
  if (len(text) == 0) {
    return "`" + name + "` must not be empty";
  }
  if (len(text) > max_len) {
    return "`" + name + "` must be " + str(max_len) + " characters or fewer";
  }
  return "";
}

function check_int(req: map, name: string): string {
  let v = request.field(req, name);
  if (is_none(v)) {
    return "`" + name + "` is required";
  }
  if let Some(x) = v {
    // type_of names the two kinds of number apart ("int" and "float"), and
    // there is no "number" value. A JSON 3 is an int; 3.5 and 3.0 are floats
    // and are not whole numbers for this check.
    if (type_of(x) == "int") {
      return "";
    }
    if (type_of(x) == "string" && is_some(int.parse(str(x)))) {
      return "";
    }
  }
  return "`" + name + "` must be a whole number";
}

function check_first(problems: list): string {
  let i = 0;
  while (i < len(problems)) {
    let p = str(at(problems, i));
    if (len(p) > 0) {
      return p;
    }
    i = i + 1;
  }
  return "";
}
```
