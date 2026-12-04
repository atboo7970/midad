//! Sandboxed evaluation, for the playground on the website.
//!
//! The program is parsed, checked and run with no permissions at all, a step
//! budget, a call-depth cap, a wall clock and a cap on captured output. It
//! cannot read a file, write one, reach the network, read the environment or
//! persist state: `permissions` in the source is replaced, and `persist` is
//! cleared, before the runtime is built.

use crate::ast::Permissions;
use crate::runtime::Runtime;
use crate::analyze;

pub struct SandboxResult {
    pub ok: bool,
    pub output: String,
    pub error: String,
}

/// Largest source accepted, in bytes.
pub const MAX_SOURCE: usize = 16 * 1024;

/// Run `source` in the sandbox. `budget_ms` is wall clock, `fuel` is the step
/// budget, `max_output` caps the captured `print` output.
pub fn run(source: &str, fuel: u64, budget_ms: u64, max_output: usize) -> SandboxResult {
    // A dedicated thread with a big stack: the interpreter recurses, and a
    // deep program must not be able to exhaust the server's worker stack.
    let owned = source.to_string();
    let spawned = std::thread::Builder::new()
        .name("midad-sandbox".to_string())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || run_inner(&owned, fuel, budget_ms, max_output));
    match spawned {
        Ok(h) => match h.join() {
            Ok(r) => r,
            Err(_) => SandboxResult {
                ok: false,
                output: String::new(),
                error: "the program crashed the sandbox".to_string(),
            },
        },
        Err(_) => SandboxResult { ok: false, output: String::new(), error: "could not start the sandbox".to_string() },
    }
}

fn run_inner(source: &str, fuel: u64, budget_ms: u64, max_output: usize) -> SandboxResult {
    let fail = |msg: &str| SandboxResult { ok: false, output: String::new(), error: msg.to_string() };
    if source.len() > MAX_SOURCE {
        return fail("source is too long");
    }
    // A snippet without a header still runs here: the playground supplies the
    // version line it would otherwise need.
    let owned;
    let source = if source.trim_start().starts_with("---") {
        source
    } else {
        owned = format!("---\nmidad: \"0.1\"\nmodule: playground\n---\n{source}");
        owned.as_str()
    };
    let (prog, diags) = analyze(source);
    if !diags.is_empty() {
        let mut err = String::new();
        for d in diags.iter().take(6) {
            if !err.is_empty() {
                err.push('\n');
            }
            err.push_str(d.code);
            err.push_str(": ");
            err.push_str(&d.message);
        }
        return SandboxResult { ok: false, output: String::new(), error: err };
    }
    let Some(mut prog) = prog else {
        return fail("cannot parse this program");
    };
    // The sandbox ignores whatever the source asked for.
    prog.front.permissions = Permissions::default();
    prog.front.persist = None;
    let mut rt = match Runtime::new(&prog) {
        Ok(r) => r,
        Err(e) => return fail(&e.message),
    };
    rt.fuel = fuel;
    rt.max_depth = 128;
    rt.capture = Some(String::new());
    rt.deadline = Some(std::time::Instant::now() + std::time::Duration::from_millis(budget_ms));
    let outcome = rt.run_main();
    let mut out = rt.capture.unwrap_or_default();
    if out.len() > max_output {
        let mut cut = max_output;
        while !out.is_char_boundary(cut) && cut > 0 {
            cut -= 1;
        }
        out.truncate(cut);
        out.push_str("\n... output truncated");
    }
    match outcome {
        Ok(()) => SandboxResult { ok: true, output: out, error: String::new() },
        Err(e) => SandboxResult { ok: false, output: out, error: e.message },
    }
}
