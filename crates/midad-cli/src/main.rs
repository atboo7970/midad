mod serve;

use midad_core::runtime::Runtime;
use midad_core::Diagnostic;
use miette::{Diagnostic as MDiag, LabeledSpan, NamedSource, Report, SourceCode};
use std::process::ExitCode;

const MAGIC: &[u8; 8] = b"MDXPACK1";

#[derive(Debug, thiserror::Error)]
#[error("{code}: {message}")]
struct Rendered {
    code: &'static str,
    message: String,
    label: String,
    help: Option<String>,
    span: miette::SourceSpan,
    src: NamedSource<String>,
}

impl MDiag for Rendered {
    fn source_code(&self) -> Option<&dyn SourceCode> {
        Some(&self.src)
    }
    fn labels(&self) -> Option<Box<dyn Iterator<Item = LabeledSpan> + '_>> {
        Some(Box::new(std::iter::once(LabeledSpan::new_with_span(Some(self.label.clone()), self.span))))
    }
    fn help<'a>(&'a self) -> Option<Box<dyn std::fmt::Display + 'a>> {
        self.help.as_ref().map(|h| Box::new(h) as Box<dyn std::fmt::Display>)
    }
}

fn report(path: &str, src: &str, d: &Diagnostic) {
    let (line, col) = d.line_col(src);
    eprintln!("{path}:{line}:{col}");
    let start = d.start.min(src.len());
    let r = Rendered {
        code: d.code,
        message: d.message.clone(),
        label: d.label.clone(),
        help: d.help.clone(),
        span: (start, d.len.min(src.len() - start)).into(),
        src: NamedSource::new(path, src.to_string()),
    };
    eprintln!("{:?}", Report::new(r));
}

const USAGE: &str = "usage:
  midad check <file.md>                 type-check, lint and audit permissions
  midad run   <file.md> [--listen ADDR] [command args...]
  midad build <file.md> [-o OUT]        bundle interpreter + source into one executable
  midad build <file.md> --native FN [-o OUT]   AOT-compile function FN to a native executable
  midad build <file.md> --native-all [-o OUT] [--backend auto|c|cranelift]
                                      AOT-compile the whole program (exec + functions);
                                      auto uses C when available, else Cranelift
  midad fmt   <file.md> [--check|--stdout]
  midad ast   <file.md>                 dump the AST";

