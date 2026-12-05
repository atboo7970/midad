#!/usr/bin/env python3
"""Which builtins the Cranelift backend builds, measured rather than guessed.

The native backends promise to refuse what they cannot do, by name. This script
walks every builtin `midad spec --json` reports and asks the Cranelift backend
to build a one-line program that calls it, so the coverage numbers in
docs/NATIVE.md can be re-measured instead of remembered.

    cargo build --release -p midad
    python3 eval/coverage_cranelift.py --midad target/release/midad [--backend c]

Each builtin gets a few argument profiles (numbers, strings, a list of strings)
and a few call shapes (`let r = f(...)`, `print(f(...))`, `f(...)` as a
statement), because some builtins are only valid in one shape: `print` is a
statement, `push` needs a list whose element kind matches, and a builtin that
needs a permission grant or a template cannot be measured at all from a bare
program.

The output is one TSV row per builtin, then a summary. A `blocked` row is not a
refusal: it means the checker stopped the program (a missing `permissions:`
grant, an `html:` template that is not there), so the backend never saw it.
"""

import argparse
import itertools
import json
import subprocess
import sys

PROFILES = [
    # numbers everywhere, lists of numbers
    {"number": "1", "float": "1.0", "string": '"a"', "boolean": "true",
     "list": "[1, 2]", "map": '{"a": 1}', "option": "Some(1)", "result": "Ok(1)", "any": "1"},
    # strings everywhere, lists and maps of strings
    {"number": "1", "float": "1.0", "string": '"a"', "boolean": "true",
     "list": '["a", "b"]', "map": '{"a": "a"}', "option": 'Some("a")', "result": 'Ok("a")', "any": '"a"'},
    # mixed: a list of strings with a map of numbers, for the odd signature
    {"number": "1", "float": "1.0", "string": '"a"', "boolean": "true",
     "list": '["a"]', "map": '{"a": 1}', "option": "Some(1)", "result": "Ok(1)", "any": "1"},
]

SHAPES = ["let r = {call};", "print({call});", "{call};"]


def program(body):
    return '---\nmidad: "0.1"\nmodule: t\n---\n```exec\n' + body + '\n```\n'


def run(cmd):
    return subprocess.run(cmd, capture_output=True, text=True)


def measure(midad, workdir, name, psets, backend):
    combos = list(itertools.islice(itertools.product(*psets), 4)) if psets else [()]
    verdict, detail = "unknown", ""
    for pi, profile in enumerate(PROFILES):
        for ci, combo in enumerate(combos):
            args = ", ".join(profile.get(t, "1") for t in combo)
            call = "{}({})".format(name, args)
            for si, shape in enumerate(SHAPES):
                path = "{}/p_{}_{}_{}.md".format(workdir, name.replace(".", "_"), pi, si)
                with open(path, "w") as fh:
                    fh.write(program(shape.format(call=call)))
                check = run([midad, "check", path, "--json"])
                if check.returncode != 0:
                    if verdict in ("unknown", "blocked"):
                        verdict = "blocked"
                        try:
                            d = json.loads(check.stdout)["diagnostics"][0]
                            detail = "{}: {}".format(d["code"], d.get("message", "")[:90])
                        except (ValueError, KeyError, IndexError):
                            detail = (check.stdout or check.stderr).strip().replace("\n", " ")[:90]
                    continue
                build = run([midad, "build", path, "--native-all", "--backend", backend,
                             "-o", "{}/bin_{}_{}_{}".format(workdir, name.replace(".", "_"), pi, si)])
                out = (build.stdout + build.stderr).strip().replace("\n", " ")
                if build.returncode == 0:
                    return "built", ""
                if "unsupported in native subset" in out:
                    verdict = "refused"
                    detail = out.split("unsupported in native subset:", 1)[1].strip()[:100]
                elif verdict != "refused":
                    verdict, detail = "error", out[:120]
    return verdict, detail


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--midad", default="target/release/midad")
    ap.add_argument("--backend", default="cranelift", choices=("cranelift", "c"))
    ap.add_argument("--workdir", default="/tmp/midad-coverage")
    args = ap.parse_args()

    import os
    os.makedirs(args.workdir, exist_ok=True)

    spec = json.loads(run([args.midad, "spec", "--json"]).stdout)
    rows = []
    for builtin in spec["builtins"]:
        verdict, detail = measure(
            args.midad, args.workdir, builtin["name"], builtin["params"] or [[]], args.backend
        )
        rows.append((builtin["name"], verdict, detail))

    for name, verdict, detail in rows:
        print("\t".join((name, verdict, detail)))
    counts = {}
    for _, verdict, _ in rows:
        counts[verdict] = counts.get(verdict, 0) + 1
    total = len(rows)
    print("# {} builtins on the {} backend: {}".format(
        total, args.backend, 
        ", ".join("{} {}".format(v, counts[k]) for k, v in
                         sorted(counts.items(), key=lambda kv: -kv[1])),
    ), file=sys.stderr)
    return 0


if __name__ == "__main__":
    sys.exit(main())
