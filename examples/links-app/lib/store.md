---
midad: "0.1"
module: store
---

# Links

The only file that touches the links. A code is generated here, so two links
can never share one, and the hit counter moves only in `visit`.

```state
links: list = [];
next_id: number = 1;
```

```fn
function short_code(n: number): string {
  // Bijective base 32 over an alphabet with no look-alikes: no `0`/`o`, no
  // `1`/`l`/`i`. A code is read aloud and typed by hand, so the first one is
  // "2", not "0".
  const alphabet = "23456789abcdefghjkmnpqrstuvwxyz";
  let out = "";
  let v = n;
  while (v > 0) {
    let d = (v - 1) % 32;
    out = substr(alphabet, d, 1) + out;
    v = idiv(v - 1 - d, 32);
  }
  return out;
}

function add_link(url: string): map {
  let link = {"id": next_id, "code": short_code(next_id), "url": url, "hits": 0};
  links = push(links, link);
  next_id = next_id + 1;
  return link;
}

function all_links(): list {
  return links;
}

function find_code(code: string): option {
  let i = 0;
  while (i < len(links)) {
    if (get(at(links, i), "code") == code) {
      return Some(at(links, i));
    }
    i = i + 1;
  }
  return None;
}

function visit(code: string): boolean {
  let i = 0;
  while (i < len(links)) {
    let link = at(links, i);
    if (get(link, "code") == code) {
      let bumped = {"id": get(link, "id"), "code": get(link, "code"), "url": get(link, "url"), "hits": int(get(link, "hits")) + 1};
      links = set_at(links, i, bumped);
      return true;
    }
    i = i + 1;
  }
  return false;
}
```