/// Returns the embedded program source if this executable carries one.
fn embedded_source() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let bytes = std::fs::read(exe).ok()?;
    let n = bytes.len();
    if n < 16 || &bytes[n - 8..] != MAGIC {
        return None;
    }
    let len = u64::from_le_bytes(bytes[n - 16..n - 8].try_into().ok()?) as usize;
    let start = n.checked_sub(16 + len)?;
    String::from_utf8(bytes[start..n - 16].to_vec()).ok()
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // `--version` and `--help` before anything else: an install script checks
    // the version to prove the binary it copied runs.
    match args.first().map(String::as_str) {
        Some("--version" | "-V" | "version") => {
            println!("midad {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some("--help" | "-h" | "help") => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    if let Some(src) = embedded_source() {
        return run(src, "<embedded>", &args);
    }
    let (cmd, rest) = match args.split_first() {
        Some((c, r)) => (c.as_str(), r),
        None => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let path_idx = rest.iter().enumerate().position(|(i, a)| !a.starts_with('-') && (i == 0 || (rest[i - 1] != "-o" && rest[i - 1] != "--listen" && rest[i - 1] != "--backend")));
    let Some(path) = path_idx.and_then(|i| rest.get(i)) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return ExitCode::from(2);
        }
    };
    let flags_owned: Vec<String> = rest.iter().enumerate().filter(|(i, _)| Some(*i) != path_idx).map(|(_, a)| a.clone()).collect();
    let flags = &flags_owned[..];
    match cmd {
        "check" | "ast" => {
            let (prog, diags) = midad_core::analyze(&src);
            for d in &diags {
                report(path, &src, d);
            }
            if !diags.is_empty() {
                eprintln!("{} error(s)", diags.len());
                return ExitCode::FAILURE;
            }
            if cmd == "ast" {
                println!("{prog:#?}");
            } else {
                println!("{path}: ok");
            }
            ExitCode::SUCCESS
        }
        "fmt" => {
            let out = midad_core::fmt::format_source(&src);
            if flags.iter().any(|f| f == "--stdout") {
                print!("{out}");
            } else if flags.iter().any(|f| f == "--check") {
                if out != src {
                    eprintln!("{path}: would reformat");
                    return ExitCode::FAILURE;
                }
            } else if out != src {
                if let Err(e) = std::fs::write(path, out) {
                    eprintln!("cannot write {path}: {e}");
                    return ExitCode::from(2);
                }
                println!("{path}: formatted");
            }
            ExitCode::SUCCESS
        }
        "run" => run(src, path, flags),
        "build" => build(&src, path, flags),
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn build(src: &str, path: &str, flags: &[String]) -> ExitCode {
    let (prog, diags) = midad_core::analyze(src);
    if !diags.is_empty() {
        for d in &diags {
            report(path, src, d);
        }
        return ExitCode::FAILURE;
    }
    let out = flags.iter().position(|f| f == "-o").and_then(|i| flags.get(i + 1)).cloned().unwrap_or_else(|| path.trim_end_matches(".md").to_string());
    if flags.iter().any(|f| f == "--native-all") {
        let Some(prog) = prog else {
            eprintln!("parse failed");
            return ExitCode::FAILURE;
        };
        let backend = flags
            .iter()
            .position(|f| f == "--backend")
            .and_then(|i| flags.get(i + 1))
            .map(String::as_str)
            .unwrap_or("auto");
        match backend {
            "c" => {
                return match midad_native::c_backend::build_program_c(&prog, &out) {
                    Ok(()) => {
                        println!("built {out} (native executable via C, whole program)");
                        ExitCode::SUCCESS
                    }
                    Err(e) => {
                        eprintln!("c backend failed: {e}");
                        ExitCode::FAILURE
                    }
                };
            }
            "cranelift" | "clif" => {}
            "auto" => {
                // The C path is the measured-faster one, so it is the default
                // when a C compiler is available. A construct it does not cover
                // falls back to the Cranelift path, and the build says so.
                match midad_native::c_backend::build_program_c(&prog, &out) {
                    Ok(()) => {
                        println!("built {out} (native executable via C, whole program)");
                        return ExitCode::SUCCESS;
                    }
                    Err(midad_native::NativeError::Unsupported(why)) => {
                        println!("c backend cannot build this program ({why}); using the Cranelift backend");
                    }
                    Err(e) => {
                        eprintln!("c backend failed: {e}");
                        return ExitCode::FAILURE;
                    }
                }
            }
            other => {
                eprintln!("unknown --backend {other}: use auto, c or cranelift");
                return ExitCode::from(2);
            }
        }
        return match midad_native::build_program_executable(&prog, &out) {
            Ok(()) => {
                println!("built {out} (native executable, whole program)");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("native build failed: {e}");
                ExitCode::FAILURE
            }
        };
    }
    if let Some(npos) = flags.iter().position(|f| f == "--native") {
        let Some(entry) = flags.get(npos + 1) else {
            eprintln!("--native needs a function name");
            return ExitCode::from(2);
        };
        let Some(prog) = prog else {
            eprintln!("parse failed");
            return ExitCode::FAILURE;
        };
        return match midad_native::build_executable(&prog, entry, &out) {
            Ok(()) => {
                println!("built {out} (native executable)");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("native build failed: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let go = || -> std::io::Result<()> {
        let exe = std::env::current_exe()?;
        let mut bytes = std::fs::read(exe)?;
        bytes.extend_from_slice(src.as_bytes());
        bytes.extend_from_slice(&(src.len() as u64).to_le_bytes());
        bytes.extend_from_slice(MAGIC);
        std::fs::write(&out, bytes)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    };
    match go() {
        Ok(()) => {
            println!("built {out} (interpreter + source bundle; not a native compile)");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("build failed: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(src: String, path: &str, flags: &[String]) -> ExitCode {
    // The program lives for the whole process; leaking gives it a 'static
    // lifetime so the HTTP server can share it across threads.
    let src: &'static str = Box::leak(src.into_boxed_str());
    let (prog, diags) = midad_core::analyze(src);
    for d in &diags {
        report(path, src, d);
    }
    let prog = match (prog, diags.is_empty()) {
        (Some(p), true) => Box::leak(Box::new(p)),
        _ => {
            eprintln!("{} error(s); not running", diags.len());
            return ExitCode::FAILURE;
        }
    };
    let mut listen_override: Option<String> = None;
    let mut positional: Vec<String> = vec![];
    let mut i = 0;
    while i < flags.len() {
        if flags[i] == "--listen" {
            listen_override = flags.get(i + 1).cloned();
            i += 2;
        } else {
            positional.push(flags[i].clone());
            i += 1;
        }
    }
    let rt_err = |e: midad_core::runtime::RuntimeError| {
        report(path, src, &Diagnostic::new("R0001", e.message, e.span.start, e.span.len));
        ExitCode::FAILURE
    };
    let mut rt = match Runtime::new(prog) {
        Ok(r) => r,
        Err(e) => return rt_err(e),
    };
    if let Some(cmd) = positional.first() {
        if prog.commands.iter().any(|c| c.name == cmd) {
            return match rt.run_command(cmd, positional[1..].to_vec()) {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => rt_err(e),
            };
        }
        eprintln!("unknown command `{cmd}`");
        return ExitCode::from(2);
    }
    if let Err(e) = rt.run_main() {
        return rt_err(e);
    }
    if prog.routes.is_empty() {
        return ExitCode::SUCCESS;
    }
    let granted = &prog.front.permissions.listen;
    let addr = match listen_override {
        Some(a) if midad_core::check::has_perm(granted, &a) => a,
        Some(a) => {
            eprintln!("--listen {a} is not granted by `permissions.listen` in the frontmatter");
            return ExitCode::FAILURE;
        }
        None => granted.iter().find(|g| *g != "*").cloned().unwrap_or_else(|| "127.0.0.1:8080".to_string()),
    };
    match serve::serve(rt, &addr, prog.front.static_dir.as_deref()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
