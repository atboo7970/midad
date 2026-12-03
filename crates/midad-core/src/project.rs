//! Multi-file programs: `imports:` in the frontmatter.
//!
//! One `.md` file is a program, and a file may name other files it imports.
//! Every file is copied into one buffer and parsed with the same parser, so
//! each span still points at the file it came from and the checker, the
//! interpreter and both native backends only ever see one merged program.
//! Nothing downstream of this module knows that imports exist.
//!
//! What an import contributes: declarations (functions, state, types, native
//! bridges, ai intents, html templates). What it never contributes: its
//! `exec`, its routes and its commands, so importing a library cannot run code
//! or serve a route on its own. Permissions do not flow either: the importing
//! program's frontmatter is the only grant, and an imported function that
//! reads a file is legal only where the program that imports it granted that
//! path. Without that rule a library could escalate the program that uses it,
//! which is the one property this language exists to keep.

use crate::ast::{FrontmatterConfig, Program};
use crate::diag::Diagnostic;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One source file inside [`Sources::buf`].
pub struct FileEntry {
    /// The path as it was written or resolved, for messages.
    pub path: PathBuf,
    /// Byte range of this file in [`Sources::buf`].
    pub start: usize,
    pub end: usize,
}

/// A program's source files, concatenated. `files[entry]` is the file the user
/// named; every other file was reached through its `imports:`.
pub struct Sources {
    pub buf: String,
    pub files: Vec<FileEntry>,
    pub entry: usize,
}

impl Sources {
    /// Wrap a single file that was already read (an embedded program, or a
    /// string in a test).
    pub fn from_single(path: &Path, text: &str) -> Sources {
        let mut buf = String::with_capacity(text.len() + 1);
        buf.push_str(text);
        if !buf.ends_with('\n') {
            buf.push('\n');
        }
        let end = buf.len();
        Sources { buf, files: vec![FileEntry { path: path.to_path_buf(), start: 0, end }], entry: 0 }
    }

    /// The file that contains byte offset `off`.
    pub fn locate(&self, off: usize) -> usize {
        let mut found = self.entry.min(self.files.len().saturating_sub(1));
        for (i, f) in self.files.iter().enumerate() {
            if off >= f.start && off < f.end {
                return i;
            }
            if off >= f.end {
                found = i;
            }
        }
        found
    }

    pub fn text(&self, i: usize) -> &str {
        match self.files.get(i) {
            Some(f) => self.buf.get(f.start..f.end).unwrap_or(""),
            None => "",
        }
    }

    pub fn entry_path(&self) -> &Path {
        self.files.get(self.entry).map(|f| f.path.as_path()).unwrap_or(Path::new("<none>"))
    }

    /// Rewrite a diagnostic that carries an offset in the shared buffer into
    /// one that carries an offset in its own file, plus that file's index.
    pub fn localize(&self, d: &Diagnostic) -> (usize, Diagnostic) {
        let i = self.locate(d.start);
        let mut local = d.clone();
        if let Some(f) = self.files.get(i) {
            local.start = d.start.saturating_sub(f.start);
        }
        (i, local)
    }
}

/// Read the frontmatter of one file without parsing its blocks. Used while
/// resolving the import graph, before the buffer exists.
fn frontmatter_of(src: &str) -> Option<FrontmatterConfig> {
    let mut lines = src.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end() != "---" {
        return None;
    }
    let mut fm = String::new();
    for l in lines {
        if l.trim_end() == "---" {
            return serde_yaml::from_str(&fm).ok();
        }
        fm.push_str(l);
    }
    None
}

struct Loader {
    buf: String,
    files: Vec<FileEntry>,
    seen: BTreeMap<PathBuf, usize>,
    stack: Vec<PathBuf>,
    diags: Vec<Diagnostic>,
    entry: usize,
}

