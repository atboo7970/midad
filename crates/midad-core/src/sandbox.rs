//! Sandboxed evaluation, for the playground on the website.
//!
//! The program is parsed, checked and run with no permissions at all, a step
//! budget, a call-depth cap, a wall clock and a cap on captured output. It
//! cannot read a file, write one, reach the network, read the environment or
//! persist state: `permissions` in the source is replaced, and `persist` is
//! cleared, before the runtime is built.

use crate::ast::Permissions;
use crate::diag::Diagnostic;
use crate::runtime::Runtime;
use crate::analyze;

pub struct SandboxResult {
    pub ok: bool,
    pub output: String,
    pub error: String,
    /// Every diagnostic the checker produced, placed in the source the caller
    /// passed: the header this module adds for a bare snippet is not counted, so
    /// a line here is a line of what the caller sent.
    pub diagnostics: Vec<Placement>,
}

/// One diagnostic, placed for a reader that has to point at a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placement {
    pub code: String,
    pub message: String,
    pub line: usize,
    pub column: usize,
    pub warning: bool,
    pub help: String,
}

/// The lines this module prepends to a snippet with no frontmatter.
const HEADER_LINES: usize = 4;

/// Largest source accepted, in bytes.
pub const MAX_SOURCE: usize = 16 * 1024;

/// Run `source` in the sandbox. `budget_ms` is wall clock, `fuel` is the step
/// budget, `max_output` caps the captured `print` output.
pub fn run(source: &str, fuel: u64, budget_ms: u64, max_output: usize) -> SandboxResult {
    // A dedicated thread with a big stack: the interpreter recurses, and a
    // deep program must not be able to exhaust the server's worker stack. A
    // browser build has one thread and no stack to size, so it runs in place
    // and the depth cap is what keeps it inside the stack the page gave it.
    #[cfg(not(target_arch = "wasm32"))]
    {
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
                    diagnostics: Vec::new(),
                },
            },
            Err(_) => SandboxResult {
                ok: false,
                output: String::new(),
                error: "could not start the sandbox".to_string(),
                diagnostics: Vec::new(),
            },
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        run_inner(source, fuel, budget_ms, max_output)
    }
}

fn run_inner(source: &str, fuel: u64, budget_ms: u64, max_output: usize) -> SandboxResult {
    let fail = |msg: &str| SandboxResult {
        ok: false,
        output: String::new(),
        error: msg.to_string(),
        diagnostics: Vec::new(),
    };
    if source.len() > MAX_SOURCE {
        return fail("source is too long");
    }
    // A snippet without a header still runs here: the playground supplies the
    // version line it would otherwise need. The four lines it adds are not the
    // caller's, so a diagnostic is placed back where the caller wrote it.
    let wrapped;
    let (source, header_lines) = if source.trim_start().starts_with("---") {
        (source, 0)
    } else {
        wrapped = format!("---\nmidad: \"0.1\"\nmodule: playground\n---\n{source}");
        (wrapped.as_str(), HEADER_LINES)
    };
    let (prog, diags) = analyze(source);
    let placements = place(&diags, source, header_lines);
    // A warning is advice, not a refusal: `midad run` prints it and runs the
    // program, so the sandbox does too. Only an error stops it.
    let errors = diags.iter().filter(|d| !d.is_warning()).count();
    if errors > 0 {
        let mut err = String::new();
        for d in diags.iter().filter(|d| !d.is_warning()).take(6) {
            if !err.is_empty() {
                err.push('\n');
            }
            err.push_str(d.code);
            err.push_str(": ");
            err.push_str(&d.message);
        }
        return SandboxResult { ok: false, output: String::new(), error: err, diagnostics: placements };
    }
    let Some(mut prog) = prog else {
        return SandboxResult { ok: false, output: String::new(), error: "cannot parse this program".to_string(), diagnostics: placements };
    };
    // This sandbox runs one file. A program that imports another would run with
    // the import silently missing, which is a wrong answer that looks like a
    // right one, so it stops here and says what happened instead.
    if !prog.front.imports.is_empty() {
        return SandboxResult {
            ok: false,
            output: String::new(),
            error: "this sandbox runs a single file: `imports:` are not followed".to_string(),
            diagnostics: placements,
        };
    }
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
    rt.deadline = Some(crate::clock::Instant::now() + std::time::Duration::from_millis(budget_ms));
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
        Ok(()) => SandboxResult { ok: true, output: out, error: String::new(), diagnostics: placements },
        Err(e) => SandboxResult { ok: false, output: out, error: e.message, diagnostics: placements },
    }
}

/// Place every diagnostic in the caller's source, one line and column each.
fn place(diags: &[Diagnostic], source: &str, header_lines: usize) -> Vec<Placement> {
    diags
        .iter()
        .map(|d| {
            let (line, column) = d.line_col(source);
            Placement {
                code: d.code.to_string(),
                message: d.message.clone(),
                line: line.saturating_sub(header_lines).max(1),
                column,
                warning: d.is_warning(),
                help: d.help.clone().unwrap_or_default(),
            }
        })
        .collect()
}
