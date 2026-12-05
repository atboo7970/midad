//! Program analysis before emission: `par` ids, literal pooling, name checks.
use super::*;

/// Give every `par` statement an id and emit its worker's forward declaration.
pub(super) fn register_pars<'a>(em: &mut Emitter<'a>, stmts: &[Stmt<'a>]) -> Result<(), NativeError> {
    for s in stmts {
        match s {
            Stmt::Par { body, .. } => {
                let k = em.par_next;
                em.par_next += 1;
                em.par_ids.insert(s as *const Stmt as usize, k);
                let _ = writeln!(em.par_decls, "static void *mx_par_worker_{k}(void *arg);");
                register_pars(em, body)?;
            }
            Stmt::If { then, els, .. } | Stmt::IfLet { then, els, .. } => {
                register_pars(em, then)?;
                register_pars(em, els)?;
            }
            Stmt::While { body, .. } => register_pars(em, body)?,
            _ => {}
        }
    }
    Ok(())
}

/// A value to return when control reaches the end of a non-void function.
pub(super) fn zero_of(t: Cty) -> &'static str {
    match t {
        Cty::Int | Cty::Bool => "0L",
        Cty::Float => "0.0",
        Cty::Str => "mx_str_new(\"\", 0)",
        Cty::List => "mx_list_new()",
        Cty::Map => "mx_map_new()",
        Cty::Val => "mx_none()",
    }
}

pub(super) fn collect_lits<'a>(e: &Expr<'a>, out: &mut HashMap<String, usize>) {
    match &e.kind {
        ExprKind::Str(s) => {
            let next = out.len();
            out.entry((*s).to_string()).or_insert(next);
        }
        ExprKind::Unary(_, inner) | ExprKind::Try(inner) => collect_lits(inner, out),
        ExprKind::Binary(_, l, r) => {
            collect_lits(l, out);
            collect_lits(r, out);
        }
        ExprKind::List(items) => {
            for i in items {
                collect_lits(i, out);
            }
        }
        ExprKind::Map(entries) => {
            for (k, v) in entries {
                collect_lits(k, out);
                collect_lits(v, out);
            }
        }
        ExprKind::Call(_, args) => {
            for a in args {
                collect_lits(a, out);
            }
        }
        _ => {}
    }
}

pub(super) fn collect_lits_block<'a>(stmts: &[Stmt<'a>], out: &mut HashMap<String, usize>) {
    for s in stmts {
        match s {
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Let { expr, .. } | Stmt::Set { expr, .. } | Stmt::Call { expr, .. } => collect_lits(expr, out),
            Stmt::Return { expr: Some(e), .. } => collect_lits(e, out),
            Stmt::Return { expr: None, .. } => {}
            Stmt::If { cond, then, els, .. } => {
                collect_lits(cond, out);
                collect_lits_block(then, out);
                collect_lits_block(els, out);
            }
            Stmt::While { cond, body, .. } => {
                collect_lits(cond, out);
                collect_lits_block(body, out);
            }
            Stmt::IfLet { expr, then, els, .. } => {
                collect_lits(expr, out);
                collect_lits_block(then, out);
                collect_lits_block(els, out);
            }
            Stmt::Par { lo, hi, body, .. } => {
                collect_lits(lo, out);
                collect_lits(hi, out);
                collect_lits_block(body, out);
            }
        }
    }
}

pub(super) fn is_concat(e: &Expr<'_>) -> bool {
    matches!(e.kind, ExprKind::Binary(BinOp::Add, _, _))
}

/// Any read of a name means another value may hold the same buffer, so the
/// name stops being a proved sole owner.
pub(super) fn note_reads<'a>(e: &Expr<'a>, state: &mut HashMap<&'a str, bool>) {
    match &e.kind {
        ExprKind::Ident(n) => {
            state.insert(n, false);
        }
        ExprKind::Unary(_, inner) => note_reads(inner, state),
        ExprKind::Binary(_, l, r) => {
            note_reads(l, state);
            note_reads(r, state);
        }
        ExprKind::List(items) => {
            for i in items {
                note_reads(i, state);
            }
        }
        ExprKind::Map(entries) => {
            for (k, v) in entries {
                note_reads(k, state);
                note_reads(v, state);
            }
        }
        ExprKind::Call(_, args) => {
            for a in args {
                note_reads(a, state);
            }
        }
        _ => {}
    }
}

