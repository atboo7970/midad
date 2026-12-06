import subprocess, sys, time, statistics, os, signal, json
MIDAD = sys.argv[1]
def t_once(cmd):
    s = time.perf_counter(); subprocess.run(cmd, stdout=subprocess.DEVNULL, check=True); return (time.perf_counter()-s)*1000
def timeit(name, cmd, n):
    t_once(cmd)
    xs = [t_once(cmd) for _ in range(n)]
    return {"name": name, "n": n, "median_ms": round(statistics.median(xs), 2), "min_ms": round(min(xs), 2), "p95_ms": round(sorted(xs)[int(n*0.95)-1], 2)}
res = {"startup": [], "fib27": [], "http": []}
for name, cmd in [("midad", [MIDAD, "run", "--no-limit", "bench/hello.md"]), ("go", ["/tmp/midadbench/hellogo"]), ("node", ["node", "bench/hello.js"]), ("python3", ["python3", "bench/hello.py"])]:
    res["startup"].append(timeit(name, cmd, 200))
for name, cmd in [("midad", [MIDAD, "run", "--no-limit", "bench/fib.md"]), ("go", ["/tmp/midadbench/fibgo"]), ("node", ["node", "bench/fib.js"]), ("python3", ["python3", "bench/fib.py"])]:
    res["fib27"].append(timeit(name, cmd, 5))
servers = [("midad", [MIDAD, "run", "bench/health.md"], 9101), ("node", ["node", "bench/server.js"], 9102), ("go", ["/tmp/midadbench/gosrv"], 9103), ("python3 http.server", ["python3", "bench/server.py"], 9104)]
for name, cmd, port in servers:
    p = subprocess.Popen(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(1.0)
    out = subprocess.run(["target/release/midad-bench", f"127.0.0.1:{port}", "/health", "8", "5"], capture_output=True, text=True).stdout.strip()
    p.send_signal(signal.SIGTERM); p.wait()
    res["http"].append({"name": name, "result": out})
print(json.dumps(res, indent=1))