impl Loader {
    /// Load `path` and, depth first, everything it imports. `importer` is the
    /// index of the file that named it, so an error points there.
    fn visit(&mut self, path: &Path, importer: Option<usize>) -> Option<usize> {
        let at = importer.map(|i| self.files[i].start).unwrap_or(0);
        let canon = match std::fs::canonicalize(path) {
            Ok(c) => c,
            Err(e) => {
                let msg = match importer {
                    Some(i) => format!("cannot import `{}` from `{}`: {e}", path.display(), self.files[i].path.display()),
                    None => format!("cannot read `{}`: {e}", path.display()),
                };
                self.diags.push(Diagnostic::new("E0311", msg, at, 1));
                return None;
            }
        };
        if let Some(pos) = self.stack.iter().position(|p| *p == canon) {
            let mut chain: Vec<String> = self.stack[pos..].iter().map(|p| short(p)).collect();
            chain.push(short(&canon));
            self.diags.push(
                Diagnostic::new("E0310", format!("import cycle: {}", chain.join(" -> ")), at, 1)
                    .help("a file cannot import itself, directly or through another file"),
            );
            return None;
        }
        if let Some(i) = self.seen.get(&canon) {
            return Some(*i);
        }
        let text = match std::fs::read_to_string(&canon) {
            Ok(t) => t,
            Err(e) => {
                self.diags.push(Diagnostic::new("E0311", format!("cannot read `{}`: {e}", path.display()), at, 1));
                return None;
            }
        };
        let start = self.buf.len();
        self.buf.push_str(&text);
        if !self.buf.ends_with('\n') {
            self.buf.push('\n');
        }
        let end = self.buf.len();
        self.files.push(FileEntry { path: path.to_path_buf(), start, end });
        let idx = self.files.len() - 1;
        self.seen.insert(canon.clone(), idx);
        if importer.is_none() {
            self.entry = idx;
        }
        let imports = match frontmatter_of(&text) {
            Some(f) => f.imports,
            None => {
                if importer.is_some() {
                    self.diags.push(
                        Diagnostic::new(
                            "E0314",
                            format!("`{}` is imported but is not a midad program", path.display()),
                            start,
                            1,
                        )
                        .help("an imported file needs the same YAML frontmatter as any other program: `---`, `midad: \"0.1\"`, `module: name`, `---`"),
                    );
                }
                Vec::new()
            }
        };
        self.stack.push(canon);
        for imp in &imports {
            if !imp.ends_with(".md") {
                self.diags.push(Diagnostic::new("E0313", format!("import `{imp}` must name a `.md` file"), start, 1));
                continue;
            }
            let child = match path.parent() {
                Some(p) if !p.as_os_str().is_empty() => p.join(imp),
                _ => PathBuf::from(imp),
            };
            self.visit(&child, Some(idx));
        }
        self.stack.pop();
        Some(idx)
    }
}

