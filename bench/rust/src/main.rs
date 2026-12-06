//! The Rust column of the benchmark suite.
//!
//! One binary, one workload per argument, and each one does the same work as the
//! `.md`, `.go` and `.js` file next to it in `bench/workloads`: same counts, same
//! output, so `bench/suite.py` can compare the printed result and refuse a
//! fast-but-wrong row. Nothing here is tuned beyond `--release` with thin LTO,
//! which is what a person writing this program would get from `cargo build
//! --release`.
//!
//! Workloads without a Rust implementation here (json, template, heavy) are
//! reported as n/a rather than approximated: a Rust program that skipped the
//! parse would be a number for different work.

use std::collections::HashMap;

fn main() {
    let which = std::env::args().nth(1).unwrap_or_default();
    match which.as_str() {
        "loops" => loops(),
        "fib" => println!("{}", fib(27)),
        "strcat" => strcat(),
        "splitjoin" => splitjoin(),
        "lists" => lists(),
        "maps" => maps(),
        "db" => db(),
        other => {
            eprintln!("no such workload: {other} (loops, fib, strcat, splitjoin, lists, maps, db)");
            std::process::exit(2);
        }
    }
}

/// A group-by over 200,000 records: the CPU side of a query, no storage engine.
fn db() {
    let mut sums: HashMap<String, u64> = HashMap::new();
    let mut counts: HashMap<String, u64> = HashMap::new();
    for i in 0u64..200_000 {
        let key = format!("r{}", i % 97);
        let amount = (i * 7) % 1000;
        *sums.entry(key.clone()).or_insert(0) += amount;
        *counts.entry(key).or_insert(0) += 1;
    }
    let mut total: u64 = 0;
    let mut out = String::new();
    for k in 0..97u64 {
        let key = format!("r{k}");
        let s = sums.get(&key).copied().unwrap_or(0);
        let c = counts.get(&key).copied().unwrap_or(0);
        total += s;
        out.push_str(&format!("{key}={s}/{c}\n"));
    }
    out.push_str(&format!("total={total}"));
    println!("{out}");
}

fn loops() {
    let mut i: u64 = 0;
    let mut sum: u64 = 0;
    while i < 20_000_000 {
        sum += i;
        i += 1;
    }
    println!("{sum}");
}

fn fib(n: u64) -> u64 {
    if n < 2 {
        return n;
    }
    fib(n - 1) + fib(n - 2)
}

fn strcat() {
    let mut s = String::new();
    for _ in 0..5_000 {
        s.push_str("ab");
    }
    println!("{}", s.len());
}

fn splitjoin() {
    let doc: String = (0..200)
        .map(|i| format!("item{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let mut n: usize = 0;
    for _ in 0..200 {
        let parts: Vec<&str> = doc.split(',').collect();
        n += parts.join("-").len();
    }
    println!("{n}");
}

fn lists() {
    let mut xs: Vec<u64> = Vec::new();
    for i in 0..20_000u64 {
        xs.push(i);
    }
    let mut sum: u64 = 0;
    for v in &xs {
        sum += *v;
    }
    println!("{sum}");
}

fn maps() {
    let mut m: HashMap<String, u64> = HashMap::new();
    for i in 0..20_000u64 {
        m.insert(format!("k{i}"), i);
    }
    println!("{}", m.len());
}
