#!/usr/bin/env python3
"""Run every workload in bench/workloads under midad, Go and Node.

Three timed runs each, median reported, and the printed output of the three
implementations is compared so a fast-but-wrong result cannot slip in.
"""
import argparse, http.client, json, os, shutil, socket, statistics, subprocess, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(ROOT, "bench", "workloads")
MIDAD = os.path.join(ROOT, "target", "release", "midad")
BIN = tempfile.mkdtemp(prefix="midadbench-")
NAMES = ["loops", "strcat", "splitjoin", "lists", "maps", "json", "fib", "heavy", "template", "db", "routes"]
# Workloads that answer HTTP instead of printing a result: the suite starts the
# server, sends requests over one keep-alive connection and times them, so the
# number is a request being served rather than a program finishing. The last
# response body is compared across languages, the same as printed output.
SERVE = {"routes"}
SERVE_REQUESTS = 2000
# workloads the interpreter is too slow to run in a suite (seconds of real
# work are minutes when every operation is a tree walk); the native column
# and Go/Node still run, so the comparison stays honest and gets labelled
NO_INTERP = {"heavy"}
REPS = 3
# One vCPU, three runs, median: the spread between the fastest and slowest run
# is what says whether two numbers are different at all. Printed next to every
# row and written into the JSON record CI keeps.
ARGS = None


def find_cargo():
    """cargo, including a rustup install that is not on a non-login PATH."""
    found = shutil.which("cargo")
    if found:
        return found
    home = os.environ.get("CARGO_HOME") or os.path.expanduser("~/.cargo")
    candidate = os.path.join(home, "bin", "cargo")
    return candidate if os.path.exists(candidate) else None


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def serve_once(cmd, port, prepare=None):
    """Start a server on port, warm it, time SERVE_REQUESTS requests, stop it."""
    if prepare:
        prepare(port)
    proc = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
    try:
        up = False
        for _ in range(400):
            try:
                socket.create_connection(("127.0.0.1", port), timeout=0.2).close()
                up = True
                break
            except OSError:
                if proc.poll() is not None:
                    break
                time.sleep(0.05)
        if not up:
            err = (proc.stderr.read() if proc.stderr else "")[:200]
            raise RuntimeError("%s did not start on %d: %s" % (cmd[0], port, err))
        conn = http.client.HTTPConnection("127.0.0.1", port, timeout=30)
        for i in range(200):
            conn.request("GET", "/k/%d?q=x%d" % (i, i))
            conn.getresponse().read()
        t0 = time.perf_counter()
        body = ""
        for i in range(SERVE_REQUESTS):
            conn.request("GET", "/k/%d?q=x%d" % (i, i))
            r = conn.getresponse()
            body = r.read().decode("utf-8", "replace")
            if r.status != 200:
                raise RuntimeError("%s answered %d" % (cmd[0], r.status))
        ms = (time.perf_counter() - t0) * 1000
        conn.close()
        return ms, body
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()


def run_once(cmd):
    t0 = time.perf_counter()
    p = subprocess.run(cmd, capture_output=True, text=True)
    ms = (time.perf_counter() - t0) * 1000
    if p.returncode != 0:
        raise RuntimeError("%s failed: %s" % (" ".join(cmd), (p.stderr or p.stdout)[:300]))
    return ms, p.stdout.strip()


def serve_specs(n, go_bins):
    """One (command builder, prepare) per language for a serve workload."""
    def midad_run(flags):
        def build(port):
            src = os.path.join(WORK, n + ".md")
            with open(src) as f:
                text = f.read().replace("PORT", str(port))
            path = os.path.join(BIN, "%s-%d.md" % (n, port))
            with open(path, "w") as f:
                f.write(text)
            return [MIDAD, "run", path, "--listen", "127.0.0.1:%d" % port] + flags
        return build

    # "native" is the default serving path (compiled handlers, the product
    # path); "midad" is the same program with --no-native-handlers, which is
    # the interpreter column for a server.
    return {
        "native": (midad_run([]), None),
        "midad": (midad_run(["--no-native-handlers"]), None),
        "go": (lambda port: [go_bins[n], str(port)], None),
        "node": (lambda port: ["node", os.path.join(WORK, n + ".js"), str(port)], None),
    }


def print_row(n, times, spread, same):
    nat = ("native %7.1f ms | " % times["native"]) if "native" in times else "native    n/a    | "
    ccol = ("c %7.1f ms | " % times["c"]) if "c" in times else "c    n/a       | "
    interp = ("midad %8.1f ms | " % times["midad"]) if "midad" in times else "midad    skipped   | "
    rust_col = ("rust %7.1f ms | " % times["rust"]) if "rust" in times else "rust    n/a    | "
    print("%-10s %s%s%s%sgo %7.1f ms (spread %4.1f%%) | node %7.1f ms (spread %4.1f%%) | same output: %s"
          % (n, interp, nat, ccol, rust_col, times["go"], spread["go"]["spread_pct"],
             times["node"], spread["node"]["spread_pct"], same))