fn short(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

/// Resolve the import graph of `entry`. Returns the sources and any import
/// errors; when errors are present the program is not run.
pub fn load(entry: &Path) -> (Sources, Vec<Diagnostic>) {
    let mut l = Loader {
        buf: String::new(),
        files: Vec::new(),
        seen: BTreeMap::new(),
        stack: Vec::new(),
        diags: Vec::new(),
        entry: 0,
    };
    l.visit(entry, None);
    (Sources { buf: l.buf, files: l.files, entry: l.entry }, l.diags)
}

/// Parse every file, merge the declarations into the entry program, and check
/// the result. Spans stay absolute in the shared buffer.
pub fn analyze(sources: &Sources) -> (Option<Program<'_>>, Vec<Diagnostic>) {
    let mut diags = Vec::new();
    let mut entry_prog: Option<Program<'_>> = None;
    let mut imported: Vec<Program<'_>> = Vec::new();
    for (i, f) in sources.files.iter().enumerate() {
        match crate::parse::parse_at(&sources.buf, f.start, f.end) {
            Err(d) => diags.push(d),
            Ok((prog, ds)) => {
                diags.extend(ds);
                if i == sources.entry {
                    entry_prog = Some(prog);
                } else {
                    imported.push(prog);
                }
            }
        }
    }
    let Some(mut prog) = entry_prog else {
        return (None, diags);
    };
    for p in imported {
        merge_into(&mut prog, p, &mut diags);
    }
    diags.extend(crate::check::check(&prog));
    (Some(prog), diags)
}

/// Add the declarations of an imported file to the entry program. Everything
/// that runs or serves is skipped on purpose.
fn merge_into<'a>(into: &mut Program<'a>, from: Program<'a>, diags: &mut Vec<Diagnostic>) {
    fn dup<T>(
        name: &str,
        kind: &str,
        span: crate::ast::Span,
        existing: &[T],
        key: impl Fn(&T) -> &str,
        diags: &mut Vec<Diagnostic>,
    ) {
        if existing.iter().any(|e| key(e) == name) {
            diags.push(
                Diagnostic::new("E0312", format!("duplicate {kind} `{name}`: it is declared in more than one file"), span.start, span.len)
                    .help("declarations from imported files share one namespace with the importing program"),
            );
        }
    }
    for s in from.states {
        dup(s.name, "state", s.span, &into.states, |x| x.name, diags);
        into.states.push(s);
    }
    for t in from.type_decls {
        dup(t.name, "type", t.span, &into.type_decls, |x| x.name, diags);
        into.type_decls.push(t);
    }
    for f in from.functions {
        dup(f.name, "function", f.span, &into.functions, |x| x.name, diags);
        into.functions.push(f);
    }
    for n in from.natives {
        dup(n.name, "native bridge", n.span, &into.natives, |x| x.name, diags);
        into.natives.push(n);
    }
    for it in from.intents {
        dup(it.name, "ai intent", it.span, &into.intents, |x| x.name, diags);
        into.intents.push(it);
    }
    for h in from.html {
        dup(h.name, "html template", h.span, &into.html, |x| x.name, diags);
        into.html.push(h);
    }
    // `from.exec`, `from.routes` and `from.commands` are dropped: importing a
    // library must not run code or serve a route. Dropping them silently would
    // be the worst outcome, a file that looks like it runs and does not, so
    // each one is reported.
    if !from.exec.is_empty() {
        diags.push(
            Diagnostic::new("E0315", "this file is imported, so its `exec` block will not run", from.front_span.start, from.front_span.len)
                .help("an import adds declarations only: move the `exec` block to the program that runs, or make this file the entry point"),
        );
    }
    if let Some(r) = from.routes.first() {
        diags.push(
            Diagnostic::new("E0316", "this file is imported, so its routes will not be served", r.span.start, r.span.len)
                .help("an import adds declarations only: move the route to the program that serves it"),
        );
    }
    if let Some(c) = from.commands.first() {
        diags.push(
            Diagnostic::new("E0317", "this file is imported, so its commands will not exist", c.span.start, c.span.len)
                .help("an import adds declarations only: move the command to the program that runs"),
        );
    }
}

/// Structural advice, printed and never fatal. These are the things a reader
/// would call a mistake in a project's shape rather than a bug in a program:
/// a module whose name does not match its file, and an import that reaches
/// outside the project directory.
pub fn lint(sources: &Sources, root: &Path) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    for (i, f) in sources.files.iter().enumerate() {
        let text = sources.text(i);
        let Some(front) = frontmatter_of(text) else { continue };
        // Only imported files: the entry file's module name is the program's
        // name and may legitimately differ from its file name (`main.md` for
        // module `ledger`). For a library, the module name is how a reader
        // finds the file, so it has to match.
        if i != sources.entry {
            if let Some(stem) = f.path.file_stem().and_then(|s| s.to_str()) {
                let want = stem.replace(['-', '.'], "_");
                if front.module != want {
                out.push(
                    Diagnostic::warn("W004", format!("module `{}` does not match the file name `{stem}`", front.module), f.start, 1)
                        .help(format!("name the module `{want}` so a reader can find a file by its module name")),
                    );
                }
            }
        }
        for imp in &front.imports {
            let joined = match f.path.parent() {
                Some(dir) if !dir.as_os_str().is_empty() => dir.join(imp),
                _ => PathBuf::from(imp),
            };
            let resolved = std::fs::canonicalize(&joined).unwrap_or(joined);
            if !resolved.starts_with(&root) {
                out.push(
                    Diagnostic::warn("W002", format!("import `{imp}` reaches outside the project directory"), f.start, 1)
                        .help("keep a project's files inside its own directory; an import that climbs out is a dependency that will not travel with the project"),
                );
            }
        }
    }
    out
}
