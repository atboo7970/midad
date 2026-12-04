# Sprints

Work is organised in sprints. A sprint starts from a round of feedback, and every
item is reproduced before it is built: a claim that cannot be reproduced is
recorded as such rather than fixed on faith. The `Source` column says where an
item came from, so a fix is never attributed to the wrong round.

`his tester` means the item came from the owner's feedback round, which is
written by him after testing with another assistant on macOS. `own` means it was
found here while reproducing the list: the friction the tester would hit next.

Status values: `shipped`, `building`, `planned`, `not reproducible`.

## Sprint 1

Goal: clear the first feedback round, macOS first, without breaking any path.

| # | Item | Source | Status | What shipped |
|---|------|--------|--------|--------------|
| 5 | `ffi_calls_libm` named Linux shared objects, so the FFI test could not run on macOS | his tester | shipped | The test picks its libraries per OS: `libSystem.B.dylib` for both calls on macOS, `libm.so.6` and `libc.so.6` elsewhere. Passes on Linux; **not run on a Mac from here**. |
| 2 | `midad-web` `validate.check_int` rejected every JSON integer | his tester | shipped | `check_int` compared `type_of(x)` with `"number"`, which `type_of` never returns. It checks `"int"` now: `3` passes, `3.5` is refused, a numeric string still parses. Fixed in the library and in both example apps' copies, with the CI copies check green on the final commit. |
| 1 | Multi-line list, map and call arguments; one-line `if`/`else` | his tester | shipped | A statement now spans lines while a `(` `[` or `{` is open, so a literal or an argument list can be written one item per line, and a trailing comma is allowed. An unclosed bracket says which bracket and what closes it (E0101). `if (c) { a(); } else { b(); }` runs the else branch, and `else if` chains work. Tested on the interpreter, the C backend and Cranelift. |
| — | `midad fmt` pulled continuation lines back to the left margin | own | shipped | Found while reproducing item 1: the formatter indented a multi-line literal as if each line were a new statement. It now indents a continued list, map or call one level deeper than the statement and puts the closing bracket back at the statement's level. |
| 4 | `for`/`if` inside html templates, `midad run --watch`, `midad fmt .` for a project | his tester | building | `midad fmt .` shipped: it formats every `.md` under the directory and leaves `.git`, `target` and `node_modules` alone, with `--check` and a summary line. `midad run --watch` shipped: the program runs as a child process and re-runs when a `.md` file next to it or `midad.toml` changes, and a broken program keeps the watcher alive. Still open: control flow inside html templates. `docs/LIMITS.md` records "no conditionals and no loops inside a template" as deliberate, so this is a change to the shared render plan (`html::plan`) that all three paths render from, not a parser fix: it needs a design first. |
| 3 | Native parity for state, routes, commands, imports, `split`, `join`, `keys`, plus a memory strategy for the C backend | his tester | planned | Scoping and risks go to the owner before any of it is built. |

Parked, not on `main`: the language-server project overlay (`load_with`) sits on
branch `lsp-wip`, because the LSP work is paused and `main` stays as it is.

## Process

- A sprint's backlog is the owner's next feedback round plus what reproduction
  turns up here.
- Every item is reproduced first, with the exact diagnostic or the exact wrong
  output recorded, before a line of the fix is written.
- Nothing is pushed without the full suite and `cargo clippy --workspace
  --all-targets -- -D warnings` passing on the same tree.
- A release closes a sprint: v0.1.2 is the release for sprint 1.
