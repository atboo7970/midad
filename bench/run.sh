#!/usr/bin/env bash
# Reproduces BENCHMARKS.md numbers. Needs: cargo, node, python3, go. Run from repo root.
set -e
cargo build --release -q
MDX=target/release/midad
BENCH=target/release/midad-bench
mkdir -p /tmp/mdxbench
(cd bench/gosrv && go build -o /tmp/mdxbench/gosrv main.go)
go build -o /tmp/mdxbench/fibgo bench/fib.go
go build -o /tmp/mdxbench/hellogo bench/hello.go
python3 bench/timeit.py "$MDX" "$@"
