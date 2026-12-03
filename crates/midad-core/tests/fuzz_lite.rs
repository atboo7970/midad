//! A deterministic, in-process fuzz pass over the parser, the checker and the
//! interpreter. No external fuzzer: a small PRNG generates inputs, including
//! mutations of valid programs, and every stage must return instead of
//! panicking. A panic fails the test with the input that caused it.
#![allow(clippy::expect_used)]

use midad_core::analyze;

/// xorshift64*, so the corpus is identical on every run and any failure is
/// reproducible from the seed printed with it.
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
}

const SEEDS: &[&str] = &[
    "---\nmdx: \"0.1\"\nmodule: t\n---\n```exec\nprint(\"hi\");\n```\n",
    "---\nmdx: \"0.1\"\nmodule: t\n---\n```fn\nfunction f(n: number): number {\n  return n + 1;\n}\n```\n```exec\nprint(str(f(1)));\n```\n",
    "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:1\"]\n---\n```route:GET /x/:id\nreturn respond(200, {\"id\": get(get(req, \"params\"), \"id\")});\n```\n",
    "---\nmdx: \"0.1\"\nmodule: t\n---\n```state\nn: number = 0;\n```\n```exec\nn = n + 1;\nprint(str(n));\n```\n",
    "---\nmdx: \"0.1\"\nmodule: t\n---\n```exec\nlet xs = [];\nxs = push(xs, 1);\nprint(json.stringify(xs));\n```\n",
];

const ALPHABET: &[u8] = b"{}[]()\"'`:-+*/<>=!?.,\n\t #$%&|^~_0123456789abcxyzXYZ";

#[test]
fn random_bytes_never_panic_the_front_end() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for case in 0..4000 {
        let len = 1 + rng.below(300);
        let mut s = String::new();
        for _ in 0..len {
            s.push(ALPHABET[rng.below(ALPHABET.len())] as char);
        }
        // any panic inside analyze or the sandbox fails the test through
        // catch_unwind, and the seed makes the case reproducible
        let seed = rng.0;
        let front = std::panic::catch_unwind(|| analyze(&s).1.len());
        assert!(front.is_ok(), "case {case} seed {seed} panicked in analyze on {s:?}");
        let run = std::panic::catch_unwind(|| { let _ = midad_core::sandbox::run(&s, 5_000, 200, 4096); });
        assert!(run.is_ok(), "case {case} seed {seed} panicked in the sandbox on {s:?}");
    }
}

#[test]
fn mutated_programs_never_panic_any_stage() {
    let mut rng = Rng(0xDEAD_BEEF_CAFE_1234);
    for case in 0..3000 {
        let base = SEEDS[rng.below(SEEDS.len())];
        let mut bytes: Vec<u8> = base.as_bytes().to_vec();
        let edits = 1 + rng.below(6);
        for _ in 0..edits {
            match rng.below(3) {
                0 if !bytes.is_empty() => {
                    let i = rng.below(bytes.len());
                    bytes.remove(i);
                }
                1 => {
                    let i = rng.below(bytes.len() + 1);
                    bytes.insert(i, ALPHABET[rng.below(ALPHABET.len())]);
                }
                _ if !bytes.is_empty() => {
                    let i = rng.below(bytes.len());
                    bytes[i] = ALPHABET[rng.below(ALPHABET.len())];
                }
                _ => {}
            }
        }
        let Ok(text) = String::from_utf8(bytes) else { continue };
        let seed = rng.0;
        let (prog, diags) = analyze(&text);
        // when it still parses cleanly, it must also be safe to run
        if diags.is_empty() && prog.is_some() {
            let out = std::panic::catch_unwind(|| midad_core::sandbox::run(&text, 20_000, 400, 4096));
            assert!(out.is_ok(), "case {case} seed {seed} panicked:\n{text}");
        }
    }
}

#[test]
fn json_and_number_parsing_never_panics() {
    let mut rng = Rng(0x0123_4567_89AB_CDEF);
    for _ in 0..3000 {
        let len = 1 + rng.below(200);
        let mut s = String::new();
        for _ in 0..len {
            s.push(ALPHABET[rng.below(ALPHABET.len())] as char);
        }
        let body = format!("```exec\nlet v = json.parse({});\nprint(str(len(str(v))));\nprint(str(int_or({}, 0)));\n```", quote(&s), quote(&s));
        let src = format!("---\nmdx: \"0.1\"\nmodule: t\n---\n{body}");
        let (prog, diags) = analyze(&src);
        if diags.is_empty() && prog.is_some() {
            let out = std::panic::catch_unwind(|| midad_core::sandbox::run(&src, 20_000, 400, 4096));
            assert!(out.is_ok(), "panicked on {s:?}");
        }
    }
}

fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
