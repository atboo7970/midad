#!/usr/bin/env python3
"""Run every workload in bench/workloads under mdx, Go and Node.

Three timed runs each, median reported, and the printed output of the three
implementations is compared so a fast-but-wrong result cannot slip in.
"""
import os, statistics, subprocess, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(ROOT, "bench", "workloads")
MDX = os.path.join(ROOT, "target", "release", "mdx")
BIN = tempfile.mkdtemp(prefix="mdxbench-")
NAMES = ["loops", "strcat", "splitjoin", "lists", "maps", "json", "fib", "heavy"]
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

    print("building mdx native programs")
    nat_bins = {}
    for n in NAMES:
        out = os.path.join(BIN, "nat-" + n)
        r = subprocess.run([MDX, "build", "--native-all", os.path.join(WORK, n + ".md"), "-o", out],
                           capture_output=True, text=True)
        if r.returncode == 0:
            nat_bins[n] = out
        else:
            print("  native refused %s: %s" % (n, (r.stderr or r.stdout).strip()[:120]))

    rows = []
    for n in NAMES:
        cmds = {
            "go": go_bins[n],
            "node": ["node", os.path.join(WORK, n + ".js")],
        }
        if n in nat_bins:
            cmds["native"] = [nat_bins[n]]
        if n not in NO_INTERP:
            cmds["mdx"] = [MDX, "run", os.path.join(WORK, n + ".md")]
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
        interp = ("mdx %8.1f ms | " % times["mdx"]) if "mdx" in times else "mdx    skipped   | "
        print("%-10s %s%sgo %7.1f ms | node %7.1f ms | same output: %s"
              % (n, interp, nat, times["go"], times["node"], same))

    print("\n| workload | mdx | Go | Node | mdx vs Go | mdx vs Node |")
    print("| --- | --- | --- | --- | --- | --- |")
    for n, t, same, _ in rows:
        if "mdx" not in t:
            print("| %s | not run (minutes interpreted) | %.0f ms | %.0f ms | %.2fx | %.2fx |"
                  % (n, t["native"], t["go"], t["node"], t["native"] / t["go"], t["native"] / t["node"]))
            continue
        print("| %s | %.0f ms | %.1f ms | %.1f ms | %.1fx | %.1fx |"
              % (n, t["mdx"], t["go"], t["node"], t["mdx"] / t["go"], t["mdx"] / t["node"]))
    for n, t, same, outs in rows:
        if not same:
            print("OUTPUT MISMATCH in %s: %r" % (n, outs))


if __name__ == "__main__":
    main()
