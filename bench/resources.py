#!/usr/bin/env python3
"""Measure what each runtime costs to run the same work.

Four numbers per runtime, all measured, none estimated:

  peak RSS      the high-water mark of the process, from wait4(ru_maxrss)
  startup       median wall time to run hello and exit
  size          the artifact on disk (interpreter binary, native binary, script)
  server        idle RSS after boot, RSS after load, and CPU ms per request

CPU per request is the server process's own utime+stime from /proc, divided by
the number of requests served, so it does not include the client.

usage: python3 bench/resources.py [--requests N]
"""
import http.client
import os
import shutil
import socket
import statistics
import subprocess
import sys
import tempfile
import threading
import time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
WORK = os.path.join(ROOT, "bench", "workloads")
MIDAD = os.path.join(ROOT, "target", "release", "midad")
BIN = tempfile.mkdtemp(prefix="midadres-")

ALL = ["loops", "strcat", "splitjoin", "lists", "maps", "json", "fib"]
# every workload is in the native subset today; the build still reports a
# refusal per workload if that ever regresses
NATIVE = list(ALL)

CLK = os.sysconf("SC_CLK_TCK")


def build_wrapper():
    """Compile bench/rusage.c: it spawns the target and reports its ru_maxrss.

    Measuring from Python would floor every number at Python's own RSS, because
    a forked child starts with the parent's pages. A ~1 MB C wrapper makes that
    floor small and equal for every runtime measured.
    """
    out = os.path.join(BIN, "rusage")
    subprocess.run(["cc", "-O2", "-o", out, os.path.join(ROOT, "bench", "rusage.c")], check=True)
    return out


WRAPPER = None


def run_measured(cmd, reps=3):
    """Median wall ms and median peak RSS KB for one command."""
    walls, rss = [], []
    for _ in range(reps):
        argv = list(cmd)
        argv[0] = shutil.which(argv[0]) or argv[0]
        r = subprocess.run([WRAPPER] + argv, capture_output=True, text=True)
        if r.returncode != 0:
            raise RuntimeError("wrapper failed for %s: %s" % (" ".join(cmd), r.stderr[:300]))
        maxrss, ms, code = r.stdout.split()
        if code != "0":
            raise RuntimeError("%s exited %s" % (" ".join(cmd), code))
        walls.append(float(ms))
        rss.append(int(maxrss))
    return statistics.median(walls), statistics.median(rss)


def vm_rss_kb(pid):
    with open("/proc/%d/status" % pid) as f:
        for line in f:
            if line.startswith("VmRSS:"):
                return int(line.split()[1])
    return 0


def cpu_seconds(pid):
    with open("/proc/%d/stat" % pid) as f:
        fields = f.read().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / CLK


def proc_tree(pid):
    """The pid and all of its descendants.

    `midad run` can hand the listener to a child process, so a server's cost is
    the sum over its tree, not just the pid Popen returned.
    """
    kids = {}
    for entry in os.listdir("/proc"):
        if not entry.isdigit():
            continue
        try:
            with open("/proc/%s/stat" % entry) as f:
                ppid = int(f.read().rsplit(")", 1)[1].split()[1])
        except (OSError, IndexError, ValueError):
            continue
        kids.setdefault(ppid, []).append(int(entry))
    out, stack = [], [pid]
    while stack:
        cur = stack.pop()
        out.append(cur)
        stack.extend(kids.get(cur, []))
    return out


def tree_rss_kb(pid):
    return sum(vm_rss_kb(p) for p in proc_tree(pid))


def tree_cpu_seconds(pid):
    return sum(cpu_seconds(p) for p in proc_tree(pid))


def wait_port(port, timeout=15.0):
    end = time.time() + timeout
    while time.time() < end:
        try:
            s = socket.create_connection(("127.0.0.1", port), timeout=0.5)
            s.close()
            return True
        except OSError:
            time.sleep(0.05)
    return False


def server_measured(cmd, port, requests=3000, concurrency=8):
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         start_new_session=True)
    try:
        if not wait_port(port):
            raise RuntimeError("%s never listened on %d" % (" ".join(cmd), port))
        time.sleep(0.5)
        idle = tree_rss_kb(p.pid)
        cpu0 = tree_cpu_seconds(p.pid)
        wall0 = time.perf_counter()
        per = requests // concurrency
        errors = []

        def worker():
            for _ in range(per):
                try:
                    c = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
                    c.request("GET", "/health")
                    r = c.getresponse()
                    r.read()
                    if r.status != 200:
                        errors.append(r.status)
                    c.close()
                except Exception as e:  # noqa: BLE001 - report, do not hide
                    errors.append(repr(e))
                    return

        ts = [threading.Thread(target=worker) for _ in range(concurrency)]
        for t in ts:
            t.start()
        for t in ts:
            t.join()
        wall = time.perf_counter() - wall0
        cpu = tree_cpu_seconds(p.pid) - cpu0
        loaded = tree_rss_kb(p.pid)
        served = requests - len(errors)
        if errors:
            raise RuntimeError("%d request errors, first: %s" % (len(errors), errors[0]))
        return {
            "idle_kb": idle,
            "loaded_kb": loaded,
            "cpu_ms": cpu * 1000.0 / served,
            "rps": served / wall,
        }
    finally:
        p.kill()
        p.wait()


