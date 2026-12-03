---
midad: "0.1"
module: view
---

# View

The HTML. It is a function, so the route in `main.md` renders it with
`page(all_notes())`.

```fn
function page(notes: list): string {
  let count = len(notes);
  let head = "<!doctype html><html><head><title>Notes</title></head><body>";
  let title = "<h1>Notes (" + str(count) + ")</h1>";
  let items = "<ul>";
  let i = 0;
  while (i < count) {
    items = items + "<li>" + str(get(at(notes, i), "title")) + "</li>";
    i = i + 1;
  }
  return head + title + items + "</ul></body></html>";
}
```
