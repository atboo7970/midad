//! Block splitting (pulldown-cmark, used only to find fenced code blocks and
//! ignore prose) and construction of the AST. Everything inside an
//! executable block is parsed by our own code.
//!
//! Surface syntax (v0.1) is TypeScript-like: `let`/`const`, `function`
//! declarations, braces for blocks, `;` statement terminators, `//` comments.
//! One statement per line; the formatter keeps it that way.
use crate::ast::*;
use crate::diag::Diagnostic;
use crate::expr::parse_expr;
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

/// A parsed signature: name, parameters and return type.
type Sig<'a> = (&'a str, Vec<(&'a str, Type)>, Type);

type Line<'a> = (usize, &'a str); // (absolute byte offset of trimmed text, trimmed text)

fn lines_of(src: &str, start: usize, end: usize) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut off = start;
    for raw in src[start..end].split_inclusive('\n') {
        let t = raw.trim_end_matches(['\n', '\r']);
        let lead = t.len() - t.trim_start().len();
        let tt = t.trim();
        if !tt.is_empty() {
            out.push((off + lead, tt));
        }
        off += raw.len();
    }
    out
}

fn err(code: &'static str, msg: impl Into<String>, start: usize, len: usize) -> Diagnostic {
    Diagnostic::new(code, msg, start, len)
}

fn is_ident(s: &str) -> bool {
    let mut c = s.chars();
    matches!(c.next(), Some(ch) if ch.is_ascii_alphabetic() || ch == '_')
        && c.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Strip a trailing `//` comment, respecting string literals.
fn strip_comment(l: &str) -> &str {
    let b = l.as_bytes();
    let mut i = 0;
    let mut in_str = false;
    while i < b.len() {
        match b[i] {
            b'"' if !in_str => in_str = true,
            b'"' => in_str = false,
            b'\\' if in_str && i + 1 < b.len() => i += 1,
            b'/' if !in_str && i + 1 < b.len() && b[i + 1] == b'/' => return l[..i].trim_end(),
            _ => {}
        }
        i += 1;
    }
    l
}

/// Does this line open a statement block? `if (x) {`, `while (x) {`,
/// `for x in xs {`, `else {`, `} else {`, `function f(...) ... {`. The brace at
/// the end of one of these is structure, not a bracket: the block parser
/// tracks it, so bracket counting has to ignore it or every `if` would look
/// like an unclosed `{`.
pub fn block_opener(t: &str) -> bool {
    let t = t.trim_start();
    if t.starts_with('}') {
        return true;
    }
    ["if", "while", "for", "par", "else", "function"].iter().any(|kw| {
        t.strip_prefix(kw)
            .is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
    })
}

/// Net change in open brackets across one line of code. Brackets inside string
/// literals and after `//` do not count, and neither does the brace that opens a
/// statement block (see [`block_opener`]).
pub fn bracket_delta(line: &str) -> i32 {
    let mut t = strip_comment(line).trim();
    if block_opener(t) {
        if let Some(rest) = t.strip_suffix('{') {
            t = rest.trim_end();
        }
    }
    let b = t.as_bytes();
    let mut d = 0;
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' if !in_str => in_str = true,
            b'"' => in_str = false,
            b'\\' if in_str && i + 1 < b.len() => i += 1,
            b'(' | b'[' | b'{' if !in_str => d += 1,
            b')' | b']' | b'}' if !in_str => d -= 1,
            _ => {}
        }
        i += 1;
    }
    d
}

/// Does the line end inside a string literal? A line like `print("abc)` must not
/// be joined with the line after it: the expression parser has to see the
/// unterminated string and say so, rather than reading the rest of the file as
/// string text.
fn open_string(line: &str) -> bool {
    let b = line.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' if !in_str => in_str = true,
            b'"' => in_str = false,
            b'\\' if in_str && i + 1 < b.len() => i += 1,
            _ => {}
        }
        i += 1;
    }
    in_str
}

