#!/usr/bin/env bash
# Measures resident memory over a long run, for each engine, and prints the
# numbers docs/MEMORY.md quotes.
#
#   bench/memory/run.sh            the full run: a few minutes per row
#   bench/memory/run.sh --quick    a few seconds per row, to check the harness
#
# Needs a release build (`cargo build --release`), a C compiler, and `ps`.
# MIDAD overrides the binary (default target/release/midad).
#
# What it does: starts one program per row, samples its resident set from `ps`
# every SAMPLE seconds while it works, and reports the first and last sample
# with the work the program did between them. A row whose delta is zero did not
# grow; the number under `bytes/work` is the growth divided by the work, so a
# reader sees the resolution of the claim rather than a verdict.
set -euo pipefail
cd "$(dirname "$0")/../.."

MIDAD=${MIDAD:-target/release/midad}
QUICK=0
SERIES=0
ONLY=all
while [ $# -gt 0 ]; do
  case "$1" in
    --quick) QUICK=1 ;;
    --series) SERIES=1 ;;
    --only) shift; ONLY=${1:-} ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done
[ -x "$MIDAD" ] || { echo "no $MIDAD: run cargo build --release" >&2; exit 1; }

TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
PORT=8791
SAMPLE=5

# The run sizes. Each is chosen to keep one row to a couple of minutes on the
# reference box; a slower box just takes longer, and the table prints the wall
# time so the difference is visible rather than hidden.
ITERS_C=1000000000
ITERS_CR=200000000
ITERS_INT=100000000
REQUESTS_NATIVE=6000000
REQUESTS_INTERP=1500000
CLIENT_SECS=600
if [ "$QUICK" = 1 ]; then
  ITERS_C=2000000; ITERS_CR=400000; ITERS_INT=200000
  REQUESTS_NATIVE=20000; REQUESTS_INTERP=20000; CLIENT_SECS=60
fi

rss() { ps -o rss= -p "$1" 2>/dev/null | tr -d ' '; }

# sample PID FILE: appends "seconds<TAB>rss_kb" until PID exits.
sample() {
  local pid=$1 out=$2 t0
  t0=$(date +%s)
  : > "$out"
  while kill -0 "$pid" 2>/dev/null; do
    printf '%s\t%s\n' "$(( $(date +%s) - t0 ))" "$(rss "$pid" || echo 0)" >> "$out"
    sleep "$SAMPLE"
  done
}

# wait_port PORT: returns once 127.0.0.1:PORT accepts, or fails after 30 s.
wait_port() {
  local i
  for i in $(seq 1 300); do
    if (exec 3<>"/dev/tcp/127.0.0.1/$1") 2>/dev/null; then return 0; fi
    sleep 0.1
  done
  return 1
}

printf '%-24s %12s %7s %9s %9s %9s %11s %8s\n' \
  engine work wall_s rss_start rss_end delta_kb bytes/work samples
printf '%-24s %12s %7s %9s %9s %9s %11s %8s\n' \
  ------------------------ ------------ ------- --------- --------- --------- ----------- --------

# report LABEL WORK WALL_NS FILE
report() {
  local label=$1 work=$2 wall=$3 file=$4 first last n delta bytes
  if [ ! -s "$file" ]; then
    printf '%-24s %12s %7.1f %9s %9s %9s %11s %8s\n' "$label" "$work" 0 - - - - 0
    return
  fi
  first=$(head -1 "$file" | cut -f2)
  last=$(tail -1 "$file" | cut -f2)
  n=$(wc -l < "$file")
  delta=$(( last - first ))
  bytes=$(awk -v d="$delta" -v w="$work" 'BEGIN { printf "%.3f", d * 1024.0 / w }')
  printf '%-24s %12s %7.1f %9s %9s %9s %11s %8s\n' \
    "$label" "$work" "$(awk -v w="$wall" 'BEGIN { printf "%.1f", w / 1e9 }')" \
    "$first" "$last" "$delta" "$bytes" "$n"
  # The series, so a reader can tell a leak (a line that keeps climbing) from a
  # process that took its memory up front and then held it.
  if [ "$SERIES" = 1 ]; then
    printf '  samples: '
    awk -F'\t' '{ printf "%s:%s ", $1, $2 }' "$file"
    printf '\n'
  fi
}

# run_loop LABEL ITERS CMD...: runs CMD to completion under the sampler.
run_loop() {
  local label=$1 iters=$2 t0 t1 pid spid
  shift 2
  t0=$(date +%s%N)
  "$@" > "$TMP/$label.out" 2> "$TMP/$label.err" &
  pid=$!
  sample "$pid" "$TMP/$label.tsv" &
  spid=$!
  if ! wait "$pid"; then
    echo "$label failed:" >&2
    tail -5 "$TMP/$label.err" >&2
    kill "$spid" 2>/dev/null || true
    return 1
  fi
  t1=$(date +%s%N)
  kill "$spid" 2>/dev/null || true
  wait "$spid" 2>/dev/null || true
  report "$label" "$iters" "$(( t1 - t0 ))" "$TMP/$label.tsv"
  # A whole-program C build made with -DMX_STATS reports its own count.
  grep '^mx-stats:' "$TMP/$label.err" 2>/dev/null | sed 's/^mx-stats: */  /' || true
}