def main():
    global ARGS
    ap = argparse.ArgumentParser(description="run every bench/workloads program under midad, Go and Node")
    ap.add_argument("--json", metavar="PATH", help="write the medians, the range and the spread as JSON")
    ap.add_argument("--reps", type=int, default=REPS, help="timed runs per implementation (default %d)" % REPS)
    ap.add_argument("--only", action="append", metavar="NAME", help="run only this workload (repeatable)")
    ARGS = ap.parse_args()
    names = [n for n in NAMES if not ARGS.only or n in ARGS.only]
    unknown = [n for n in (ARGS.only or []) if n not in NAMES]
    if unknown:
        raise SystemExit("no such workload: %s (have: %s)" % (", ".join(unknown), ", ".join(NAMES)))
    reps = ARGS.reps

    print("building Go binaries")
    go_bins = {}
    for n in names:
        out = os.path.join(BIN, n)
        subprocess.run(["go", "build", "-o", out, os.path.join(WORK, n + ".go")], check=True)
        go_bins[n] = out

    print("building midad native programs")
    nat_bins = {}
    for n in names:
        if n in SERVE:
            continue
        out = os.path.join(BIN, "nat-" + n)
        r = subprocess.run([MIDAD, "build", "--native-all", "--backend", "cranelift", os.path.join(WORK, n + ".md"), "-o", out],
                           capture_output=True, text=True)
        if r.returncode == 0:
            nat_bins[n] = out
        else:
            print("  native refused %s: %s" % (n, (r.stderr or r.stdout).strip()[:120]))

    print("building the Rust column")
    rust_bin = None
    rust_dir = os.path.join(ROOT, "bench", "rust")
    cargo = find_cargo()
    if os.path.isdir(rust_dir) and cargo:
        r = subprocess.run([cargo, "build", "--release"], cwd=rust_dir, capture_output=True, text=True,
                           env=dict(os.environ, CARGO_TARGET_DIR=os.path.join(BIN, "rust-target")))
        if r.returncode == 0:
            rust_bin = os.path.join(BIN, "rust-target", "release", "bench")
        else:
            print("  Rust column skipped: %s" % (r.stderr or r.stdout).strip()[:140])
    else:
        print("  Rust column skipped: no cargo on PATH or in ~/.cargo/bin, or no bench/rust")

    print("building midad programs through the C backend")
    c_bins = {}
    for n in names:
        if n in SERVE:
            continue
        out = os.path.join(BIN, "c-" + n)
        r = subprocess.run([MIDAD, "build", "--native-all", "--backend", "c",
                            os.path.join(WORK, n + ".md"), "-o", out],
                           capture_output=True, text=True)
        if r.returncode == 0:
            c_bins[n] = out
        else:
            print("  C backend refused %s: %s" % (n, (r.stderr or r.stdout).strip()[:110]))

    rows = []
    for n in names:
        if n in SERVE:
            times, outs, spread = {}, {}, {}
            for lang, (cmd_fn, prep) in serve_specs(n, go_bins).items():
                ts = []
                for _ in range(reps):
                    port = free_port()
                    ms, out = serve_once(cmd_fn(port), port, prep)
                    ts.append(ms)
                    outs[lang] = out
                times[lang] = statistics.median(ts)
                lo, hi = min(ts), max(ts)
                spread[lang] = {"median_ms": round(times[lang], 3), "min_ms": round(lo, 3),
                                "max_ms": round(hi, 3),
                                "spread_pct": round((hi - lo) / times[lang] * 100, 1) if times[lang] else 0.0}
            same = len(set(outs.values())) == 1
            rows.append((n, times, same, outs, spread))
            print_row(n, times, spread, same)
            continue
        cmds = {
            "go": go_bins[n],
            "node": ["node", os.path.join(WORK, n + ".js")],
        }
        if n in nat_bins:
            cmds["native"] = [nat_bins[n]]
        if n in c_bins:
            cmds["c"] = [c_bins[n]]
        if n not in NO_INTERP:
            cmds["midad"] = [MIDAD, "run", "--no-limit", os.path.join(WORK, n + ".md")]
        # The Rust program covers the numeric and collection workloads; json,
        # template and heavy are reported n/a there rather than approximated.
        if rust_bin and os.path.exists(rust_bin):
            probe = subprocess.run([rust_bin, n], capture_output=True, text=True)
            if probe.returncode == 0:
                cmds["rust"] = [rust_bin, n]
        outs, times, spread = {}, {}, {}
        for lang, cmd in cmds.items():
            ts = []
            for _ in range(reps):
                ms, out = run_once(cmd)
                ts.append(ms)
                outs[lang] = out
            times[lang] = statistics.median(ts)
            lo, hi = min(ts), max(ts)
            spread[lang] = {"median_ms": round(times[lang], 3), "min_ms": round(lo, 3),
                            "max_ms": round(hi, 3),
                            "spread_pct": round((hi - lo) / times[lang] * 100, 1) if times[lang] else 0.0}
        same = len(set(outs.values())) == 1
        rows.append((n, times, same, outs, spread))
        print_row(n, times, spread, same)

    print("\n| workload | midad interpreter | midad native (Cranelift) | midad native (C) | Rust | Go | Node |")
    print("| --- | --- | --- | --- | --- | --- | --- |")
    for n, t, same, _, _sp in rows:
        f = lambda k: ("%.0f ms" % t[k]) if k in t else "n/a"
        print("| %s | %s | %s | %s | %s | %s | %s |"
              % (n, f("midad"), f("native"), f("c"), f("rust"), f("go"), f("node")))
    print()
    for n, t, same, outs, _sp in rows:
        if not same:
            print("OUTPUT MISMATCH in %s: %r" % (n, outs))

    if ARGS.json:
        record = {
            "reps": reps,
            "cpu_count": os.cpu_count(),
            "workloads": {n: {"same_output": same, "runs": sp} for n, _t, same, _o, sp in rows},
        }
        with open(ARGS.json, "w") as f:
            json.dump(record, f, indent=2, sort_keys=True)
            f.write("\n")
        print("wrote %s" % ARGS.json)


if __name__ == "__main__":
    main()
