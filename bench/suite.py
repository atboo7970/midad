#!/usr/bin/env python3
"""Run every workload in bench/workloads under midad, Go and Node.

Three timed runs each, median reported, and the printed output of the three
implementations is compared so a fast-but-wrong result cannot slip in.
"""
import os, statistics, subprocess, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(ROOT, "bench", "workloads")
MIDAD = os.path.join(ROOT, "target", "release", "midad")
BIN = tempfile.mkdtemp(prefix="midadbench-")
NAMES = ["loops", "strcat", "splitjoin", "lists", "maps", "json", "fib", "heavy", "template"]
# workloads the interpreter is too slow to run in a suite (seconds of real
# work are minutes when every operation is a tree walk); the native column
# and Go/Node still run, so the comparison stays honest and gets labelled
NO_INTERP = {"heavy"}
REPS = 3


def run_once(cmd):
    t0 = time.perf_counter()
    p = subprocess.run(cmd, capture_output=True, text=True)
    ms = (time.perf_counter() - t0) * 1000
    if p.returncode != 0:
        raise RuntimeError("%s failed: %s" % (" ".join(cmd), (p.stderr or p.stdout)[:300]))
    return ms, p.stdout.strip()


def main():
    print("building Go binaries")
    go_bins = {}
    for n in NAMES:
        out = os.path.join(BIN, n)
        subprocess.run(["go", "build", "-o", out, os.path.join(WORK, n + ".go")], check=True)
        go_bins[n] = out

    print("building midad native programs")
    nat_bins = {}
    for n in NAMES:
        out = os.path.join(BIN, "nat-" + n)
        r = subprocess.run([MIDAD, "build", "--native-all", "--backend", "cranelift", os.path.join(WORK, n + ".md"), "-o", out],
                           capture_output=True, text=True)
        if r.returncode == 0:
            nat_bins[n] = out
        else:
            print("  native refused %s: %s" % (n, (r.stderr or r.stdout).strip()[:120]))

    print("building midad programs through the C backend")
    c_bins = {}
    for n in NAMES:
        out = os.path.join(BIN, "c-" + n)
        r = subprocess.run([MIDAD, "build", "--native-all", "--backend", "c",
                            os.path.join(WORK, n + ".md"), "-o", out],
                           capture_output=True, text=True)
        if r.returncode == 0:
            c_bins[n] = out
        else:
            print("  C backend refused %s: %s" % (n, (r.stderr or r.stdout).strip()[:110]))

    rows = []
    for n in NAMES:
        cmds = {
            "go": go_bins[n],
            "node": ["node", os.path.join(WORK, n + ".js")],
        }
        if n in nat_bins:
            cmds["native"] = [nat_bins[n]]
        if n in c_bins:
            cmds["c"] = [c_bins[n]]
        if n not in NO_INTERP:
            cmds["midad"] = [MIDAD, "run", os.path.join(WORK, n + ".md")]
        outs, times = {}, {}
        for lang, cmd in cmds.items():
            ts = []
            for _ in range(REPS):
                ms, out = run_once(cmd)
                ts.append(ms)
                outs[lang] = out
            times[lang] = statistics.median(ts)
        same = len(set(outs.values())) == 1
        rows.append((n, times, same, outs))
        nat = ("native %7.1f ms | " % times["native"]) if "native" in times else "native    n/a    | "
        ccol = ("c %7.1f ms | " % times["c"]) if "c" in times else "c    n/a       | "
        interp = ("midad %8.1f ms | " % times["midad"]) if "midad" in times else "midad    skipped   | "
        print("%-10s %s%s%sgo %7.1f ms | node %7.1f ms | same output: %s"
              % (n, interp, nat, ccol, times["go"], times["node"], same))

    print("\n| workload | midad interpreter | midad native (Cranelift) | midad native (C) | Go | Node |")
    print("| --- | --- | --- | --- | --- | --- |")
    for n, t, same, _ in rows:
        f = lambda k: ("%.0f ms" % t[k]) if k in t else "n/a"
        print("| %s | %s | %s | %s | %s | %s |"
              % (n, f("midad"), f("native"), f("c"), f("go"), f("node")))
    print()
    for n, t, same, outs in rows:
        if not same:
            print("OUTPUT MISMATCH in %s: %r" % (n, outs))


if __name__ == "__main__":
    main()
