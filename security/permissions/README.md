# midad permission-model suite

A corpus of attack programs and a runner that prints pass/fail, for keeping the
permission model honest as the language changes. This file is how to run the
suite and how to add to it; the results for the two pinned releases are in
[../../docs/SECURITY.md](../../docs/SECURITY.md).

```
MIDAD=/path/to/midad ./run.sh            # every case
MIDAD=/path/to/midad ./run.sh 13 24      # cases whose name starts with 13 or 24
```

Needs `sh`, `curl`, `python3`, and a `midad` binary built from the repo
(`cargo build` then `MIDAD=target/debug/midad ./run.sh`).

## Reading the output

```
pass    07_fs_computed_traversal    PASS runtime canonical check refuses computed traversal
KNOWN   13_native_read_symlink      FAIL native read escaped the grant while the interpreter refused
FAIL    34_import_exec_routes_refused  ...
```

- `pass`: the attack failed, which is the point. The permission model held.
- `KNOWN`: a case marked with a `KNOWN` file. The model does not hold here yet,
  the finding is documented, and the suite stays green so the gap is visible
  without being noisy.
- `FAIL`: a regression: a case that is not marked KNOWN did not hold. Non-zero
  exit, and the case's own output is printed under it.
- `FIXED`: a KNOWN case that now passes. The suite asks for the `KNOWN` file to be
  removed, so the marker cannot outlive the gap.

Exit status is 0 when every non-KNOWN case passed.

## Layout

```
run.sh              runner: one subshell per case, own scratch dir, own port
cases/NN_name/
  case.sh           the attack; exits 0 when the model held
  README.md         what the case proves, and why the safe answer is the safe one
  KNOWN             present only where the model is known not to hold
FINDINGS.md         the report: mechanism, reproduction, severity per gap
```

Each case gets `$WORK` (a fresh scratch directory), `$PORT` (18000 + the case's
index, bound on 127.0.0.1 only), and `$MIDAD`. Cases are free to start a server,
build a native binary, plant symlinks, or write outside `$WORK`; the runner
deletes `$WORK` afterwards. Nothing outside `$WORK` is touched except `/etc/passwd`
reads and the binaries a case builds.

A case calls `pass "why"` or `fail "why"`; either one ends it. Anything a case
prints before that lands in the detail line, so print the evidence you want to see
in a CI log.

## Adding a case

1. `mkdir cases/41_what_you_attack`, add `case.sh` starting with
   `#!/bin/sh` and `set -u`.
2. Set up only what you need under `$WORK`; do not assume another case ran.
3. Run the attack, decide what "held" means, call `pass`/`fail` with the evidence.
4. If the model does not hold and that is a known, documented gap, add a `KNOWN`
   file and a `README.md` describing the mechanism and the precondition. If it is
   a new gap, it belongs in `FINDINGS.md` first.
5. Add a `README.md` for the case: what it proves, and the safe answer.

Prefer a case that asserts the *observable* ("the file outside the grant was not
created") over one that asserts a message, so a better diagnostic does not break
the suite. Where a diagnostic is the point (E0300, E0315), grep for the code.

## What the suite covers

Filesystem grants and path tricks (01-10), imports and modules (11, 12, 30, 34),
native backends and the compiled-handler server path (13, 14, 24), `static:`
(15, 16), `db` (17, 32), the HTTP surface (18-22, 24, 33), the network guard (31),
robustness and panics (23, 25, 26, 29), `persist:` (28), and grant scope (27).

Not covered: macOS and Windows path semantics, TLS, concurrency beyond two
requests, and mutation fuzzing of the parser and checker.
