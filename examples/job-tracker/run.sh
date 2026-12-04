#!/bin/sh
# Build the tracker as an AOT binary and run it with today's date and a
# 30-day follow-up window.
#
# MIDADC   points at the compiler if it is not on PATH
#        (e.g. MIDADC=../../target/debug/midadc ./run.sh).
# MIDAD_RT_A points at libmidad_rt.a. The compiler looks for it under
#        ./target/release relative to the CURRENT directory, so building from
#        this subdirectory needs the archive path spelled out. This script
#        finds it in the repo above us if you have not set it.
set -eu
cd "$(dirname "$0")"
MIDADC=${MIDADC:-midadc}
if [ -z "${MIDAD_RT_A:-}" ]; then
  for cand in ../../target/release/libmidad_rt.a ../target/release/libmidad_rt.a; do
    if [ -f "$cand" ]; then
      MIDAD_RT_A=$(cd "$(dirname "$cand")" && pwd)/$(basename "$cand")
      export MIDAD_RT_A
      break
    fi
  done
fi
today=$(date +%F)
cutoff=$(date -d '30 days ago' +%F 2>/dev/null || date -v-30d +%F)
"$MIDADC" tracker.md report -o tracker
./tracker "$today" "$cutoff"
