//! Declarations: `function` blocks, their signatures, and `type` blocks.
use super::*;

impl<'x, 'a> BP<'x, 'a> {

    /// Parse ```fn blocks: one or more `function name(p: type): ret { ... }`.
    pub(in crate::parse) fn functions(&mut self, prog: &mut Program<'a>) {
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
    pub(super) fn signature(&mut self, t: &'a str, o: usize) -> Option<Sig<'a>> {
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
    pub(in crate::parse) fn type_decls(&mut self, prog: &mut Program<'a>) {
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
