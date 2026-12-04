//! AOT-compile one scalar-subset midad function into a standalone executable.
//! Usage: midadc <file.md> <fn> [-o OUT]
#![deny(clippy::unwrap_used, clippy::expect_used)]

use std::process::ExitCode;

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().collect();
    if argv.len() < 3 {
        eprintln!("usage: midadc <file.md> <fn> [-o OUT]");
        return ExitCode::from(2);
    }
    let path = &argv[1];
    let fname = &argv[2];
    let mut out = format!("{fname}.bin");
    let mut i = 3;
    while i < argv.len() {
        if argv[i] == "-o" {
            match argv.get(i + 1) {
                Some(o) => {
                    out = o.clone();
                    i += 2;
                }
                None => {
                    eprintln!("-o needs a value");
                    return ExitCode::from(2);
                }
            }
        } else {
            eprintln!("unknown arg: {}", argv[i]);
            return ExitCode::from(2);
        }
    }
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("read {path}: {e}");
            return ExitCode::from(1);
        }
    };
    let (prog, diags) = midad_core::analyze(&src);
    let prog = match prog {
        Some(p) => p,
        None => {
            eprintln!("parse failed: {diags:?}");
            return ExitCode::from(1);
        }
    };
    match midad_native::build_executable(&prog, fname, &out) {
        Ok(()) => {
            println!("built {out}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("native build failed: {e}");
            ExitCode::from(1)
        }
    }
}
