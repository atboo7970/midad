---
midad: "0.1"
module: validate
---

# Validation

One function, one job: turn a request into either an empty string (fine) or the
sentence that explains what is wrong. The route decides what to do with it.

```fn
function check_note(req: map): string {
  if (not has(req, "body")) {
    return "body is required";
  }
  let body = get(req, "body");
  if (type_of(body) != "map") {
    return "body must be a JSON object";
  }
  if (not has(body, "title")) {
    return "title is required";
  }
  if (type_of(get(body, "title")) != "string") {
    return "title must be a string";
  }
  if (len(trim(get(body, "title"))) == 0) {
    return "title must not be empty";
  }
  if (len(trim(get(body, "title"))) > 200) {
    return "title must be 200 characters or fewer";
  }
  return "";
}
```