def main():
    requests = 3000
    if "--requests" in sys.argv:
        requests = int(sys.argv[sys.argv.index("--requests") + 1])

    global WRAPPER
    WRAPPER = build_wrapper()
    print("building Go binaries and native programs")
    go_bins = {}
    for n in ALL:
        out = os.path.join(BIN, "go-" + n)
        subprocess.run(["go", "build", "-o", out, os.path.join(WORK, n + ".go")], check=True)
        go_bins[n] = out
    nat_bins = {}
    for n in NATIVE:
        out = os.path.join(BIN, "nat-" + n)
        r = subprocess.run([MIDAD, "build", "--native-all", "--backend", "cranelift", os.path.join(WORK, n + ".md"),
                            "-o", out], capture_output=True, text=True)
        if r.returncode == 0:
            nat_bins[n] = out
        else:
            print("  native refused %s: %s" % (n, (r.stderr or r.stdout).strip()[:120]))
    c_bins = {}
    for n in NATIVE:
        out = os.path.join(BIN, "c-" + n)
        r = subprocess.run([MIDAD, "build", "--native-all", "--backend", "c",
                            os.path.join(WORK, n + ".md"), "-o", out],
                           capture_output=True, text=True)
        if r.returncode == 0:
            c_bins[n] = out
        else:
            print("  C backend refused %s: %s" % (n, (r.stderr or r.stdout).strip()[:110]))

    print("\n## Memory and startup, per workload\n")
    print("| workload | midad interp | midad native (Cranelift) | midad native (C) | Go | Node |")
    print("| --- | --- | --- | --- | --- | --- |")
    rows = []
    for n in ALL:
        interp = run_measured([MIDAD, "run", "--no-limit", os.path.join(WORK, n + ".md")])
        native = run_measured([nat_bins[n]]) if n in nat_bins else (None, None)
        cb = run_measured([c_bins[n]]) if n in c_bins else (None, None)
        go = run_measured([go_bins[n]])
        node = run_measured(["node", os.path.join(WORK, n + ".js")])
        rows.append((n, interp, native, cb, go, node))
        fmt = lambda t: "%.0f ms / %.1f MB" % (t[0], t[1] / 1024.0) if t[0] is not None else "n/a"
        print("| %s | %s | %s | %s | %s | %s |"
              % (n, fmt(interp), fmt(native), fmt(cb), fmt(go), fmt(node)))

    print("\n## Startup and artifact size\n")
    subprocess.run(["go", "build", "-o", os.path.join(BIN, "go-hello"),
                    os.path.join(ROOT, "bench", "hello.go")], check=True)
    hello_midad = run_measured([MIDAD, "run", "--no-limit", os.path.join(ROOT, "bench", "hello.md")], reps=11)
    hello_go = run_measured([os.path.join(BIN, "go-hello")], reps=11)
    hello_node = run_measured(["node", os.path.join(ROOT, "bench", "hello.js")], reps=11)
    print("| runtime | startup | artifact | artifact size |")
    print("| --- | --- | --- | --- |")
    print("| midad (interpreter) | %.1f ms | target/release/midad | %.1f MB |"
          % (hello_midad[0], os.path.getsize(MIDAD) / 1048576.0))
    nat_hello = os.path.join(BIN, "nat-hello")
    r = subprocess.run([MIDAD, "build", "--native-all", "--backend", "cranelift", os.path.join(ROOT, "bench", "hello.md"),
                        "-o", nat_hello], capture_output=True, text=True)
    if r.returncode == 0:
        hello_nat = run_measured([nat_hello], reps=11)
        print("| midad (native) | %.1f ms | native hello binary | %.2f MB |"
              % (hello_nat[0], os.path.getsize(nat_hello) / 1048576.0))
    else:
        print("| midad (native) | n/a | build refused hello: %s | |" % (r.stderr or r.stdout).strip()[:80])
    c_hello = os.path.join(BIN, "c-hello")
    r = subprocess.run([MIDAD, "build", "--native-all", "--backend", "c",
                        os.path.join(ROOT, "bench", "hello.md"), "-o", c_hello],
                       capture_output=True, text=True)
    if r.returncode == 0:
        hello_c = run_measured([c_hello], reps=11)
        print("| midad (native, C backend) | %.1f ms | C hello binary | %.2f MB |"
              % (hello_c[0], os.path.getsize(c_hello) / 1048576.0))
    else:
        print("| midad (native, C backend) | n/a | build refused hello: %s | |"
              % (r.stderr or r.stdout).strip()[:80])
    print("| Go | %.1f ms | Go hello binary | %.2f MB |"
          % (hello_go[0], os.path.getsize(os.path.join(BIN, "go-hello")) / 1048576.0))
    print("| Node | %.1f ms | hello.js + node runtime | %d B script, %.1f MB runtime |"
          % (hello_node[0], os.path.getsize(os.path.join(ROOT, "bench", "hello.js")),
             os.path.getsize(os.path.realpath(subprocess.run(["which", "node"], capture_output=True,
                                                             text=True).stdout.strip())) / 1048576.0))

    print("\n## HTTP server, %d requests at %d connections\n" % (requests, 8))
    subprocess.run(["go", "build", "-o", os.path.join(BIN, "gosrv"),
                    os.path.join(ROOT, "bench", "gosrv", "main.go")], check=True)
    servers = [
        ("midad", [MIDAD, "run", os.path.join(ROOT, "bench", "health.md")], 9101),
        ("Node", ["node", os.path.join(ROOT, "bench", "server.js")], 9102),
        ("Go", [os.path.join(BIN, "gosrv")], 9103),
    ]
    print("| server | idle RSS | RSS after load | CPU per request | requests/s |")
    print("| --- | --- | --- | --- | --- |")
    for name, cmd, port in servers:
        s = server_measured(cmd, port, requests=requests)
        print("| %s | %.1f MB | %.1f MB | %.3f ms | %.0f |"
              % (name, s["idle_kb"] / 1024.0, s["loaded_kb"] / 1024.0, s["cpu_ms"], s["rps"]))


if __name__ == "__main__":
    main()
