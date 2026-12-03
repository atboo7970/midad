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
NAMES = ["loops", "strcat", "splitjoin", "lists", "maps", "json", "fib"]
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
            "mdx": [MDX, "run", os.path.join(WORK, n + ".md")],
            "go": go_bins[n],
            "node": ["node", os.path.join(WORK, n + ".js")],
        }
        if n in nat_bins:
            cmds["native"] = [nat_bins[n]]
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
        print("%-10s mdx %8.1f ms | %sgo %7.1f ms | node %7.1f ms | same output: %s"
              % (n, times["mdx"], nat, times["go"], times["node"], same))

    print("\n| workload | mdx | Go | Node | mdx vs Go | mdx vs Node |")
    print("| --- | --- | --- | --- | --- | --- |")
    for n, t, same, _ in rows:
        print("| %s | %.0f ms | %.1f ms | %.1f ms | %.1fx | %.1fx |"
              % (n, t["mdx"], t["go"], t["node"], t["mdx"] / t["go"], t["mdx"] / t["node"]))
    for n, t, same, outs in rows:
        if not same:
            print("OUTPUT MISMATCH in %s: %r" % (n, outs))


if __name__ == "__main__":
    main()