/// Byte index of the `}` that closes the `{` at `open`, skipping string
/// literals. `None` when the line ends first, which is how a block written on
/// one line is told apart from one written across lines.
pub fn matching_brace(t: &str, open: usize) -> Option<usize> {
    let b = t.as_bytes();
    let mut d = 0i32;
    let mut in_str = false;
    let mut i = open;
    while i < b.len() {
        match b[i] {
            b'"' if !in_str => in_str = true,
            b'"' => in_str = false,
            b'\\' if in_str && i + 1 < b.len() => i += 1,
            b'{' if !in_str => d += 1,
            b'}' if !in_str => {
                d -= 1;
                if d == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// The first bracket left open in `text`, with its byte index and the character
/// that would close it. Used to say which bracket is unclosed instead of
/// "unexpected end of expression".
fn unclosed_bracket(text: &str) -> Option<(usize, char, char)> {
    let b = text.as_bytes();
    let mut stack: Vec<(usize, char, char)> = Vec::new();
    let mut in_str = false;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'"' if !in_str => in_str = true,
            b'"' => in_str = false,
            b'\\' if in_str && i + 1 < b.len() => i += 1,
            b'(' if !in_str => stack.push((i, '(', ')')),
            b'[' if !in_str => stack.push((i, '[', ']')),
            b'{' if !in_str => stack.push((i, '{', '}')),
            b')' | b']' | b'}' if !in_str => {
                stack.pop();
            }
            _ => {}
        }
        i += 1;
    }
    stack.first().copied()
}

/// Parse a type name. `Result<T, E>` and `Option<T>` keep their meaning as the
/// flat `result` and `option` types; the payload types are accepted and not
/// tracked, which is what "flat" means here. They used to become `any`, which
/// silently turned off the `?` check inside a function that declared one.
fn parse_ty(s: &str, o: usize, diags: &mut Vec<Diagnostic>) -> Option<Type> {
    let t = s.trim();
    if t.ends_with('>') {
        if t.starts_with("Result<") {
            return Some(Type::Res);
        }
        if t.starts_with("Option<") {
            return Some(Type::Opt);
        }
    }
    match Type::parse(t) {
        Some(ty) => Some(ty),
        None => {
            diags.push(err("E0121", format!("unknown type `{t}`"), o, t.len().max(1)).help("types: number, float, string, boolean, list, map, any"));
            None
        }
    }
}

/// Returns Err only when the file is not a midad program at all, or the
/// frontmatter is invalid. Block-level problems are returned as diagnostics
/// next to a best-effort program.
pub fn parse(src: &str) -> Result<(Program<'_>, Vec<Diagnostic>), Diagnostic> {
    parse_at(src, 0, src.len())
}

/// Parse one file that lives at `src[start..end]`. Offsets in the returned
/// program and diagnostics are absolute in `src`, so several files can share
/// one buffer (a project with imports) and every span still points at the file
/// it came from.
pub fn parse_at(src: &str, start: usize, end: usize) -> Result<(Program<'_>, Vec<Diagnostic>), Diagnostic> {
    // --- frontmatter -------------------------------------------------
    let not_exec = || {
        err("E0001", "not an executable midad file: missing YAML frontmatter with a `midad:` version key", start, 1)
            .help("plain Markdown is never executed; start the file with `---`, `midad: \"0.1\"`, `module: name`, `---`. A file written before the rename may say `mdx: \"0.1\"` instead; that still works")
    };
    let first_nl = src[start..end].find('\n').map(|p| start + p).ok_or_else(not_exec)?;
    if src[start..first_nl].trim_end() != "---" {
        return Err(not_exec());
    }
    let fm_start = first_nl + 1;
    let mut fm_end = None;
    let mut off = fm_start;
    for raw in src[fm_start..end].split_inclusive('\n') {
        if raw.trim_end() == "---" {
            fm_end = Some((off, off + raw.len()));
            break;
        }
        off += raw.len();
    }
    let (fm_text_end, body_start) = fm_end.ok_or_else(|| err("E0002", "frontmatter is never closed with `---`", start, 3))?;
    let fm_text = &src[fm_start..fm_text_end];
    let value: serde_yaml::Value = serde_yaml::from_str(fm_text).map_err(|e| yaml_err(&e, src, fm_start))?;
    let mapping = value.as_mapping();
    let has_key = mapping.is_some_and(|m| m.contains_key("midad") || m.contains_key("mdx"));
    if !has_key {
        return Err(not_exec());
    }
    if mapping.is_some_and(|m| m.contains_key("midad") && m.contains_key("mdx")) {
        return Err(err(
            "E0006",
            "frontmatter has both `midad:` and `mdx:` version keys",
            start,
            3,
        )
        .help("keep one: `midad: \"0.1\"`. `mdx:` is only for files written before the rename"));
    }
    let front: FrontmatterConfig = serde_yaml::from_str(fm_text).map_err(|e| yaml_err(&e, src, fm_start))?;
    let front_span = Span { start, len: body_start.saturating_sub(start) };

    let mut diags = Vec::new();
    if front.version != "0.1" {
        diags.push(err("E0003", format!("unsupported language version `{}` (this parser supports \"0.1\")", front.version), start, 3));
    }
    if !is_ident(&front.module) {
        diags.push(err("E0004", format!("invalid module name `{}`", front.module), start, 3).help("use letters, digits and underscores, starting with a letter"));
    }

    let mut prog = Program {
        front,
        front_span,
        states: vec![],
        type_decls: vec![],
        functions: vec![],
        natives: vec![],
        intents: vec![],
        exec: vec![],
        failed: vec![],
        exec_seen: false,
        before: vec![],
        routes: vec![],
        commands: vec![],
        html: vec![],
    };

    // --- block splitting ---------------------------------------------
    let body = &src[body_start..end];
    let parser = Parser::new_ext(body, Options::empty()).into_offset_iter();
    let mut pending: Option<(String, usize)> = None; // (info, abs range start)
    for (ev, range) in parser {
        match ev {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) => {
                pending = Some((info.trim().to_string(), body_start + range.start));
            }
            Event::End(pulldown_cmark::TagEnd::CodeBlock) => {
                if let Some((info, abs_start)) = pending.take() {
                    let abs_end = body_start + range.end;
                    handle_block(src, &info, abs_start, abs_end, &mut prog, &mut diags);
                }
            }
            _ => {}
        }
    }
    Ok((prog, diags))
}

fn yaml_err(e: &serde_yaml::Error, src: &str, fm_start: usize) -> Diagnostic {
    let line0 = e.location().map(|l| l.line()).unwrap_or(1).saturating_sub(1);
    let mut off = fm_start;
    for (i, raw) in src[fm_start..].split_inclusive('\n').enumerate() {
        if i == line0 {
            return err("E0005", format!("invalid frontmatter: {e}"), off, raw.trim_end().len());
        }
        off += raw.len();
    }
    err("E0005", format!("invalid frontmatter: {e}"), fm_start, 1)
}

fn handle_block<'a>(src: &'a str, info: &str, start: usize, end: usize, prog: &mut Program<'a>, diags: &mut Vec<Diagnostic>) {
    let mut failed = Vec::new();
    handle_block_inner(src, info, start, end, prog, diags, &mut failed);
    prog.failed.extend(failed);
}

fn handle_block_inner<'a>(src: &'a str, info: &str, start: usize, end: usize, prog: &mut Program<'a>, diags: &mut Vec<Diagnostic>, failed: &mut Vec<&'a str>) {
    let _ = info;
    let fence_line = src[start..end].lines().next().unwrap_or("");
    let kind: &'a str = fence_line.trim_start().trim_start_matches(['`', '~']).split_whitespace().next().unwrap_or("");
    let known = kind == "state" || kind == "exec" || kind == "fn" || kind == "types" || kind == "ai:intent" || kind == "before" || kind.starts_with("native:") || kind.starts_with("route:") || kind.starts_with("command:") || kind.starts_with("html:");
    if !known {
        return; // ordinary code block: documentation only
    }
    // content = after the fence line, before the closing fence line
    let block = &src[start..end];
    let first_nl = match block.find('\n') {
        Some(p) => p + 1,
        None => return,
    };
    let mut content_end = end;
    let last_line_start = block.trim_end_matches(['\n', '\r']).rfind('\n').map(|p| p + 1).unwrap_or(0);
    let last = block[last_line_start..].trim();
    if last_line_start >= first_nl && (last.starts_with("```") || last.starts_with("~~~")) {
        content_end = start + last_line_start;
    }
    let content_start = start + first_nl;
    if content_start > content_end {
        return;
    }
    let lines = lines_of(src, content_start, content_end);
    let span = Span { start, len: first_nl.saturating_sub(1).max(1) };

    if kind == "state" {
        for (o, l) in &lines {
            let l = strip_comment(l);
            if l.is_empty() {
                continue;
            }
            match parse_state(l, *o) {
                Ok(s) => prog.states.push(s),
                Err(d) => diags.push(d),
            }
        }
    } else if kind == "types" {
        let mut bp = BP { lines: &lines, src, cur: 0, diags, for_seq: 0, failed };
        bp.type_decls(prog);
    } else if kind == "fn" {
        let mut bp = BP { lines: &lines, src, cur: 0, diags, for_seq: 0, failed };
        bp.functions(prog);
    } else if kind == "exec" {
        prog.exec_seen = true;
        let mut bp = BP { lines: &lines, src, cur: 0, diags, for_seq: 0, failed };
        prog.exec.extend(bp.stmts());
    } else if kind == "before" {
        let mut bp = BP { lines: &lines, src, cur: 0, diags, for_seq: 0, failed };
        let body = bp.stmts();
        prog.before.push(BeforeBlock { body, span });
    } else if let Some(method) = kind.strip_prefix("route:") {
        let path: &'a str = fence_line.trim_start().trim_start_matches(['`', '~']).split_whitespace().nth(1).unwrap_or("");
        if !["GET", "POST", "PUT", "PATCH", "DELETE"].contains(&method) {
            diags.push(err("E0170", format!("unknown HTTP method `{method}`"), start, first_nl));
            return;
        }
        if !path.starts_with('/') {
            diags.push(err("E0171", "route path must start with `/`, e.g. ```route:GET /items/:id", start, first_nl));
            return;
        }
        // An optional third token names the function that answers this route,
        // so a library's handler can be mounted from the file that serves it.
        let words: Vec<&str> = fence_line.trim_start().trim_start_matches(['`', '~']).split_whitespace().collect();
        let handler = match words.len() {
            2 => None,
            3 => {
                let h = words[2];
                if !h.split('.').all(is_ident) {
                    diags.push(err("E0172", format!("invalid route handler `{h}`"), start, first_nl));
                    return;
                }
                Some(h)
            }
            _ => {
                diags.push(err("E0172", "a route takes a method, a path, and at most a handler name", start, first_nl));
                return;
            }
        };
        let mut bp = BP { lines: &lines, src, cur: 0, diags, for_seq: 0, failed };
        let body = bp.stmts();
        prog.routes.push(RouteBlock { method, path, handler, body, span });
    } else if let Some(name) = kind.strip_prefix("command:") {
        if !is_ident(name) {
            diags.push(err("E0110", format!("invalid command name `{name}`"), start, first_nl));
            return;
        }
        let mut bp = BP { lines: &lines, src, cur: 0, diags, for_seq: 0, failed };
        let body = bp.stmts();
        prog.commands.push(CommandBlock { name, body, span });
    } else if let Some(name) = kind.strip_prefix("html:") {
        // Indentation is the nesting, so the trimmed `lines_of` list is not
        // usable here: keep the leading whitespace and the byte offset.
        if !is_ident(name) {
            diags.push(err("E0110", format!("invalid html template name `{name}`"), start, first_nl));
            return;
        }
        if prog.html.iter().any(|t| t.name == name) {
            diags.push(err("E0252", format!("`html:{name}` is defined twice"), start, first_nl));
            return;
        }
        let mut tlines: Vec<crate::html::Line<'a>> = Vec::new();
        let mut off = content_start;
        for raw in src[content_start..content_end].split_inclusive('\n') {
            let body = raw.trim_end_matches(['\n', '\r']).trim_end();
            if !body.trim().is_empty() {
                let indent = body.len() - body.trim_start().len();
                tlines.push((&src[off + indent..off + body.len()], indent, off + indent));
            }
            off += raw.len();
        }
        if tlines.is_empty() {
            diags.push(err("E0251", format!("`html:{name}` block is empty"), start, first_nl));
            return;
        }
        match crate::html::compile(&tlines) {
            Ok(nodes) => prog.html.push(HtmlTemplate { name, nodes, span }),
            Err(m) => diags.push(err("E0253", format!("`html:{name}`: {m}"), start, first_nl)),
        }
    } else if let Some(name) = kind.strip_prefix("native:") {
        if !is_ident(name) {
            diags.push(err("E0110", format!("invalid native name `{name}`"), start, first_nl));
            return;
        }
        parse_native(name, &lines, span, prog, diags);
    } else {
        parse_intent(&lines, span, prog, diags);
    }
}

