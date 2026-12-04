#!/usr/bin/env bash
# Reproduces BENCHMARKS.md numbers. Needs: cargo, node, python3, go. Run from repo root.
set -e
cargo build --release -q
MIDAD=target/release/midad
BENCH=target/release/midad-bench
mkdir -p /tmp/midadbench
(cd bench/gosrv && go build -o /tmp/midadbench/gosrv main.go)
go build -o /tmp/midadbench/fibgo bench/fib.go
go build -o /tmp/midadbench/hellogo bench/hello.go
python3 bench/timeit.py "$MIDAD" "$@"
