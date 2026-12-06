# 38_bundle_backend_parity

The third build mode: `midad build` without `--native-all` bundles the interpreter and the source. It keeps the runtime canonical-path check, so the same program that leaks when compiled natively is refused when bundled. That is the parity line: interpreted and bundled hold, compiled does not (cases 13, 14).
