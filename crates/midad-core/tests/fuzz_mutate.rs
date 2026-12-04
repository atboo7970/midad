//! Mutation fuzzing over the real example programs.
//!
//! The other two fuzz tests generate syntax from scratch. This one takes every
//! program we ship, mutates the bytes (delete, insert, duplicate, replace with a
//! byte from a grammar-hostile alphabet), and requires the parser to answer Ok
//! or Err. A panic, an index out of range, or a slice on a non-boundary is a
//! bug: the parser is what a user's broken file hits first.
//!
//! Deterministic: the generator is a seeded xorshift, so a failure is
//! reproducible from the printed seed.

use std::path::Path;

/// xorshift64*, small and good enough to shake a parser.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() % n as u64) as usize
        }
    }
}

fn corpus() -> Vec<(String, String)> {
    let mut out = Vec::new();
    // tests run with the crate as cwd; the corpus lives at the repo root
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(|| Path::new(".").to_path_buf());
    let mut stack = vec![root.join("examples"), root.join("bench")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "md") {
                if let Ok(src) = std::fs::read_to_string(&p) {
                    out.push((p.display().to_string(), src));
                }
            }
        }
    }
    out
}

fn mutate(rng: &mut Rng, src: &str) -> String {
    let mut bytes = src.as_bytes().to_vec();
    // hostile bytes: fence characters, quotes, braces, digits, unicode
    // continuation bytes, a NUL, and the em dash we never emit
    const ALPHABET: &[u8] = b"`{}[]()\"'\n\t :,.0123456789-*#|\\\xff\x00\xe2\x80\x94";
    let rounds = 1 + rng.below(8);
    for _ in 0..rounds {
        if bytes.is_empty() {
            bytes.push(b'a');
        }
        let at = rng.below(bytes.len());
        match rng.below(5) {
            0 => {
                bytes.remove(at);
            }
            1 => bytes.insert(at, ALPHABET[rng.below(ALPHABET.len())]),
            2 => {
                let b = bytes[at];
                bytes.insert(at, b);
            }
            3 => {
                bytes[at] = ALPHABET[rng.below(ALPHABET.len())];
            }
            _ => {
                let end = (at + 1 + rng.below(24)).min(bytes.len());
                bytes.drain(at..end);
            }
        }
    }
    // the parser takes &str; lossy conversion keeps every mutation in scope
    // (a real user's file is valid UTF-8, and invalid bytes are covered by the
    // byte-level fuzz test)
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn mutated_examples_never_panic() {
    let corpus = corpus();
    assert!(!corpus.is_empty(), "no example programs found; run from the repo root");
    let mut rng = Rng(0x5eed_1234_abcd_0001);
    let cases = std::env::var("MIDAD_FUZZ_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(2_000);
    for i in 0..cases {
        let (name, src) = &corpus[rng.below(corpus.len())];
        let mutated = mutate(&mut rng, src);
        let result = std::panic::catch_unwind(|| midad_core::parse::parse(&mutated));
        match result {
            Ok(_) => {}
            Err(_) => panic!("parser panicked on case {i}, seed base 0x5eed1234abcd0001, from {name}"),
        }
    }
}
