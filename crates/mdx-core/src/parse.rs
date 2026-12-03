//! Block splitting (pulldown-cmark, used only to find fenced code blocks and
//! ignore prose) and construction of the AST. Everything inside an
//! executable block is parsed by our own code.
use crate::ast::*;
use crate::diag::Diagnostic;
use crate::expr::parse_expr;
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

type Line<'a> = (usize, &'a str); // (absolute byte offset of trimmed text, trimmed text)

fn lines_of(src: &str, start: usize, end: usize) -> Vec<Line<'_>> {
    let mut out = Vec::new();
    let mut off = start;
    for raw in src[start..end].split_inclusive('\n') {
        let t = raw.trim_end_matches(['\n', '\r']);
        let lead = t.len() - t.trim_start().len();
        let tt = t.trim();
        if !tt.is_empty() && !tt.starts_with('#') {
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

/// Returns Err only when the file is not an mdx program at all, or the
/// frontmatter is invalid. Block-level problems are returned as diagnostics
/// next to a best-effort program.
pub fn parse(src: &str) -> Result<(Program<'_>, Vec<Diagnostic>), Diagnostic> {
    // --- frontmatter -------------------------------------------------
    let not_exec = || {
        err("E0001", "not an executable mdx file: missing YAML frontmatter with an `mdx:` version key", 0, 1)
            .help("plain Markdown is never executed; start the file with `---`, `mdx: \"0.1\"`, `module: name`, `---`")
    };
    let first_nl = src.find('\n').ok_or_else(not_exec)?;
    if src[..first_nl].trim_end() != "---" {
        return Err(not_exec());
    }
    let fm_start = first_nl + 1;
    let mut fm_end = None;
    let mut off = fm_start;
    for raw in src[fm_start..].split_inclusive('\n') {
        if raw.trim_end() == "---" {
            fm_end = Some((off, off + raw.len()));
            break;
        }
        off += raw.len();
    }
    let (fm_text_end, body_start) = fm_end.ok_or_else(|| err("E0002", "frontmatter is never closed with `---`", 0, 3))?;
    let fm_text = &src[fm_start..fm_text_end];
    let value: serde_yaml::Value = serde_yaml::from_str(fm_text).map_err(|e| yaml_err(&e, src, fm_start))?;
    let has_key = value.as_mapping().is_some_and(|m| m.contains_key("mdx"));
    if !has_key {
        return Err(not_exec());
    }
    let front: FrontmatterConfig = serde_yaml::from_str(fm_text).map_err(|e| yaml_err(&e, src, fm_start))?;
    let front_span = Span { start: 0, len: body_start };

    let mut diags = Vec::new();
    if front.mdx != "0.1" {
        diags.push(err("E0003", format!("unsupported language version `{}` (this parser supports \"0.1\")", front.mdx), 0, 3));
    }
    if !is_ident(&front.module) {
        diags.push(err("E0004", format!("invalid module name `{}`", front.module), 0, 3).help("use letters, digits and underscores, starting with a letter"));
    }

    let mut prog = Program {
        front,
        front_span,
        states: vec![],
        functions: vec![],
        natives: vec![],
        intents: vec![],
        exec: vec![],
        routes: vec![],
        commands: vec![],
    };

    // --- block splitting ---------------------------------------------
    let body = &src[body_start..];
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
    let _ = info;
    let fence_line = src[start..end].lines().next().unwrap_or("");
    let kind: &'a str = fence_line.trim_start().trim_start_matches(['`', '~']).split_whitespace().next().unwrap_or("");
    let known = kind == "state" || kind == "exec" || kind == "ai:intent" || kind.starts_with("fn:") || kind.starts_with("native:") || kind.starts_with("route:") || kind.starts_with("command:");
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
            match parse_state(l, *o) {
                Ok(s) => prog.states.push(s),
                Err(d) => diags.push(d),
            }
        }
    } else if kind == "exec" {
        let mut cur = 0;
        let mut ok = true;
        let stmts = parse_stmts(&lines, &mut cur, &[], diags, &mut ok);
        prog.exec.extend(stmts);
    } else if let Some(name) = kind.strip_prefix("fn:") {
        if !is_ident(name) {
            diags.push(err("E0110", format!("invalid function name `{name}`"), start, first_nl));
            return;
        }
        parse_fn(name, &lines, span, prog, diags);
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
        let mut cur = 0;
        let mut ok = true;
        let body = parse_stmts(&lines, &mut cur, &[], diags, &mut ok);
        prog.routes.push(RouteBlock { method, path, body, span });
    } else if let Some(name) = kind.strip_prefix("command:") {
        if !is_ident(name) {
            diags.push(err("E0110", format!("invalid command name `{name}`"), start, first_nl));
            return;
        }
        let mut cur = 0;
        let mut ok = true;
        let body = parse_stmts(&lines, &mut cur, &[], diags, &mut ok);
        prog.commands.push(CommandBlock { name, body, span });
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

fn split_kv<'a>(l: &'a str) -> Option<(&'a str, &'a str, usize)> {
    let p = l.find(':')?;
    let key = l[..p].trim();
    let rest = &l[p + 1..];
    let lead = rest.len() - rest.trim_start().len();
    Some((key, rest.trim(), p + 1 + lead))
}

fn parse_state<'a>(l: &'a str, o: usize) -> Result<StateDeclaration<'a>, Diagnostic> {
    let (name, rest, rest_off) = split_kv(l).ok_or_else(|| err("E0120", "expected `name: type = value`", o, l.len()))?;
    if !is_ident(name) {
        return Err(err("E0120", format!("invalid state name `{name}`"), o, name.len().max(1)));
    }
    let eq = rest.find('=').ok_or_else(|| err("E0120", "state declaration needs an initial value: `name: type = value`", o, l.len()))?;
    let ty_s = rest[..eq].trim();
    let ty = Type::parse(ty_s).filter(|t| *t != Type::Void).ok_or_else(|| {
        err("E0121", format!("unknown type `{ty_s}`"), o + rest_off, ty_s.len().max(1)).help("types: int, float, string, bool, list")
    })?;
    let val = &rest[eq + 1..];
    let lead = val.len() - val.trim_start().len();
    let init = parse_expr(val.trim(), o + rest_off + eq + 1 + lead)?;
    Ok(StateDeclaration { name, ty, init, span: Span { start: o, len: l.len() } })
}

fn parse_params<'a>(s: &'a str, off: usize) -> Result<Vec<(&'a str, Type)>, Diagnostic> {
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

fn parse_fn<'a>(name: &'a str, lines: &[Line<'a>], span: Span, prog: &mut Program<'a>, diags: &mut Vec<Diagnostic>) {
    let mut params = Vec::new();
    let mut ret = Type::Void;
    let mut i = 0;
    while i < lines.len() {
        let (o, l) = lines[i];
        match split_kv(l) {
            Some(("params", rest, ro)) => match parse_params(rest, o + ro) {
                Ok(p) => params = p,
                Err(d) => diags.push(d),
            },
            Some(("returns", rest, ro)) => match Type::parse(rest) {
                Some(t) => ret = t,
                None => diags.push(err("E0121", format!("unknown type `{rest}`"), o + ro, rest.len().max(1))),
            },
            _ => break,
        }
        i += 1;
    }
    let mut ok = true;
    let body = parse_stmts(lines, &mut i, &[], diags, &mut ok);
    prog.functions.push(FunctionBlock { name, params, ret, body, span });
}

fn parse_native<'a>(name: &'a str, lines: &[Line<'a>], span: Span, prog: &mut Program<'a>, diags: &mut Vec<Diagnostic>) {
    let (mut lib, mut symbol, mut params, mut ret) = (None, None, Vec::new(), Type::Void);
    for (o, l) in lines {
        match split_kv(l) {
            Some(("lib", v, _)) => lib = Some(v),
            Some(("symbol", v, _)) => symbol = Some(v),
            Some(("sig", v, ro)) => {
                // (int, float) -> float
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
                    None => diags.push(err("E0140", "signature must look like `(int, float) -> float`", o + ro, v.len().max(1))),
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
        match split_kv(l) {
            Some(("name", v, _)) if is_ident(v) => name = Some(v),
            Some(("name", v, ro)) => diags.push(err("E0110", format!("invalid intent name `{v}`"), o + ro, v.len().max(1))),
            Some(("input", v, ro)) => match parse_params(v, o + ro) {
                Ok(p) => params = p,
                Err(d) => diags.push(d),
            },
            Some(("output", v, ro)) => match Type::parse(v).filter(|t| !matches!(t, Type::Void | Type::List | Type::Map | Type::Any)) {
                Some(t) => output = Some(t),
                None => diags.push(err("E0121", "intent output must be int, float, string or bool", o + ro, v.len().max(1))),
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

fn parse_stmts<'a>(lines: &[Line<'a>], cur: &mut usize, stop: &[&str], diags: &mut Vec<Diagnostic>, ok: &mut bool) -> Vec<Stmt<'a>> {
    let mut out = Vec::new();
    while *cur < lines.len() {
        let (o, l) = lines[*cur];
        let word = l.split(|c: char| c.is_whitespace() || c == '(').next().unwrap_or("");
        if stop.contains(&word) {
            return out;
        }
        let span = Span { start: o, len: l.len() };
        *cur += 1;
        let rest_of = |kw: &str| -> (&'a str, usize) {
            let r = &l[kw.len()..];
            let lead = r.len() - r.trim_start().len();
            (r.trim(), o + kw.len() + lead)
        };
        let mut push = |r: Result<Stmt<'a>, Diagnostic>, out: &mut Vec<Stmt<'a>>| match r {
            Ok(s) => out.push(s),
            Err(d) => diags.push(d),
        };
        match word {
            "let" | "set" => {
                let (r, ro) = rest_of(word);
                let res = (|| {
                    let (n, e) = r.split_once('=').ok_or_else(|| err("E0160", format!("expected `{word} name = expression`"), o, l.len()))?;
                    let n = n.trim();
                    if !is_ident(n) {
                        return Err(err("E0160", format!("invalid variable name `{n}`"), ro, n.len().max(1)));
                    }
                    let lead = e.len() - e.trim_start().len();
                    let expr = parse_expr(e.trim(), ro + r.find('=').unwrap_or(0) + 1 + lead)?;
                    Ok(if word == "let" { Stmt::Let { name: n, expr, span } } else { Stmt::Set { name: n, expr, span } })
                })();
                push(res, &mut out);
            }
            "return" => {
                let (r, ro) = rest_of(word);
                let res = if r.is_empty() { Ok(Stmt::Return { expr: None, span }) } else { parse_expr(r, ro).map(|e| Stmt::Return { expr: Some(e), span }) };
                push(res, &mut out);
            }
            "if" | "while" => {
                let (r, ro) = rest_of(word);
                let closer = if word == "if" { "then" } else { "do" };
                let cond_txt = r.strip_suffix(closer).map(str::trim_end);
                let cond = match cond_txt {
                    Some(t) => parse_expr(t, ro),
                    None => Err(err("E0161", format!("`{word}` line must end with `{closer}`"), o, l.len())),
                };
                let stops: &[&str] = if word == "if" { &["else", "end"] } else { &["end"] };
                let then = parse_stmts(lines, cur, stops, diags, ok);
                let mut els = Vec::new();
                if word == "if" && lines.get(*cur).is_some_and(|(_, x)| x.trim() == "else") {
                    *cur += 1;
                    els = parse_stmts(lines, cur, &["end"], diags, ok);
                }
                if lines.get(*cur).is_some_and(|(_, x)| x.trim() == "end") {
                    *cur += 1;
                } else {
                    diags.push(err("E0162", format!("`{word}` block is missing `end`"), o, l.len()));
                }
                match cond {
                    Ok(cond) => out.push(if word == "if" { Stmt::If { cond, then, els, span } } else { Stmt::While { cond, body: then, span } }),
                    Err(d) => diags.push(d),
                }
            }
            "else" | "end" => diags.push(err("E0163", format!("unexpected `{word}` without an opening block"), o, l.len())),
            _ => push(parse_expr(l, o).and_then(|e| match e.kind {
                ExprKind::Call(..) => Ok(Stmt::Call { expr: e, span }),
                _ => Err(err("E0164", "unknown statement; expected let, set, return, if, while or a call", o, l.len())),
            }), &mut out),
        }
    }
    out
}
