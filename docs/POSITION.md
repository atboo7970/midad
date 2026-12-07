# Position

## The question it answers

The five frameworks run a step a model wrote. What they check is the shape of
what came back, and what the application chose to wrap in a guardrail. None of
them can refuse to run the step itself, because the step has no capability set
to check.

midad's question is that one: **a step written by a model, in a file, that the
runtime can refuse to run.**

Refusal here is not a policy the application implements. It is a grant written
in the file, read by the checker before the program starts and re-read by the
interpreter on the call. A file that opens a database it was not granted does
not run:

    × E0300: `db.open` on "other.db" is not permitted: missing `db` permission

(`midad check` on a three-line program, 0.5.0, run today.)

## The primitive that makes it real

Today a midad file is already a command: `midad run tool.md count` runs the
`command:count` block, `json.parse` and `json.stringify` are builtins, and
`db.*` reaches SQLite in the interpreter with bound parameters. A file can
create a table, write a row and print the rows back as JSON.

Not built yet, and this is the whole of what "agent step" means here:

- a step contract: JSON in, JSON out, one file, called by something that is not
  midad;
- a checkpoint row written to SQLite after each step, so a run that crashes
  resumes at the step it stopped in.

That is the primitive. It is not a framework and not an orchestrator: it does
not decide the order of steps, it does not hold the graph, it does not stream.

## The order, and the constraint

Nothing lands before 1.0. The freeze holds until then.

1. **A model call that works**: `ai:intent` with a real provider. Today the
   block parses, type-checks, carries a declared output type and runs only its
   `fallback:`; there is no provider in the tree (LIMITS.md). Without this the
   rest is theoretical, so it goes first.
2. **The step primitive above**: JSON in and out, permissions, a checkpoint on
   the built-in SQLite.
3. Anything that turns steps into a workflow, if it ever happens.

## What we refuse to build

- **A graph engine.** The five have them, typed and checkpointed. Being
  scheduled by one of them is the intended use, not a fallback.
- **A streaming stack.** No token stream, no server-sent events, no websocket.
- **A2A.** If another agent needs this step, it is a command or an HTTP route;
  the protocol belongs to the caller's framework.
- **A checkpoint store.** SQLite is in the binary already; a second store is a
  second thing to keep correct.

Under them, not beside them: a step a framework schedules, that midad refuses to
run outside its grants. That is the position.
