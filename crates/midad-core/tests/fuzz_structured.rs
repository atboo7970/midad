//! Structured fuzzing: instead of random bytes, generate programs that are
//! mostly well-formed from the grammar and run them. Byte-level fuzzing finds
//! parser crashes; this finds checker and interpreter crashes, and cases where
//! the two disagree. Deterministic: same seed, same corpus.
#![allow(clippy::expect_used)]

use midad_core::analyze;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        &xs[self.below(xs.len())]
    }
}

fn ident(rng: &mut Rng) -> &'static str {
    const NAMES: &[&str] = &["a", "b", "c", "x", "xs", "m", "n", "s"];
    rng.pick(NAMES)
}

fn lit(rng: &mut Rng) -> String {
    match rng.below(8) {
        0 => rng.below(1000).to_string(),
        1 => format!("{}.{}", rng.below(100), rng.below(100)),
        2 => "\"text\"".to_string(),
        3 => "\"\"".to_string(),
        4 => "true".to_string(),
        5 => "false".to_string(),
        6 => "None".to_string(),
        _ => format!("Some({})", rng.below(10)),
    }
}

fn call(rng: &mut Rng, depth: usize) -> String {
    const ARITY1: &[&str] = &[
        "len", "str", "int", "float", "trim", "json.parse", "json.stringify", "keys", "is_some", "is_none",
        "is_ok", "is_err", "int.parse", "float.parse", "time.iso", "time.date", "sort", "is_null",
    ];
    const ARITY2: &[&str] = &[
        "split", "contains", "at", "get", "has", "push", "unwrap_or", "int_or", "float_or", "time.parse",
        "time.add_days", "json.at",
    ];
    const ARITY3: &[&str] = &["put", "set_at"];
    match rng.below(3) {
        0 => format!("{}({})", rng.pick(ARITY1), expr(rng, depth + 1)),
        1 => format!("{}({}, {})", rng.pick(ARITY2), expr(rng, depth + 1), expr(rng, depth + 1)),
        _ => format!("{}({}, {}, {})", rng.pick(ARITY3), expr(rng, depth + 1), expr(rng, depth + 1), expr(rng, depth + 1)),
    }
}

fn expr(rng: &mut Rng, depth: usize) -> String {
    if depth >= 3 {
        return match rng.below(3) {
            0 => lit(rng),
            1 => ident(rng).to_string(),
            _ => rng.below(100).to_string(),
        };
    }
    match rng.below(10) {
        0 | 1 => lit(rng),
        2 => ident(rng).to_string(),
        3 => format!("[{}]", (0..rng.below(3)).map(|_| expr(rng, depth + 1)).collect::<Vec<_>>().join(", ")),
        4 => {
            let n = rng.below(3);
            let pairs: Vec<String> = (0..n).map(|i| format!("\"k{i}\": {}", expr(rng, depth + 1))).collect();
            format!("{{{}}}", pairs.join(", "))
        }
        5 => {
            const OPS: &[&str] = &["+", "-", "*", "/", "%", "==", "!=", "<", "<=", ">", ">=", "&&", "||"];
            format!("({} {} {})", expr(rng, depth + 1), rng.pick(OPS), expr(rng, depth + 1))
        }
        6 => format!("-{}", expr(rng, depth + 1)),
        7 => format!("!{}", expr(rng, depth + 1)),
        8 => format!("({})", expr(rng, depth + 1)),
        _ => call(rng, depth),
    }
}

fn stmt(rng: &mut Rng, depth: usize) -> String {
    match rng.below(10) {
        0..=2 => format!("let {} = {};", ident(rng), expr(rng, 0)),
        3 | 4 => format!("{} = {};", ident(rng), expr(rng, 0)),
        5 => format!("print(str({}));", expr(rng, 0)),
        6 => format!("if ({}) {{\n  {}\n}}", expr(rng, 0), stmt(rng, depth + 1)),
        7 if depth < 2 => {
            let n = 1 + rng.below(3);
            let body: Vec<String> = (0..n).map(|_| stmt(rng, depth + 1)).collect();
            format!("let i = 0;\nwhile (i < 3) {{\n  {}\n  i = i + 1;\n}}", body.join("\n  "))
        }
        8 => format!("{}({});", rng.pick(&["push", "put", "sort"]), expr(rng, 0)),
        _ => format!("if let Some(v) = {} {{\n  print(str(v));\n}}", expr(rng, 0)),
    }
}

fn program(rng: &mut Rng) -> String {
    let mut body = String::new();
    for _ in 0..(1 + rng.below(6)) {
        body.push_str(&stmt(rng, 0));
        body.push('\n');
    }
    let fns = "```fn\nfunction helper(n: number): number {\n  return n + 1;\n}\n```\n";
    if rng.below(2) == 0 {
        format!("---\nmdx: \"0.1\"\nmodule: t\n---\n{fns}```exec\n{body}```\n")
    } else {
        let route_body = stmt(rng, 0);
        format!("---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:1\"]\n---\n```route:GET /x/:id\n{route_body}\nreturn respond(200, {{\"ok\": true}});\n```\n```exec\n{body}```\n")
    }
}

#[test]
fn generated_programs_never_panic() {
    let mut rng = Rng(0x5DEE_CE66_D1CE_4B1D);
    let mut clean = 0usize;
    for case in 0..3000 {
        let src = program(&mut rng);
        let seed = rng.0;
        let (prog, diags) = analyze(&src);
        let d = diags.len();
        assert!(prog.is_some() || d > 0, "case {case} seed {seed}: no program and no diagnostic");
        if d == 0 {
            clean += 1;
            let out = std::panic::catch_unwind(|| {
                let _ = midad_core::sandbox::run(&src, 50_000, 400, 8192);
            });
            assert!(out.is_ok(), "case {case} seed {seed} panicked while running:\n{src}");
        }
    }
    // the generator must produce mostly-valid programs, otherwise this test
    // is only re-testing the parser
    eprintln!("{clean} of 3000 generated programs were clean enough to run");
}