fn split_kv(l: &str) -> Option<(&str, &str, usize)> {
    let p = l.find(':')?;
    let key = l[..p].trim();
    let rest = &l[p + 1..];
    let lead = rest.len() - rest.trim_start().len();
    Some((key, rest.trim(), p + 1 + lead))
}

fn parse_state<'a>(l: &'a str, o: usize) -> Result<StateDeclaration<'a>, Diagnostic> {
    let l = l.strip_suffix(';').unwrap_or(l).trim_end();
    let (name, rest, rest_off) = split_kv(l).ok_or_else(|| err("E0120", "expected `name: type = value;`", o, l.len()))?;
    if !is_ident(name) {
        return Err(err("E0120", format!("invalid state name `{name}`"), o, name.len().max(1)));
    }
    let eq = rest.find('=').ok_or_else(|| err("E0120", "state declaration needs an initial value: `name: type = value;`", o, l.len()))?;
    let ty_s = rest[..eq].trim();
    let ty = Type::parse(ty_s).filter(|t| *t != Type::Void).ok_or_else(|| {
        err("E0121", format!("unknown type `{ty_s}`"), o + rest_off, ty_s.len().max(1)).help("types: number, float, string, boolean, list")
    })?;
    let val = &rest[eq + 1..];
    let lead = val.len() - val.trim_start().len();
    let init = parse_expr(val.trim(), o + rest_off + eq + 1 + lead)?;
    Ok(StateDeclaration { name, ty, init, span: Span { start: o, len: l.len() } })
}

/// Block parser: walks the trimmed lines of one fenced block. One statement
/// per line; `{` opens a nested statement list, a line starting with `}`
/// closes it.
struct BP<'x, 'a> {
    lines: &'x [Line<'a>],
    /// The whole source, so a statement written across lines can be taken as one
    /// slice of it: the physical lines are contiguous in the file.
    src: &'a str,
    cur: usize,
    diags: &'x mut Vec<Diagnostic>,
    /// Counts `for` loops so each one gets its own hidden index variable.
    for_seq: usize,
    failed: &'x mut Vec<&'a str>,
}

