#!/bin/bash
# One-off hosted-VM benchmark: midad (interpreted, 1 and N workers), Go and
# Node, same machine, interleaved rounds. Not a production claim.
# usage: run.sh MIDAD_BINARY [ROUNDS] [SECONDS] [CONNS]
set -u
MIDAD=$1; ROUNDS=${2:-5}; SECS=${3:-8}; CONNS=${4:-32}
HERE=$(cd "$(dirname "$0")" && pwd)
OUT=${OUT:-/tmp/hosted-bench}; mkdir -p "$OUT"
CORES=$(nproc)
cc -O2 -o "$OUT/loadgen" "$HERE/loadgen.c" -lpthread || exit 1
(cd "$OUT" && go build -o gosrv "$HERE/servers.go") || exit 1
P=19000
gen() { sed "s/PORT/$1/" "$HERE/midad.md" > "$OUT/midad-$1.md"; }
start() { # name port
  case $1 in
    midad1) gen $2; MIDAD_WORKERS=1 "$MIDAD" run "$OUT/midad-$2.md" --listen 127.0.0.1:$2 >/dev/null 2>"$OUT/$1.err" & ;;
    midadN) gen $2; MIDAD_WORKERS=$CORES "$MIDAD" run "$OUT/midad-$2.md" --listen 127.0.0.1:$2 >/dev/null 2>"$OUT/$1.err" & ;;
    go) "$OUT/gosrv" $2 >/dev/null 2>&1 & ;;
    node) node "$HERE/servers.js" $2 >/dev/null 2>&1 & ;;
  esac
  PID=$!
  for i in $(seq 1 50); do (echo > /dev/tcp/127.0.0.1/$2) 2>/dev/null && return 0; sleep 0.2; done
  echo "server $1 did not start" >&2; return 1
}
echo "cores=$CORES rounds=$ROUNDS seconds=$SECS connections=$CONNS" | tee "$OUT/header.txt"
uname -srm | tee -a "$OUT/header.txt"; (go version; node --version; rustc --version) 2>&1 | tee -a "$OUT/header.txt"
: > "$OUT/results.tsv"
for round in $(seq 1 "$ROUNDS"); do
  for route in "tiny /links/42?q=hello" "big /big"; do
    read rname rpath <<<"$route"
    for srv in midad1 midadN go node; do
      P=$((P+1))
      if start $srv $P; then
        "$OUT/loadgen" $P "$rpath" 4 1 >/dev/null   # warm-up
        r=$("$OUT/loadgen" $P "$rpath" "$CONNS" "$SECS")
        kill $PID 2>/dev/null; wait $PID 2>/dev/null
        echo -e "$round\t$rname\t$srv\t$r" | tee -a "$OUT/results.tsv"
      else
        echo -e "$round\t$rname\t$srv\tSTART-FAILED" | tee -a "$OUT/results.tsv"
      fi
    done
  done
done
python3 - "$OUT/results.tsv" > "$OUT/summary.md" <<'PY'
import sys, re, statistics as st
rows = {}
for line in open(sys.argv[1]):
    p = line.rstrip("\n").split("\t")
    if len(p) < 4 or p[3] == "START-FAILED":
        continue
    m = dict(kv.split("=") for kv in p[3].split())
    rows.setdefault((p[1], p[2]), []).append((float(m["rps"]), float(m["mean_latency_us"]), int(m["errors"]), int(m["requests"])))
print("| route | server | median req/s | min..max req/s | mean latency us | errors | runs |")
print("|---|---|---|---|---|---|---|")
for (route, srv), v in sorted(rows.items()):
    rps = [x[0] for x in v]
    print(f"| {route} | {srv} | {st.median(rps):.0f} | {min(rps):.0f}..{max(rps):.0f} | {st.median(x[1] for x in v):.0f} | {sum(x[2] for x in v)} | {len(v)} |")
PY
cat "$OUT/header.txt" "$OUT/summary.md"
