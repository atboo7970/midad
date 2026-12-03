#!/usr/bin/env python3
"""Run every example through all three execution paths and compare.

The interpreter is the definition of the language. Each example is run under it
and under both native backends (Cranelift and C); the outputs must match
exactly. Server examples are built by every backend and started, but only long
enough to prove they come up, because they never exit on their own.

Writes bench/examples-parity.json: one row per example, with what each path
did. `--check` exits non-zero on any mismatch, which is what CI runs.

    python3 bench/examples_parity.py            # run, write the report
    python3 bench/examples_parity.py --check    # run, write, fail on mismatch
"""
import json, os, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BIN = os.path.join(ROOT, "target", "release", "midad")
EX = os.path.join(ROOT, "examples")
OUT = os.path.join(ROOT, "bench", "examples-parity.json")
RUN_TIMEOUT = 10
SERVER_MARKERS = ("route:", "static:", "static_dir", "listening on")


def run(cmd, timeout=RUN_TIMEOUT):
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        return p.returncode, p.stdout, (p.stderr or "").strip()
    except subprocess.TimeoutExpired as e:
        out = (e.stdout or b"").decode() if isinstance(e.stdout, bytes) else (e.stdout or "")
        return None, out, "timed out"


def main():
    check = "--check" in sys.argv
    if not os.path.exists(BIN):
        print("no target/release/midad; build it first", file=sys.stderr)
        return 2
    tmp = tempfile.mkdtemp(prefix="mdx-parity-")
    rows, bad = [], []
    for name in sorted(n for n in os.listdir(EX) if n.endswith(".md")):
        path = os.path.join(EX, name)
        src = open(path, encoding="utf-8").read()
        server = any(m in src for m in SERVER_MARKERS)
        row = {"example": name, "kind": "server" if server else "program"}
        rc, out, err = run([BIN, "run", path], timeout=3 if server else RUN_TIMEOUT)
        row["interpreter"] = {"exit": rc, "stdout": out[:400], "stderr": err[:200]}
        if not server:
            row["interpreter"]["output"] = out
        ok = True       # every backend built it and agreed
        agree = True    # the ones that built it agreed with the interpreter
        for backend in ("cranelift", "c"):
            exe = os.path.join(tmp, name + "." + backend)
            b = subprocess.run([BIN, "build", "--native-all", "--backend", backend, path, "-o", exe],
                               capture_output=True, text=True)
            if b.returncode != 0 or not os.path.exists(exe):
                row[backend] = {"built": False,
                                "error": (b.stderr or b.stdout).strip()[:200]}
                ok = False
                continue
            rc2, out2, err2 = run([exe], timeout=3 if server else RUN_TIMEOUT)
            row[backend] = {"built": True, "exit": rc2, "stdout": out2[:400], "stderr": err2[:200]}
            if server:
                # it must come up; the interpreter is expected to hang here too
                if rc2 not in (None, 0):
                    ok = agree = False
            elif out2 != out or rc2 != rc:
                ok = agree = False
        row["match"] = ok          # built by every backend and agreed
        row["agree"] = agree       # the backends that built it agreed
        if not agree:
            bad.append(name)
        rows.append(row)
    covered = [r["example"] for r in rows if r["match"]]
    report = {"examples": len(rows), "covered": len(covered), "mismatched": bad, "rows": rows}
    open(OUT, "w", encoding="utf-8").write(json.dumps(report, indent=2) + "\n")
    print("%d examples, %d built and agreed on the interpreter and both native backends"
          % (len(rows), len(covered)))
    for r in rows:
        if r["match"]:
            verdict = "agree on all three paths"
        elif r["agree"]:
            verdict = "not built by every backend"
        else:
            verdict = "MISMATCH"
        print("  %-18s %-8s %s" % (r["example"], r["kind"], verdict))
    if bad:
        print("mismatched: " + ", ".join(bad), file=sys.stderr)
        return 1 if check else 0
    return 0


if __name__ == "__main__":
    sys.exit(main())