/// Walk a block recording which `s = s + x` sites may grow in place.
///
/// `state[name]` is true when the variable is known to be the only holder of
/// its buffer: it was produced by a concatenation and has not been read since.
/// Loops are analysed to a fixpoint, because the state at the end of the body
/// is the state at the start of the next iteration.
pub(super) fn analyze_block<'a>(stmts: &[Stmt<'a>], state: &mut HashMap<&'a str, bool>, grow: &mut HashSet<usize>) {
    for s in stmts {
        match s {
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
            Stmt::Let { name, expr, .. } => {
                note_reads(expr, state);
                state.insert(name, is_concat(expr));
            }
            Stmt::Set { name, expr, .. } => {
                let self_append = match &expr.kind {
                    ExprKind::Binary(BinOp::Add, l, r) => match &l.kind {
                        ExprKind::Ident(base) if base == name => Some(r),
                        _ => None,
                    },
                    _ => None,
                };
                match self_append {
                    Some(r) => {
                        if state.get(name).copied().unwrap_or(false) {
                            grow.insert(s as *const Stmt as usize);
                        }
                        note_reads(r, state);
                        state.insert(name, true);
                    }
                    None => {
                        note_reads(expr, state);
                        state.insert(name, false);
                    }
                }
            }
            Stmt::While { cond, body, .. } => {
                for _ in 0..8 {
                    let before = state.clone();
                    note_reads(cond, state);
                    analyze_block(body, state, grow);
                    if *state == before {
                        break;
                    }
                }
            }
            Stmt::If { cond, then, els, .. } => {
                note_reads(cond, state);
                let mut a = state.clone();
                analyze_block(then, &mut a, grow);
                let mut b = state.clone();
                analyze_block(els, &mut b, grow);
                let mut merged: HashMap<&str, bool> = HashMap::new();
                for (k, v) in &a {
                    merged.insert(k, *v && b.get(k).copied().unwrap_or(false));
                }
                for k in b.keys() {
                    merged.entry(k).or_insert(false);
                }
                *state = merged;
            }
            Stmt::Call { expr, .. } => note_reads(expr, state),
            Stmt::Par { lo, hi, body, .. } => {
                note_reads(lo, state);
                note_reads(hi, state);
                analyze_block(body, state, grow);
            }
            Stmt::Return { expr: Some(e), .. } => note_reads(e, state),
            Stmt::Return { expr: None, .. } => {}
            Stmt::IfLet { .. } => {}
        }
    }
}

/// Names the C compiler will not accept as identifiers. midad names are emitted
/// verbatim, so a program that calls a variable `short` or `int` compiles in
/// the interpreter and cannot compile here; it is refused by name instead.
pub(super) const C_KEYWORDS: &[&str] = &[
    "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else", "enum",
    "extern", "float", "for", "goto", "if", "inline", "int", "long", "register", "restrict", "return",
    "short", "signed", "sizeof", "static", "struct", "switch", "typedef", "union", "unsigned", "void",
    "volatile", "while", "free", "malloc", "calloc", "realloc", "printf", "main", "pthread_create",
    "pthread_join", "pthread_t", "size_t", "NULL",
];

/// The C name for a user function. `main` is the C entry point and a keyword
/// cannot be an identifier, so those are prefixed rather than refused: a
/// program's function names are its own, and `function main()` is the example
/// the language documents. Locals keep their names (a keyword there is refused
/// with a clear message, since renaming a local is a local edit).
pub(super) fn c_fn_name(name: &str) -> String {
    if name == "main" || C_KEYWORDS.contains(&name) {
        format!("mxf_{name}")
    } else {
        name.to_string()
    }
}

pub(super) fn check_c_names<'a>(stmts: &[Stmt<'a>], names: &mut HashSet<&'a str>) {
    fn expr<'a>(e: &Expr<'a>, names: &mut HashSet<&'a str>) {
        match &e.kind {
            ExprKind::Ident(n) => {
                names.insert(n);
            }
            ExprKind::Unary(_, i) | ExprKind::Try(i) => expr(i, names),
            ExprKind::Binary(_, l, r) => {
                expr(l, names);
                expr(r, names);
            }
            ExprKind::List(items) => {
                for i in items {
                    expr(i, names);
                }
            }
            ExprKind::Map(entries) => {
                for (k, v) in entries {
                    expr(k, names);
                    expr(v, names);
                }
            }
            ExprKind::Call(_, args) => {
                for a in args {
                    expr(a, names);
                }
            }
            _ => {}
        }
    }
    for s in stmts {
        match s {
            Stmt::Let { name, expr: e, .. } | Stmt::Set { name, expr: e, .. } => {
                names.insert(name);
                expr(e, names);
            }
            Stmt::Return { expr: Some(e), .. } => expr(e, names),
            Stmt::Call { expr: e, .. } => expr(e, names),
            Stmt::If { cond, then, els, .. } => {
                expr(cond, names);
                check_c_names(then, names);
                check_c_names(els, names);
            }
            Stmt::While { cond, body, .. } => {
                expr(cond, names);
                check_c_names(body, names);
            }
            Stmt::IfLet { name, expr: e, then, els, .. } => {
                names.insert(name);
                expr(e, names);
                check_c_names(then, names);
                check_c_names(els, names);
            }
            Stmt::Par { var, lo, hi, acc, body, .. } => {
                names.insert(var);
                names.insert(acc);
                expr(lo, names);
                expr(hi, names);
                check_c_names(body, names);
            }
            _ => {}
        }
    }
}

pub(super) fn c_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\{:03o}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}
