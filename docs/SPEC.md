# The value rules

## A call changes what you pass only when its name says so

- `push`, `set_at`, `remove_at` and `sort` change their first argument in
  place. Their result is nothing, so they are written as statements of their
  own; using one as a value is E0260.
- `put` and `del` answer a new map and leave the map you passed as it was.
  Write `m = put(m, key, value)`.
- A map value is copied on `put` and on `del`. Two names that hold the same map
  never see each other's changes; only an assignment makes a change visible.
- `put(...)` or `del(...)` written as a statement is E0261: the new map is
  thrown away, so the statement would change nothing.
- A `put` or `del` assigned back to the same name updates in place, because
  the old value cannot be reached afterwards.

## Why

midad's claim is that agent work is written and replayed. A replay is only
trustworthy if a value cannot change under a program that did not ask for it.
If `put(m, ...)` changed `m`, then the meaning of every later read of `m` would
depend on which paths ran and in what order, and two runs that differ in one
backend detail would replay to different answers.

## Changed on 2026-12-08

Before this date the interpreter changed the map in place on `put` and `del`,
and so did the C backend, while the Cranelift runtime copied. That was a
disagreement rather than a design: the same program could print two different
answers depending on how it ran. The rule above is the language's from
2026-12-08, and the interpreter was the path that changed. A program written
before that date that relied on a bare `put(m, key, value)` statement changing
`m` now gets E0261 instead of a silent mutation, and one that relied on
`let n = put(m, ...)` also changing `m` now sees `m` unchanged: the fix in both
cases is `m = put(m, key, value)`.

The C backend copies on every `put` and `del`. Its runtime has no refcount, so
it cannot tell whether a map is still reachable, and a wrong answer is worse
than a slow one: the copy rule holds there for every shape, including `m =
put(m, key, value)`. The cost is that a loop that builds a map that way stays
quadratic in C while it is linear on the interpreter. That is a known
asymmetry, recorded in [BUILTIN-SUPPORT.md](BUILTIN-SUPPORT.md), not a bug to
be discovered later.