impl<'x, 'a> BP<'x, 'a> {
    fn peek(&self) -> Option<&'a str> {
        self.lines.get(self.cur).map(|(_, l)| strip_comment(l))
    }

    /// The current statement, joined with the lines that continue it while a
    /// bracket is still open: `let xs = [` on one line and `];` on another is
    /// one statement, and the slice spans the newlines between them, so every
    /// offset in a diagnostic still points into the real file.
    ///
    /// A line that closes a block is returned without being consumed, because
    /// the caller decides what a leading `}` means.
    fn logical(&mut self) -> Option<(usize, &'a str)> {
        let (o, l) = *self.lines.get(self.cur)?;
        let t = strip_comment(l);
        if t.starts_with('}') {
            return Some((o, t));
        }
        self.cur += 1;
        if t.is_empty() || block_opener(t) || open_string(t) {
            return Some((o, t));
        }
        let mut d = bracket_delta(t);
        if d <= 0 {
            return Some((o, t));
        }
        let mut end = o + l.len();
        while d > 0 {
            let Some(&(o2, l2)) = self.lines.get(self.cur) else {
                break;
            };
            self.cur += 1;
            end = o2 + l2.len();
            d += bracket_delta(l2);
            if open_string(l2) {
                break;
            }
        }
        let joined = &self.src[o..end];
        if d > 0 {
            match unclosed_bracket(joined) {
                Some((idx, open, close)) => {
                    self.diags.push(
                        err("E0101", format!("`{open}` is never closed"), o + idx, 1)
                            .help(format!("add `{close}` where this `{open}` ends")),
                    );
                }
                None => self.diags.push(err("E0101", "a bracket is never closed", o, l.len())),
            }
            return None;
        }
        Some((o, joined))
    }

    /// Parse statements until a line starting with `}` (not consumed) or EOF.
    fn stmts(&mut self) -> Vec<Stmt<'a>> {
        let mut out = Vec::new();
        while self.cur < self.lines.len() {
            let Some((o, t)) = self.logical() else {
                break;
            };
            if t.is_empty() {
                continue;
            }
            if t.starts_with('}') {
                return out;
            }
            if t.starts_with("for ") {
                // `for` is spelled out here into statements the rest of the
                // compiler already understands, the way compound assignment is.
                out.extend(self.for_loop(o, t));
                continue;
            }
            if let Some(s) = self.stmt(o, t) {
                out.push(s);
            }
        }
        out
    }

    /// Consume the closing `}` line of a block. Returns the text after `}`
    /// (e.g. `else {`) when present.
    fn close(&mut self, kw: &str, o: usize) -> Option<&'a str> {
        match self.peek() {
            Some(t) if t.starts_with('}') => {
                self.cur += 1;
                Some(t[1..].trim())
            }
            _ => {
                self.diags.push(err("E0162", format!("`{kw}` block is missing a closing `}}`"), o, 2));
                None
            }
        }
    }

    /// Extract `(cond) {` after the keyword. Returns the condition text and
    /// its absolute offset.
    fn cond_of(&mut self, t: &'a str, o: usize, kw: &str) -> Option<(&'a str, usize)> {
        let rest = t[kw.len()..].trim_start();
        let rest_off = o + kw.len() + (t[kw.len()..].len() - t[kw.len()..].trim_start().len());
        let inner = if let Some(r) = rest.strip_prefix('(') {
            // find the matching close paren
            let b = r.as_bytes();
            let mut depth = 1;
            let mut i = 0;
            let mut in_str = false;
            while i < b.len() && depth > 0 {
                match b[i] {
                    b'"' if !in_str => in_str = true,
                    b'"' => in_str = false,
                    b'\\' if in_str && i + 1 < b.len() => i += 1,
                    b'(' if !in_str => depth += 1,
                    b')' if !in_str => depth -= 1,
                    _ => {}
                }
                i += 1;
            }
            if depth == 0 && r[i..].trim() == "{" {
                return Some((&r[..i - 1], rest_off + 1));
            }
            // optional parens omitted: accept `if cond {`
            rest.strip_suffix('{').map(|c| (c.trim(), rest_off))
        } else {
            rest.strip_suffix('{').map(|c| (c.trim(), rest_off))
        };
        match inner {
            Some((c, coff)) if !c.is_empty() => Some((c, coff)),
            _ => {
                // A body written on the same line as the `{` used to report
                // "needs a condition and an opening brace", pointing at a brace
                // that is right there. Say what is actually wrong.
                if t.contains('{') {
                    self.diags.push(
                        err(
                            "E0161",
                            format!("`{kw}` wants the `{{` at the end of the line, with the body on the lines below"),
                            o,
                            t.len(),
                        )
                        .help("put the opening brace last on its line, the statements under it, and `}` on its own line; a body on the same line as the `{` is not supported"),
                    );
                } else {
                    self.diags.push(err(
                        "E0161",
                        format!("`{kw}` needs a condition and an opening brace: `{kw} (condition) {{`"),
                        o,
                        t.len(),
                    ));
                }
                None
            }
        }
    }

    /// `for name in list { body }`.
    ///
    /// Spelled out as an index over the list, so every backend that runs a
    /// `while` runs this too, and `break`/`continue` keep their meaning: the
    /// index is advanced at the top of the body, so `continue` cannot skip it
    /// and spin forever.
    ///
    /// ```text
    /// let __for_i1 = 0;
    /// let __for_l1 = <list>;
    /// while (__for_i1 < len(__for_l1)) {
    ///   let name = at(__for_l1, __for_i1);
    ///   __for_i1 = __for_i1 + 1;
    ///   <body>
    /// }
    /// ```
    ///
    /// The hidden names are leaked: a parse allocates one short string per
    /// `for` loop, the program is parsed once, and the names have to live as
    /// long as the source they sit next to.
    fn for_loop(&mut self, o: usize, t: &'a str) -> Vec<Stmt<'a>> {
        let span = Span { start: o, len: t.len() };
        let rest = t[3..].trim_end();
        let Some(header) = rest.strip_suffix('{') else {
            self.diags.push(err("E0166", "`for` needs an opening brace at the end of the line: `for x in xs {`", o, t.len()));
            self.skip_block(o);
            return Vec::new();
        };
        let header = header.trim();
        let Some((var, after)) = header.split_once(" in ") else {
            let help = if header.contains(" of ") {
                "midad spells it `for x in xs {`, with `in`"
            } else {
                "to loop over a range, use `par i in A..B with total {` or a `while` loop"
            };
            self.diags.push(err("E0166", "`for` takes a name, `in`, and the list: `for x in xs {`", o, t.len()).help(help));
            self.skip_block(o);
            return Vec::new();
        };
        let var = var.trim();
        if !is_ident(var) {
            let mut d = err("E0166", format!("invalid loop variable `{var}` in `for`"), o, t.len());
            if var.starts_with('(') {
                d = d.help("write `for x in xs {` without parentheses");
            }
            self.diags.push(d);
            self.skip_block(o);
            return Vec::new();
        }
        let iter = after.trim();
        if iter.is_empty() {
            self.diags.push(err("E0166", "`for` needs a list to loop over: `for x in xs {`", o, t.len()));
            self.skip_block(o);
            return Vec::new();
        }
        let iter_off = o + t.find(iter).unwrap_or(t.len() - iter.len());
        let list = match parse_expr(iter, iter_off) {
            Ok(e) => e,
            Err(d) => {
                let d = if iter.contains("..") {
                    err("E0166", "`for` loops over a list, and `..` is not an expression", iter_off, iter.len())
                        .help("a range only exists in `par i in A..B with total {`; to count, use a `while` loop")
                } else {
                    d
                };
                self.diags.push(d);
                self.skip_block(o);
                return Vec::new();
            }
        };
        let body = self.stmts();
        self.close("for", o);

        self.for_seq += 1;
        let n = self.for_seq;
        let idx: &'a str = Box::leak(format!("__for_i{n}").into_boxed_str());
        let lst: &'a str = Box::leak(format!("__for_l{n}").into_boxed_str());
        let ident = |name: &'a str| Expr { kind: ExprKind::Ident(name), span };
        let int = |v: i64| Expr { kind: ExprKind::Int(v), span };

        let init_idx = Stmt::Let { name: idx, expr: int(0), mutable: true, span };
        let init_lst = Stmt::Let { name: lst, expr: list, mutable: false, span };
        let cond = Expr {
            kind: ExprKind::Binary(BinOp::Lt, Box::new(ident(idx)), Box::new(Expr { kind: ExprKind::Call("len", vec![ident(lst)]), span })),
            span,
        };
        let bind = Stmt::Let {
            name: var,
            expr: Expr { kind: ExprKind::Call("at", vec![ident(lst), ident(idx)]), span },
            mutable: true,
            span,
        };
        let bump = Stmt::Set {
            name: idx,
            expr: Expr { kind: ExprKind::Binary(BinOp::Add, Box::new(ident(idx)), Box::new(int(1))), span },
            span,
        };
        let mut loop_body = vec![bind, bump];
        loop_body.extend(body);
        vec![init_idx, init_lst, Stmt::While { cond, body: loop_body, span }]
    }

    /// Consume the lines of a block whose header could not be used, so one
    /// mistake does not turn every following line into another one.
    fn skip_block(&mut self, o: usize) {
        let mut depth = 1usize;
        while let Some(t) = self.peek() {
            self.cur += 1;
            if t.starts_with('}') {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            }
            if t.ends_with('{') {
                depth += 1;
            }
        }
        self.diags.push(err("E0162", "`for` block is missing a closing `}`", o, 2));
    }

    /// Split a block written on one line, `if (cond) { body }`. Returns the
    /// condition, the body, and whatever follows the closing brace (`else { … }`
    /// or `else if (…) { … }`), each with its offset. `None` when the line is not
    /// of that shape, so the caller falls through to the multi-line form.
    #[allow(clippy::type_complexity)]
    fn inline_block(
        &self,
        t: &'a str,
        o: usize,
        kw: &str,
    ) -> Option<(&'a str, usize, &'a str, usize, &'a str, usize)> {
        let t = t.trim_end();
        let open = t.find('{')?;
        let close = matching_brace(t, open)?;
        let head_raw = &t[kw.len()..open];
        let head = head_raw.trim();
        let head_off = o + kw.len() + (head_raw.len() - head_raw.trim_start().len());
        let (cond, cond_off) = if let Some(r) = head.strip_prefix('(') {
            (r.strip_suffix(')')?.trim(), head_off + 1)
        } else {
            (head, head_off)
        };
        if cond.is_empty() {
            return None;
        }
        let body_raw = &t[open + 1..close];
        let body = body_raw.trim();
        if body.is_empty() {
            return None;
        }
        let body_off = o + open + 1 + (body_raw.len() - body_raw.trim_start().len());
        let rest_raw = &t[close + 1..];
        let rest = rest_raw.trim();
        let rest_off = o + close + 1 + (rest_raw.len() - rest_raw.trim_start().len());
        Some((cond, cond_off, body, body_off, rest, rest_off))
    }

    /// The `else` half of a one-line `if`: `else { … }` or `else if (…) { … }`.
    /// Anything else after the closing brace is reported rather than dropped.
    fn inline_else(&mut self, rest: &'a str, roff: usize, o: usize, whole: &'a str) -> Vec<Stmt<'a>> {
        if rest.is_empty() {
            return Vec::new();
        }
        let Some(after) = rest.strip_prefix("else") else {
            self.diags.push(err("E0163", format!("unexpected text after `}}`: `{rest}`"), o, whole.len()));
            return Vec::new();
        };
        let trimmed = after.trim_start();
        let off = roff + "else".len() + (after.len() - trimmed.len());
        if trimmed.starts_with('{') {
            let Some(end) = matching_brace(trimmed, 0) else {
                self.diags.push(err("E0162", "`else` block is missing a closing `}`", off, 1));
                return Vec::new();
            };
            let body_raw = &trimmed[1..end];
            let body = body_raw.trim();
            let tail = trimmed[end + 1..].trim();
            if !tail.is_empty() {
                self.diags.push(err("E0163", format!("unexpected text after `}}`: `{tail}`"), o, whole.len()));
            }
            if body.is_empty() {
                return Vec::new();
            }
            let body_off = off + 1 + (body_raw.len() - body_raw.trim_start().len());
            return self.inline_body(body, body_off);
        }
        if trimmed.starts_with("if ") || trimmed.starts_with("if(") {
            return self.stmt(off, trimmed).into_iter().collect();
        }
        self.diags.push(err("E0163", format!("expected `else {{` or `else if`, found `{trimmed}`"), off, trimmed.len().max(1)));
        Vec::new()
    }

    /// Parse the statements of a one-line body, `i++; break;`.
    fn inline_body(&mut self, body: &'a str, off: usize) -> Vec<Stmt<'a>> {
        let mut out = Vec::new();
        let b = body.as_bytes();
        let mut in_str = false;
        let mut start = 0usize;
        let mut i = 0usize;
        while i < b.len() {
            match b[i] {
                b'"' if !in_str => in_str = true,
                b'"' => in_str = false,
                b'\\' if in_str && i + 1 < b.len() => i += 1,
                b';' if !in_str => {
                    self.inline_push(&mut out, &body[start..=i], off + start);
                    start = i + 1;
                }
                _ => {}
            }
            i += 1;
        }
        self.inline_push(&mut out, &body[start..], off + start);
        out
    }

    fn inline_push(&mut self, out: &mut Vec<Stmt<'a>>, raw: &'a str, off: usize) {
        let lead = raw.len() - raw.trim_start().len();
        let part = raw.trim();
        if part.is_empty() {
            return;
        }
        if let Some(s) = self.stmt(off + lead, part) {
            out.push(s);
        }
    }

    fn stmt(&mut self, o: usize, t: &'a str) -> Option<Stmt<'a>> {
        let span = Span { start: o, len: t.len() };
        if let Some(body) = t.strip_prefix("if let ") {
            // `if let Some(name) = expr {`, `if let Ok(name) = ...`, `if let Err(name) = ...`
            let (pat, after_some) = if let Some(rest) = body.strip_prefix("Some(") {
                (IfLetPat::Some, rest)
            } else if let Some(rest) = body.strip_prefix("Ok(") {
                (IfLetPat::Ok, rest)
            } else if let Some(rest) = body.strip_prefix("Err(") {
                (IfLetPat::Err, rest)
            } else {
                self.diags.push(err("E0164", "`if let` supports the `Some(name)`, `Ok(name)` and `Err(name)` patterns", o, t.len()));
                return None;
            };
            let Some(close) = after_some.find(')') else {
                self.diags.push(err("E0164", "expected `)` after the binding name", o, t.len()));
                return None;
            };
            let name = after_some[..close].trim();
            if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
                self.diags.push(err("E0164", format!("invalid binding name `{name}`"), o, t.len()));
                return None;
            }
            let rest = after_some[close + 1..].trim();
            let Some(expr_text) = rest.strip_prefix('=') else {
                self.diags.push(err("E0164", "expected `=` after the binding", o, t.len()));
                return None;
            };
            let expr_text = expr_text.trim().strip_suffix('{').map(str::trim_end).unwrap_or_else(|| expr_text.trim());
            let coff = o + t.len() - t.trim_start_matches('{').len().max(expr_text.len());
            let expr = match parse_expr(expr_text, coff) {
                Ok(e) => e,
                Err(d) => {
                    self.diags.push(d);
                    return None;
                }
            };
            let then = self.stmts();
            let mut els = Vec::new();
            if let Some(rest) = self.close("if", o) {
                if rest == "else {" {
                    els = self.stmts();
                    self.close("else", o);
                } else if !rest.is_empty() {
                    self.diags.push(err("E0163", format!("unexpected text after `}}`: `{rest}`"), o, t.len()));
                }
            }
            return Some(Stmt::IfLet { pat, name, expr, then, els, span });
        }
        if t.starts_with("if ") || t.starts_with("if(") || t == "if" {
            if let Some((ct, coff, bt, boff, rest, roff)) = self.inline_block(t, o, "if") {
                let cond = match parse_expr(ct, coff) {
                    Ok(c) => c,
                    Err(d) => {
                        self.diags.push(d);
                        return None;
                    }
                };
                let then = self.inline_body(bt, boff);
                let els = self.inline_else(rest, roff, o, t);
                return Some(Stmt::If { cond, then, els, span });
            }
            let (ct, coff) = self.cond_of(t, o, "if")?;
            let cond = match parse_expr(ct, coff) {
                Ok(c) => c,
                Err(d) => {
                    self.diags.push(d);
                    return None;
                }
            };
            let then = self.stmts();
            let mut els = Vec::new();
            if let Some(rest) = self.close("if", o) {
                if rest == "else {" {
                    els = self.stmts();
                    self.close("else", o);
                } else if let Some(ei) = rest.strip_prefix("else") {
                    let ei = ei.trim();
                    if ei.starts_with("if ") || ei.starts_with("if(") {
                        if let Some(s) = self.stmt(o, ei) {
                            els = vec![s];
                        }
                    } else if !rest.is_empty() {
                        self.diags.push(err("E0163", format!("unexpected text after `}}`: `{rest}`"), o, t.len()));
                    }
                } else if !rest.is_empty() {
                    self.diags.push(err("E0163", format!("unexpected text after `}}`: `{rest}`"), o, t.len()));
                }
            }
            return Some(Stmt::If { cond, then, els, span });
        }
        if t.starts_with("while ") || t.starts_with("while(") || t == "while" {
            if let Some((ct, coff, bt, boff, rest, _)) = self.inline_block(t, o, "while") {
                let cond = match parse_expr(ct, coff) {
                    Ok(c) => c,
                    Err(d) => {
                        self.diags.push(d);
                        return None;
                    }
                };
                let body = self.inline_body(bt, boff);
                if !rest.is_empty() {
                    self.diags.push(err("E0163", format!("unexpected text after `}}`: `{rest}`"), o, t.len()));
                }
                return Some(Stmt::While { cond, body, span });
            }
            let (ct, coff) = self.cond_of(t, o, "while")?;
            let cond = match parse_expr(ct, coff) {
                Ok(c) => c,
                Err(d) => {
                    self.diags.push(d);
                    return None;
                }
            };
            let body = self.stmts();
            self.close("while", o);
            return Some(Stmt::While { cond, body, span });
        }
        if t == "par" || t.starts_with("par ") {
            return self.par(t, o, span);
        }
        if t == "}" || t.starts_with("else") {
            self.diags.push(err("E0163", format!("unexpected `{t}` without an opening block"), o, t.len()));
            return None;
        }
        for kw in ["let ", "const "] {
            if t.strip_prefix(kw).is_some() {
                let mutable = kw == "let ";
                let (body, had) = self.semi(t);
                let r = &body[kw.len()..];
                let ro = o + kw.len();
                let st = self.let_like(r, ro, span, mutable, true);
                if st.is_some() && !had {
                    self.missing_semi(o, t);
                }
                return st;
            }
        }
        if let Some(r) = t.strip_prefix("return") {
            let r = r.trim();
            if r == ";" {
                return Some(Stmt::Return { expr: None, span });
            }
            if r.is_empty() {
                self.missing_semi(o, t);
                return Some(Stmt::Return { expr: None, span });
            }
            let (body, had) = self.semi(t);
            let after = &body["return".len()..];
            let expr_txt = after.trim();
            let eo = o + "return".len() + (after.len() - after.trim_start().len());
            return match parse_expr(expr_txt, eo) {
                Ok(e) => {
                    if !had {
                        self.missing_semi(o, t);
                    }
                    Some(Stmt::Return { expr: Some(e), span })
                }
                Err(d) => {
                    self.diags.push(d);
                    None
                }
            };
        }
        // `break;` and `continue;`
        for (word, mk) in [("break", 0usize), ("continue", 1usize)] {
            if let Some(rest) = t.strip_prefix(word) {
                let rest = rest.trim();
                if rest == ";" || rest.is_empty() {
                    if rest.is_empty() {
                        self.missing_semi(o, t);
                    }
                    return Some(if mk == 0 { Stmt::Break { span } } else { Stmt::Continue { span } });
                }
            }
        }
        // `i++;` and `i--;`: sugar for `i = i + 1`, for the same reason as
        // compound assignment, and resolved in the same place so every path
        // sees one statement. The postfix form is a statement here, not an
        // expression: `y = i++` stays an error.
        {
            let (body, had) = self.semi(t);
            let body = body.trim();
            for (suffix, op) in [("++", BinOp::Add), ("--", BinOp::Sub)] {
                if let Some(name) = body.strip_suffix(suffix).map(str::trim) {
                    if is_ident(name) {
                        let lhs = Expr { kind: ExprKind::Ident(name), span: Span { start: o, len: name.len() } };
                        let one = Expr { kind: ExprKind::Int(1), span };
                        let expr = Expr { kind: ExprKind::Binary(op, Box::new(lhs), Box::new(one)), span };
                        if !had {
                            self.missing_semi(o, t);
                        }
                        return Some(Stmt::Set { name, expr, span });
                    }
                }
            }
        }
        // assignment: `name = expr;` (name is a plain identifier)
        if let Some(set) = self.assignment(o, t, span) {
            return Some(set);
        }
        // call statement
        let (body, had) = self.semi(t);
        let lead = body.len() - body.trim_start().len();
        match parse_expr(body.trim(), o + lead) {
            Ok(e) if matches!(e.kind, ExprKind::Call(..)) => {
                if !had {
                    self.missing_semi(o, t);
                }
                Some(Stmt::Call { expr: e, span })
            }
            Ok(_) => {
                self.diags.push(err("E0164", "unknown statement; expected let, const, return, if, while, an assignment or a call", o, t.len()));
                None
            }
            Err(d) => {
                self.diags.push(d);
                None
            }
        }
    }

    /// Strip the statement-terminating `;`. Returns (body, had_semi); the
    /// caller reports E0165 only when the statement itself parsed.
    /// `par NAME in START..END with ACCUMULATOR {`
    fn par(&mut self, t: &'a str, o: usize, span: Span) -> Option<Stmt<'a>> {
        let rest = t[3..].trim_start();
        let rest_off = o + 3 + (t[3..].len() - t[3..].trim_start().len());
        let Some((var, after)) = rest.split_once(" in ") else {
            self.diags.push(err(
                "E0170",
                "`par` needs a loop variable and a range: `par i in 0..n with total {`",
                o,
                t.len(),
            ));
            return None;
        };
        let var = var.trim();
        if !is_ident(var) {
            self.diags.push(err("E0170", format!("invalid loop variable `{var}` in `par`"), rest_off, var.len().max(1)));
            return None;
        }
        let header = after.trim();
        let Some(header) = header.strip_suffix('{').map(str::trim_end) else {
            self.diags.push(err("E0161", "`par` needs an opening brace at the end of the line", o, t.len()));
            return None;
        };
        let (range, acc) = match header.split_once(" with ") {
            Some((r, a)) => (r.trim(), Some(a.trim())),
            None => (header.trim(), None),
        };
        let Some(acc) = acc else {
            self.diags.push(
                err("E0171", "`par` needs an accumulator: `par i in 0..n with total {`", o, t.len())
                    .help("iterations must be independent, so the only value they share is one they add to"),
            );
            return None;
        };
        if !is_ident(acc) {
            self.diags.push(err("E0171", format!("invalid accumulator name `{acc}` in `par`"), o, t.len()));
            return None;
        }
        let Some((lo_txt, hi_txt)) = range.split_once("..") else {
            self.diags.push(err("E0172", "`par` needs a range written `START..END`", o, t.len()).help("the end is exclusive: `par i in 0..n` runs n times"));
            return None;
        };
        let ro = o + t.find(range).unwrap_or(0);
        let lo = match parse_expr(lo_txt.trim(), ro) {
            Ok(e) => e,
            Err(d) => {
                self.diags.push(d);
                return None;
            }
        };
        let hi = match parse_expr(hi_txt.trim(), ro + lo_txt.len() + 2) {
            Ok(e) => e,
            Err(d) => {
                self.diags.push(d);
                return None;
            }
        };
        let body = self.stmts();
        self.close("par", o);
        Some(Stmt::Par { var, lo, hi, acc, body, span })
    }

    fn semi(&self, t: &'a str) -> (&'a str, bool) {
        match t.strip_suffix(';') {
            Some(b) => (b, true),
            None => (t, false),
        }
    }

    fn missing_semi(&mut self, o: usize, t: &str) {
        self.diags.push(err("E0165", "expected `;` at the end of the statement", o + t.len(), 1).help("terminate let/const/assignment/return/call statements with `;`"));
    }

    /// `name[: type] = expr` — used for let/const (declares) and plain
    /// assignment (declares == false).
    fn let_like(&mut self, r: &'a str, ro: usize, span: Span, mutable: bool, declares: bool) -> Option<Stmt<'a>> {
        let eq = r.find('=')?;
        let left = r[..eq].trim();
        let expr_txt = r[eq + 1..].trim();
        let eo = ro + eq + 1 + (r[eq + 1..].len() - r[eq + 1..].trim_start().len());
        // left side: `name` or `name: type`
        let (name, ann) = match left.split_once(':') {
            Some((n, ty)) => (n.trim(), Some(ty.trim())),
            None => (left, None),
        };
        if !is_ident(name) {
            self.diags.push(err("E0160", format!("invalid variable name `{name}`"), ro, name.len().max(1)));
            return None;
        }
        if let Some(ty) = ann {
            if declares {
                // annotation is validated but not yet stored in the AST
                let ann_off = ro + r[..eq].find(':').unwrap_or(0) + 1 + (ty.len() - ty.trim_start().len());
                parse_ty(ty, ann_off, self.diags);
            } else {
                self.diags.push(err("E0160", "type annotations are only allowed on `let`/`const` declarations", ro, left.len().max(1)));
                return None;
            }
        }
        match parse_expr(expr_txt, eo) {
            Ok(expr) => Some(if declares { Stmt::Let { name, expr, mutable, span } } else { Stmt::Set { name, expr, span } }),
            Err(d) => {
                self.diags.push(d);
                if declares {
                    self.failed.push(name);
                }
                None
            }
        }
    }

    fn assignment(&mut self, o: usize, t: &'a str, span: Span) -> Option<Stmt<'a>> {
        // `ident = ...` where `=` is not `==`, `<=`, `>=`, `!=`
        let b = t.as_bytes();
        let mut i = 0;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
            i += 1;
        }
        // a line that is all identifier characters has no `=` to find
        if i == 0 || i >= b.len() {
            return None;
        }
        if !b[i].is_ascii_whitespace() && b[i] != b'=' {
            return None;
        }
        let rest = &t[i..];
        let after = rest.trim_start();
        // `x += e` and friends: sugar for `x = x + e`, resolved in the parser so
        // the tree walker, the VM and both native backends never see it and
        // cannot disagree about it.
        let mut compound = None;
        for (txt, op) in [("+=", BinOp::Add), ("-=", BinOp::Sub), ("*=", BinOp::Mul), ("/=", BinOp::Div)] {
            if after.starts_with(txt) {
                compound = Some((op, txt.len()));
                break;
            }
        }
        if compound.is_none() && (!after.starts_with('=') || after.starts_with("==")) {
            return None;
        }
        // keyword guard: `let`/`const`/`return` handled earlier
        let name = &t[..i];
        if matches!(name, "if" | "while" | "else" | "function") {
            return None;
        }
        if let Some((op, skip)) = compound {
            let (body, had) = self.semi(t);
            let after_body = body[i..].trim_start();
            let rhs = &after_body[skip..];
            let rhs_txt = rhs.trim();
            let rhs_off = o + (body.len() - after_body.len()) + skip + (rhs.len() - rhs.trim_start().len());
            let expr = match parse_expr(rhs_txt, rhs_off) {
                Ok(r) => Expr {
                    kind: ExprKind::Binary(op, Box::new(Expr { kind: ExprKind::Ident(name), span: Span { start: o, len: i } }), Box::new(r)),
                    span,
                },
                Err(d) => {
                    self.diags.push(d);
                    return None;
                }
            };
            if !had {
                self.missing_semi(o, t);
            }
            return Some(Stmt::Set { name, expr, span });
        }
        let (body, had) = self.semi(t);
        let st = self.let_like(body, o, span, false, false);
        if st.is_some() && !had {
            self.missing_semi(o, t);
        }
        let _ = name;
        st
    }

    /// Parse ```fn blocks: one or more `function name(p: type): ret { ... }`.
    fn functions(&mut self, prog: &mut Program<'a>) {
        while self.cur < self.lines.len() {
            let (o, l) = self.lines[self.cur];
            let t = strip_comment(l);
            if t.is_empty() {
                self.cur += 1;
                continue;
            }
            let span = Span { start: o, len: t.len() };
            let Some(rest) = t.strip_prefix("function ") else {
                self.diags.push(err("E0111", "a ```fn block holds `function name(param: type): return {` declarations", o, t.len()));
                self.cur += 1;
                continue;
            };
            self.cur += 1;
            let ro = o + "function".len() + 1;
            let Some((name, params, ret)) = self.signature(rest, ro) else {
                // skip to the end of this function body for recovery
                let _ = self.stmts();
                self.close("function", o);
                continue;
            };
            let body = self.stmts();
            self.close("function", o);
            prog.functions.push(FunctionBlock { name, params, ret, body, span, with: Vec::new() });
        }
    }

    /// `name(p: type, q: type): ret {`
    fn signature(&mut self, t: &'a str, o: usize) -> Option<Sig<'a>> {
        let p_open = t.find('(')?;
        let name = t[..p_open].trim();
        if !is_ident(name) {
            self.diags.push(err("E0110", format!("invalid function name `{name}`"), o, name.len().max(1)));
            return None;
        }
        let after = &t[p_open..];
        let b = after.as_bytes();
        let mut depth = 0;
        let mut close = None;
        let mut in_str = false;
        for (i, &c) in b.iter().enumerate() {
            match c {
                b'"' if !in_str => in_str = true,
                b'"' => in_str = false,
                b'(' if !in_str => depth += 1,
                b')' if !in_str => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        let ci = close?;
        let params_txt = &after[1..ci];
        let params_off = o + p_open + 1;
        let mut params = Vec::new();
        if !params_txt.trim().is_empty() {
            let mut pos = 0;
            for part in params_txt.split(',') {
                let lead = part.len() - part.trim_start().len();
                let pt = part.trim();
                let at = params_off + pos + lead;
                match pt.split_once(':') {
                    Some((n, ty)) => {
                        let n = n.trim();
                        if !is_ident(n) {
                            self.diags.push(err("E0130", format!("invalid parameter name `{n}`"), at, pt.len().max(1)));
                        } else if let Some(ty) = parse_ty(ty, at + pt.len() - ty.len(), self.diags).filter(|t| *t != Type::Void) {
                            params.push((n, ty));
                        }
                    }
                    None => self.diags.push(err("E0130", "parameter must look like `name: type`", at, pt.len().max(1))),
                }
                pos += part.len() + 1;
            }
        }
        let tail = after[ci + 1..].trim();
        let ret = if let Some(rt) = tail.strip_prefix(':') {
            let rt = rt.strip_suffix('{').map(str::trim_end).unwrap_or(rt.trim());
            parse_ty(rt.trim(), o + p_open + ci + 2, self.diags)?
        } else {
            Type::Void
        };
        if !tail.ends_with('{') {
            self.diags.push(err("E0111", "a function declaration must end with `{`", o, t.len()));
            return None;
        }
        Some((name, params, ret))
    }

    /// Parse a ```types block: `type Name = <type>;` and
    /// `interface Name { field: type; ... }` declarations.
    fn type_decls(&mut self, prog: &mut Program<'a>) {
        while self.cur < self.lines.len() {
            let (o, l) = self.lines[self.cur];
            let t = strip_comment(l);
            if t.is_empty() {
                self.cur += 1;
                continue;
            }
            let span = Span { start: o, len: t.len() };
            self.cur += 1;
            if let Some(rest) = t.strip_prefix("type ") {
                let body = rest.strip_suffix(';').unwrap_or(rest);
                match body.split_once('=') {
                    Some((n, ty)) => {
                        let n = n.trim();
                        if !is_ident(n) {
                            self.diags.push(err("E0180", format!("invalid type name `{n}`"), o, n.len().max(1)));
                            continue;
                        }
                        if let Some(ty) = parse_ty(ty, o + t.len() - ty.len(), self.diags) {
                            prog.type_decls.push(TypeDecl { name: n, kind: TypeDeclKind::Alias(ty), span });
                        }
                    }
                    None => self.diags.push(err("E0180", "a type alias looks like `type Name = <type>;`", o, t.len())),
                }
            } else if let Some(rest) = t.strip_prefix("interface ") {
                let name = rest.strip_suffix('{').map(str::trim_end).unwrap_or(rest.trim());
                if !is_ident(name) {
                    self.diags.push(err("E0181", format!("invalid interface name `{name}`"), o, name.len().max(1)));
                    continue;
                }
                let mut fields = Vec::new();
                loop {
                    match self.peek() {
                        Some(fl) if fl.starts_with('}') => {
                            self.cur += 1;
                            break;
                        }
                        Some(_) => {
                            let (fo, fl) = self.lines[self.cur];
                            let fl = strip_comment(fl);
                            self.cur += 1;
                            let fb = fl.strip_suffix(';').unwrap_or(fl);
                            match fb.split_once(':') {
                                Some((n, ty)) => {
                                    let n = n.trim();
                                    if let Some(ty) = parse_ty(ty, fo + fl.len() - ty.len(), self.diags) {
                                        if is_ident(n) {
                                            fields.push((n, ty));
                                        } else {
                                            self.diags.push(err("E0181", format!("invalid field name `{n}`"), fo, n.len().max(1)));
                                        }
                                    }
                                }
                                None => self.diags.push(err("E0181", "an interface field looks like `name: type;`", fo, fl.len())),
                            }
                        }
                        None => {
                            self.diags.push(err("E0162", "interface is missing a closing `}`", o, t.len()));
                            break;
                        }
                    }
                }
                prog.type_decls.push(TypeDecl { name, kind: TypeDeclKind::Interface(fields), span });
            } else {
                self.diags.push(err("E0182", "a ```types block holds `type Name = <type>;` and `interface Name {` declarations", o, t.len()));
            }
        }
    }
}

fn parse_native<'a>(name: &'a str, lines: &[Line<'a>], span: Span, prog: &mut Program<'a>, diags: &mut Vec<Diagnostic>) {
    let (mut lib, mut symbol, mut params, mut ret) = (None, None, Vec::new(), Type::Void);
    for (o, l) in lines {
        let l = strip_comment(l);
        if l.is_empty() {
            continue;
        }
        match split_kv(l) {
            Some(("lib", v, _)) => lib = Some(v),
            Some(("symbol", v, _)) => symbol = Some(v),
            Some(("sig", v, ro)) => {
                // (number, float) -> float
                let parsed = (|| {
                    let (a, r) = v.split_once("->")?;
                    let a = a.trim().strip_prefix('(')?.strip_suffix(')')?;
                    let mut ps = Vec::new();
                    for p in a.split(',').map(str::trim).filter(|p| !p.is_empty()) {
                        ps.push(Type::parse(p).filter(|t| *t != Type::Void)?);
                    }
                    Some((ps, Type::parse(r.trim())?))
                })();
                match parsed {
                    Some((p, r)) => {
                        params = p;
                        ret = r;
                    }
                    None => diags.push(err("E0140", "signature must look like `(number, float) -> float`", o + ro, v.len().max(1))),
                }
            }
            _ => diags.push(err("E0141", "unknown native field; expected lib, symbol or sig", *o, l.len())),
        }
    }
    match (lib, symbol) {
        (Some(lib), Some(symbol)) => prog.natives.push(NativeBridge { name, lib, symbol, params, ret, span }),
        _ => diags.push(err("E0142", "native block needs both `lib:` and `symbol:`", span.start, span.len)),
    }
}

fn parse_intent<'a>(lines: &[Line<'a>], span: Span, prog: &mut Program<'a>, diags: &mut Vec<Diagnostic>) {
    let (mut name, mut params, mut output, mut prompt, mut fallback) = (None, Vec::new(), None, None, None);
    for (o, l) in lines {
        let l = strip_comment(l);
        if l.is_empty() {
            continue;
        }
        match split_kv(l) {
            Some(("name", v, _)) if is_ident(v) => name = Some(v),
            Some(("name", v, ro)) => diags.push(err("E0110", format!("invalid intent name `{v}`"), o + ro, v.len().max(1))),
            Some(("input", v, ro)) => match parse_params(v, o + ro) {
                Ok(p) => params = p,
                Err(d) => diags.push(d),
            },
            Some(("output", v, ro)) => match Type::parse(v).filter(|t| !matches!(t, Type::Void | Type::List | Type::Map | Type::Any)) {
                Some(t) => output = Some(t),
                None => diags.push(err("E0121", "intent output must be number, float, string or boolean", o + ro, v.len().max(1))),
            },
            Some(("prompt", v, _)) => prompt = Some(v),
            Some(("fallback", v, ro)) => match parse_expr(v, o + ro) {
                Ok(e) => fallback = Some(e),
                Err(d) => diags.push(d),
            },
            _ => diags.push(err("E0150", "unknown ai:intent field; expected name, input, output, prompt or fallback", *o, l.len())),
        }
    }
    match (name, output, prompt) {
        (Some(name), Some(output), Some(prompt)) => prog.intents.push(AiIntent { name, params, output, prompt, fallback, span }),
        _ => diags.push(err("E0151", "ai:intent needs `name:`, `output:` and `prompt:`", span.start, span.len)),
    }
}

fn parse_params(s: &str, off: usize) -> Result<Vec<(&str, Type)>, Diagnostic> {
    let mut v = Vec::new();
    if s.trim().is_empty() {
        return Ok(v);
    }
    let mut pos = 0;
    for part in s.split(',') {
        let lead = part.len() - part.trim_start().len();
        let t = part.trim();
        let at = off + pos + lead;
        let (n, ty) = t.split_once(':').ok_or_else(|| err("E0130", "parameter must look like `name: type`", at, t.len().max(1)))?;
        let (n, ty) = (n.trim(), ty.trim());
        if !is_ident(n) {
            return Err(err("E0130", format!("invalid parameter name `{n}`"), at, t.len().max(1)));
        }
        let ty = Type::parse(ty).filter(|t| *t != Type::Void).ok_or_else(|| err("E0121", format!("unknown type `{ty}`"), at, t.len().max(1)))?;
        v.push((n, ty));
        pos += part.len() + 1;
    }
    Ok(v)
}
