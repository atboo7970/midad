---
midad: "0.1"
module: store
---

# Store

The only file that touches the notes themselves. Every change goes through a
function here, so there is one place to look when a note is wrong.

```state
notes: list = [];
next_id: number = 1;
```

```fn
function add_note(title: string): map {
  let note = {"id": next_id, "title": trim(title), "done": false};
  notes = push(notes, note);
  next_id = next_id + 1;
  return note;
}

function all_notes(): list {
  return notes;
}

function find_note(id: number): option {
  let i = 0;
  while (i < len(notes)) {
    if (get(at(notes, i), "id") == id) {
      return Some(at(notes, i));
    }
    i = i + 1;
  }
  return None;
}

function remove_note(id: number): boolean {
  let kept = [];
  let removed = false;
  let i = 0;
  while (i < len(notes)) {
    if (get(at(notes, i), "id") == id) {
      removed = true;
    } else {
      kept = push(kept, at(notes, i));
    }
    i = i + 1;
  }
  notes = kept;
  return removed;
}
```