# gen_loop ITERS FILE: loop.md with its iteration count replaced.
gen_loop() { sed "s/^let n = [0-9]*;/let n = $1;/" bench/memory/loop.md > "$2"; }

# loop_rows WHICH: the engines that run a whole program, on the same program.
# WHICH is c, cr, int or all.
loop_rows() {
  local which=${1:-all}
  echo "loop: allocates a map, a list and a string per iteration, keeps none" >&2
  if [ "$which" = all ] || [ "$which" = c ]; then
    gen_loop "$ITERS_C" "$TMP/loop_c.md"
    MIDAD_C_CFLAGS=-DMX_STATS "$MIDAD" build "$TMP/loop_c.md" --native-all --backend c -o "$TMP/loop_c" >/dev/null
    run_loop "c whole program" "$ITERS_C" "$TMP/loop_c"
  fi
  if [ "$which" = all ] || [ "$which" = cr ]; then
    gen_loop "$ITERS_CR" "$TMP/loop_cr.md"
    "$MIDAD" build "$TMP/loop_cr.md" --native-all --backend cranelift -o "$TMP/loop_cr" >/dev/null
    run_loop "cranelift whole program" "$ITERS_CR" "$TMP/loop_cr"
  fi
  if [ "$which" = all ] || [ "$which" = int ]; then
    gen_loop "$ITERS_INT" "$TMP/loop_int.md"
    run_loop "interpreter (midad run)" "$ITERS_INT" "$MIDAD" run "$TMP/loop_int.md"
  fi
}

# run_serve LABEL REQUESTS ARGS...: one server on PORT under a keep-alive client.
run_serve() {
  local label=$1 requests=$2 t0 t1 pid spid done_n
  shift 2
  "$MIDAD" run bench/memory/serve.md "$@" > "$TMP/$label.srv" 2>&1 &
  pid=$!
  if ! wait_port "$PORT"; then
    echo "$label: server did not start:" >&2
    tail -5 "$TMP/$label.srv" >&2
    kill "$pid" 2>/dev/null || true
    return 1
  fi
  sleep 1
  sample "$pid" "$TMP/$label.tsv" &
  spid=$!
  t0=$(date +%s%N)
  done_n=$("$TMP/load" 127.0.0.1 "$PORT" /work "$requests" "$CLIENT_SECS")
  t1=$(date +%s%N)
  kill "$spid" 2>/dev/null || true
  wait "$spid" 2>/dev/null || true
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  report "$label" "$done_n" "$(( t1 - t0 ))" "$TMP/$label.tsv"
  grep '^midad: route handlers' "$TMP/$label.srv" 2>/dev/null | sed 's/^/  /' || true
  sleep 1
}

# serve_rows WHICH: native, interp or all.
serve_rows() {
  local which=${1:-all}
  echo >&2
  echo "serve: one handler allocating fifty maps, lists and strings per request" >&2
  cc -O2 -o "$TMP/load" bench/memory/load.c
  if [ "$which" = all ] || [ "$which" = native ]; then
    run_serve "serve, native handlers" "$REQUESTS_NATIVE"
  fi
  if [ "$which" = all ] || [ "$which" = interp ]; then
    MIDAD_WORKERS=1 run_serve "serve, interpreted" "$REQUESTS_INTERP" --no-native-handlers
  fi
}

# spike_row: the memory one large request takes, and whether it comes back.
# The arena keeps the blocks a call made and resets them for the next call, so a
# single large request should raise the resident set for the life of the process.
spike_row() {
  echo >&2
  echo "spike: one request that allocates tens of megabytes, then steady load" >&2
  cc -O2 -o "$TMP/load" bench/memory/load.c
  local pid before after steady
  "$MIDAD" run bench/memory/spike.md > "$TMP/spike.srv" 2>&1 &
  pid=$!
  if ! wait_port "$PORT"; then
    echo "spike: server did not start:" >&2
    tail -5 "$TMP/spike.srv" >&2
    kill "$pid" 2>/dev/null || true
    return 1
  fi
  sleep 1
  before=$(rss "$pid")
  "$TMP/load" 127.0.0.1 "$PORT" /big 1 "$CLIENT_SECS" > /dev/null
  sleep 1
  after=$(rss "$pid")
  "$TMP/load" 127.0.0.1 "$PORT" /work 20000 "$CLIENT_SECS" > /dev/null
  sleep 1
  steady=$(rss "$pid")
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  printf '  %-24s %9s kB\n' "before the big request" "$before"
  printf '  %-24s %9s kB\n' "after it" "$after"
  printf '  %-24s %9s kB\n' "after 20000 more" "$steady"
}

# A whole run is several minutes of work; --only takes one row at a time so it
# can be run in pieces, and the rows it did not run are simply absent.
case "$ONLY" in
  all) loop_rows all; serve_rows all; spike_row ;;
  loop) loop_rows all ;;
  loop-c) loop_rows c ;;
  loop-cr) loop_rows cr ;;
  loop-int) loop_rows int ;;
  serve) serve_rows all ;;
  serve-native) serve_rows native ;;
  serve-interp) serve_rows interp ;;
  spike) spike_row ;;
  *) echo "unknown --only $ONLY: all, loop, loop-c, loop-cr, loop-int, serve, serve-native, serve-interp, spike" >&2; exit 2 ;;
esac
