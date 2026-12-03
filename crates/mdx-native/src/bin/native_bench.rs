//! Measure the native (Cranelift JIT) path on an mdx program.
//! Usage: native_bench <file.md> <fn> <args...> [--check-interpreter]
#![deny(clippy::unwrap_used, clippy::expect_used)]

use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().collect();
    if argv.len() < 3 {
        eprintln!("usage: native_bench <file.md> <fn> [int args...]");
        return ExitCode::from(2);
    }
    let path = &argv[1];
    let fname = &argv[2];
    let mut args = Vec::new();
    for a in &argv[3..] {
        match a.parse::<i64>() {
            Ok(v) => args.push(mdx_native::Ret::Int(v)),
            Err(_) => {
                eprintln!("bad int arg: {a}");
                return ExitCode::from(2);
            }
        }
    }
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("read {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let (prog, diags) = mdx_core::analyze(&src);
    let prog = match prog {
        Some(p) => p,
        None => {
            eprintln!("parse failed: {diags:?}");
            return ExitCode::from(1);
        }
    };
    let t0 = Instant::now();
    let mut jit = match mdx_native::compile(&prog) {
        Ok(j) => j,
        Err(e) => {
            eprintln!("native compile failed: {e}");
            return ExitCode::from(1);
        }
    };
    let compile_ms = t0.elapsed().as_secs_f64() * 1000.0;

    // warmup + correctness run
    let v = match jit.call(fname, &args) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("call failed: {e}");
            return ExitCode::from(1);
        }
    };
    println!("value: {v:?}");
    println!("compile_ms: {compile_ms:.3}");

    // timed runs
    let mut best = f64::INFINITY;
    let mut times = Vec::new();
    for _ in 0..30 {
        mdx_native::clear_arena();
        let t = Instant::now();
        match jit.call(fname, &args) {
            Ok(_) => {}
            Err(e) => {
                eprintln!("call failed: {e}");
                return ExitCode::from(1);
            }
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        times.push(ms);
        if ms < best {
            best = ms;
        }
    }
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let median = times[times.len() / 2];
    println!("runs: 30");
    println!("best_ms: {best:.3}");
    println!("median_ms: {median:.3}");
    ExitCode::SUCCESS
}
