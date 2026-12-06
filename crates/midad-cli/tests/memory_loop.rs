//! A loop that builds a map, a list and a string and keeps none of them must
//! not grow.
//!
//! The Cranelift backend used to leave one reference on every map and every
//! list a loop body built: the runtime's builders (`list_push`, `map_put`)
//! borrow their container and hand back a reference the caller owns, and the
//! code that built literals kept both. The containers therefore outlived the
//! loop that made them, at a fixed 176 bytes per map and 160 per list, however
//! many keys or elements they held.
//!
//! The check is the one docs/MEMORY.md quotes: run the same program at two
//! iteration counts and compare peak resident set. A leak is a constant number
//! of bytes per iteration; a program that takes its memory up front and holds
//! it shows the same figure at both counts.
#![allow(clippy::expect_used)]

use std::process::{Command, Stdio};

/// Bytes of growth per iteration that count as noise. Zero is the answer we
/// want; this allows a page of allocator rounding across the whole difference.
const SLOP_BYTES_PER_ITERATION: f64 = 1.0;

const LO: u64 = 2_000_000;
const HI: u64 = 8_000_000;

fn program(body: &str, iters: u64) -> String {
    format!(
        "---\nmidad: \"0.1\"\nmodule: mem\n---\n\n```exec\nlet n = {iters};\nlet i = 0;\nlet total = 0;\nwhile (i < n) {{\n{body}\n  i = i + 1;\n}}\nprint(str(total));\n```\n"
    )
}

/// Peak resident set of a finished program, in kilobytes.
///
/// `/proc/<pid>/status` carries the peak (`VmHWM`) while the process lives, so
/// the loop polls it and keeps the last reading it sees.
fn peak_rss_kb(mut child: std::process::Child) -> u64 {
    let pid = child.id();
    let path = format!("/proc/{pid}/status");
    let mut peak = 0u64;
    loop {
        if let Ok(text) = std::fs::read_to_string(&path) {
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("VmHWM:") {
                    if let Some(kb) = rest.split_whitespace().next().and_then(|v| v.parse::<u64>().ok()) {
                        peak = peak.max(kb);
                    }
                }
            }
        }
        match child.try_wait().expect("wait for the program") {
            Some(status) => {
                assert!(status.success(), "the program must run, not refuse");
                return peak;
            }
            None => std::thread::sleep(std::time::Duration::from_millis(2)),
        }
    }
}

/// Build `body` as a Cranelift binary at `iters` iterations and return its peak
/// resident set in kilobytes.
fn peak_for(tag: &str, body: &str, iters: u64) -> u64 {
    let dir = std::env::temp_dir().join(format!("midad-mem-{}-{tag}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let src = dir.join(format!("{tag}_{iters}.md"));
    let bin = dir.join(format!("{tag}_{iters}"));
    std::fs::write(&src, program(body, iters)).expect("write the program");
    let built = Command::new(env!("CARGO_BIN_EXE_midad"))
        .arg("build")
        .arg(&src)
        .args(["--native-all", "--backend", "cranelift", "-o"])
        .arg(&bin)
        .output()
        .expect("build the program");
    assert!(
        built.status.success(),
        "cranelift build failed for {tag}: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let child = Command::new(&bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("run the built program");
    peak_rss_kb(child)
}

fn bytes_per_iteration(tag: &str, body: &str) {
    let lo = peak_for(tag, body, LO);
    let hi = peak_for(tag, body, HI);
    let per_iteration = (hi as f64 - lo as f64) * 1024.0 / (HI - LO) as f64;
    assert!(
        per_iteration < SLOP_BYTES_PER_ITERATION,
        "{tag}: the loop grew {per_iteration:.2} bytes per iteration \
         ({lo} kB at {LO} iterations, {hi} kB at {HI}); a container built in the \
         loop is outliving it"
    );
}

#[test]
fn a_map_built_in_a_loop_does_not_outlive_it() {
    bytes_per_iteration("map", "  let m = {\"k\": i, \"j\": i + 1};\n  total = total + get(m, \"k\");");
}

#[test]
fn a_list_built_in_a_loop_does_not_outlive_it() {
    bytes_per_iteration("list", "  let l = [i, i + 1, i + 2];\n  total = total + len(l);");
}

#[test]
fn a_string_built_in_a_loop_does_not_outlive_it() {
    bytes_per_iteration("str", "  let s = \"abc\" + str(i);\n  total = total + len(s);");
}
