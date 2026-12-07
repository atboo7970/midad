---
midad: "0.1"
module: notes_file
entry: main
permissions:
  fs_read: ["stock.txt"]
---

# A file read under a grant

`read_file` takes a path that resolves against the program's own directory, and
it is gated: the grant above names `stock.txt` and nothing else, so this program
can read that one file and no other. A path the grant does not name is refused,
which is the point of the capability model.

```fn
function main() {
  let loaded = read_file("stock.txt");
  if is_none(loaded) {
    print("read refused");
    return;
  }
  let text = unwrap_or(loaded, "");
  let lines = split(text, "\n");
  print("lines: " + str(len(lines)));
  let i = 0;
  let total = 0;
  while (i < len(lines)) {
    let line = str(at(lines, i));
    if (line != "") {
      let parts = split(line, " ");
      if (len(parts) == 2) {
        total = total + int(at(parts, 1));
      }
    }
    i = i + 1;
  }
  print("units: " + str(total));
}
```
