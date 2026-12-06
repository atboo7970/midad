#!/usr/bin/env python3
"""Measure how often a model's first attempt at a program actually works.

The experiment (docs/IDENTITY.md section 7, item 6): give a model the language
spec and nothing else, ask for one program per task, and measure the share that
parse, type-check, and produce the right output on the first attempt. The same
task set is asked in Go so the two rates are comparable.

This script is the measuring half. It does not call a model: it takes a
directory of generated files and scores them.

  bench/llm/tasks.json    the fixed task set: id, prompt, expected stdout
  bench/llm/ref/          reference solutions, used to validate the harness

usage:
  python3 bench/llm_eval.py --dir DIR [--lang midad|go|both] [--json]

For each task it looks for DIR/<id>.md (midad) and DIR/<id>.go (go) and reports,
per language: how many files exist, parse (midad ast / gofmt -e), type-check
(midad check / go build), and run with the exact expected stdout. A missing file
counts as a failure of every stage, because a model that produced nothing did
not produce a working program.
"""
import json
import os
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MIDAD = os.path.join(ROOT, "target", "release", "midad")
TASKS = os.path.join(ROOT, "bench", "llm", "tasks.json")
GO = "/usr/local/go/bin/go"
GOFMT = "/usr/local/go/bin/gofmt"


def run(cmd, cwd=None, timeout=60):
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, cwd=cwd, timeout=timeout)
        return r.returncode, r.stdout, r.stderr
    except (OSError, subprocess.TimeoutExpired) as e:
        return 127, "", str(e)


def score_midad(path, expected):
    """(parsed, checked, ran) for one midad file."""
    if not os.path.exists(path):
        return False, False, False
    parsed = run([MIDAD, "ast", path])[0] == 0
    if not parsed:
        return False, False, False
    checked = run([MIDAD, "check", path])[0] == 0
    if not checked:
        return True, False, False
    code, out, _ = run([MIDAD, "run", "--no-limit", path])
    return True, True, code == 0 and out == expected


def score_go(path, expected, workdir):
    if not os.path.exists(path):
        return False, False, False
    parsed = run([GOFMT, "-e", "-l", path])[0] == 0
    if not parsed:
        return False, False, False
    binary = os.path.join(workdir, os.path.basename(path) + ".bin")
    built = run([GO, "build", "-o", binary, path])[0] == 0
    if not built:
        return True, False, False
    code, out, _ = run([binary])
    return True, True, code == 0 and out == expected


def main():
    args = sys.argv[1:]
    directory = None
    lang = "both"
    as_json = "--json" in args
    for i, a in enumerate(args):
        if a == "--dir":
            directory = args[i + 1]
        if a == "--lang":
            lang = args[i + 1]
    if not directory:
        print(__doc__)
        return 2
    tasks = json.load(open(TASKS))["tasks"]
    langs = ["midad", "go"] if lang == "both" else [lang]
    workdir = tempfile.mkdtemp(prefix="llm-eval-")
    report = {}
    for language in langs:
        rows = []
        for t in tasks:
            ext = ".md" if language == "midad" else ".go"
            path = os.path.join(directory, t["id"] + ext)
            if language == "midad":
                parsed, checked, ran = score_midad(path, t["expected_stdout"])
            else:
                parsed, checked, ran = score_go(path, t["expected_stdout"], workdir)
            rows.append({"id": t["id"], "parsed": parsed, "checked": checked, "ran": ran})
        total = len(rows)
        report[language] = {
            "tasks": total,
            "parsed": sum(r["parsed"] for r in rows),
            "checked": sum(r["checked"] for r in rows),
            "ran": sum(r["ran"] for r in rows),
            "rows": rows,
        }
    if as_json:
        print(json.dumps(report, indent=2))
        return 0
    for language, r in report.items():
        print("%s: %d/%d parse, %d/%d type-check, %d/%d run correctly on the first attempt"
              % (language, r["parsed"], r["tasks"], r["checked"], r["tasks"], r["ran"], r["tasks"]))
        for row in r["rows"]:
            if row["ran"]:
                mark = "ok  "
            elif row["checked"]:
                mark = "out "  # compiled and type-checked, wrong output
            elif row["parsed"]:
                mark = "chk "  # parsed, refused by the checker
            else:
                mark = "none"
            print("  %-16s %s" % (row["id"], mark))
    return 0


if __name__ == "__main__":
    sys.exit(main())
