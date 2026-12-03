//! A C backend: emit the typed subset as C and let an optimizing compiler do
//! the instruction selection.
//!
//! The measured problem it targets: Cranelift does not strength-reduce integer
//! division by a constant, so `x % 7` costs a hardware `idiv` and the `heavy`
//! benchmark runs 1.45x behind Go. GCC at `-O2` does that transform and runs
//! the same program about 2x faster than Go.
//!
//! Coverage: numbers, booleans, strings, lists, maps, `print`, `if`/`while`,
//! assignment, calls between functions, and the builtins `len`, `str`, `int`,
//! `float`, `split`, `join`, `push`, `at`, `put`, `get`, `keys`, `json_get` and
//! `unwrap_or`. Options, results, `?`, `if let`, `state` blocks, routes and
//! commands are refused by name, never silently miscompiled.
//!
//! Runtime values inside collections are a tagged `MxVal`; scalars stay plain
//! C types (`long`, `double`, `MxStr *`) so the numeric benchmarks keep the
//! straight-line code the C compiler optimizes.

use mdx_core::ast::{BinOp, Expr, ExprKind, Program, Stmt, UnOp};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::NativeError;

const RUNTIME: &str = include_str!("c_runtime.h");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cty {
    Int,
    Float,
    Bool,
    Str,
    List,
    Map,
    Val,
}

impl Cty {
    fn c(self) -> &'static str {
        match self {
            Cty::Int => "long",
            Cty::Float => "double",
            Cty::Bool => "long",
            Cty::Str => "MxStr *",
            Cty::List => "MxList *",
            Cty::Map => "MxMap *",
            Cty::Val => "MxVal",
        }
    }
}

fn ty_of_ast(t: mdx_core::ast::Type) -> Option<Cty> {
    match t {
        mdx_core::ast::Type::Int => Some(Cty::Int),
        mdx_core::ast::Type::Float => Some(Cty::Float),
        mdx_core::ast::Type::Bool => Some(Cty::Bool),
        mdx_core::ast::Type::Str => Some(Cty::Str),
        mdx_core::ast::Type::List => Some(Cty::List),
        mdx_core::ast::Type::Map => Some(Cty::Map),
        _ => None,
    }
}

struct Emitter<'a> {
    out: String,
    /// Emit checked integer arithmetic (`MDX_C_CHECKS=1`). Measured, not free.
    checks: bool,
    funcs: HashMap<&'a str, (Vec<Cty>, Option<Cty>)>,
    vars: HashMap<&'a str, Cty>,
    /// `Set` statements (keyed by their address) that may append in place:
    /// `s = s + x` where a whole-function analysis proves `s` is the only
    /// holder of its buffer at that point. Any other read of `s` clears the
    /// proof, so `let t = s; s = s + "x";` keeps `t`'s value intact.
    grow: HashSet<usize>,
}

fn refuse(what: &str) -> NativeError {
    NativeError::Unsupported(format!(
        "the C backend does not cover this yet: {what} is not supported there"
    ))
}

/// Wrap a scalar C expression as an `MxVal` for storage in a collection.
fn to_val(t: Cty, code: &str) -> String {
    match t {
        Cty::Int => format!("mx_int({code})"),
        Cty::Bool => format!("mx_bool({code})"),
        Cty::Float => format!("mx_float({code})"),
        Cty::Str => format!("mx_str({code})"),
        Cty::List => format!("mx_list_val({code})"),
        Cty::Map => format!("mx_map_val({code})"),
        Cty::Val => code.to_string(),
    }
}

impl<'a> Emitter<'a> {
    fn ty(&self, e: &Expr<'a>) -> Result<Cty, NativeError> {
        match &e.kind {
            ExprKind::Int(_) => Ok(Cty::Int),
            ExprKind::Float(_) => Ok(Cty::Float),
            ExprKind::Bool(_) => Ok(Cty::Bool),
            ExprKind::Str(_) => Ok(Cty::Str),
            ExprKind::Ident(n) => self
                .vars
                .get(n)
                .copied()
                .ok_or_else(|| {
                    refuse(&format!(
                        "variable `{n}` (it is not a local, and `state` blocks and `ai` blocks are not covered)"
                    ))
                }),
            ExprKind::Unary(UnOp::Not, _) => Ok(Cty::Bool),
            ExprKind::Unary(UnOp::Neg, inner) => self.ty(inner),
            ExprKind::Binary(op, l, _) => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::And | BinOp::Or => Ok(Cty::Bool),
                BinOp::Div if self.ty(l)? == Cty::Float => Ok(Cty::Float),
                _ => Ok(self.ty(l)?),
            },
            ExprKind::List(_) => Ok(Cty::List),
            ExprKind::Map(_) => Ok(Cty::Map),
            ExprKind::OptNone => Ok(Cty::Val),
            ExprKind::Try(_) => Err(refuse("the `?` operator")),
            ExprKind::Call(name, args) => {
                if let Some(t) = self.builtin_ty(name, args)? {
                    return Ok(t);
                }
                match self.funcs.get(name) {
                    Some((_, Some(r))) => Ok(*r),
                    Some((_, None)) => Err(refuse(&format!("calling void function `{name}` in an expression"))),
                    None => Err(refuse(&format!("builtin `{name}`"))),
                }
            }
        }
    }

    /// Result type of a builtin, or `None` when `name` is not a builtin we cover.
    fn builtin_ty(&self, name: &str, args: &[Expr<'a>]) -> Result<Option<Cty>, NativeError> {
        let t = match (name, args.len()) {
            ("print", _) => return Ok(None),
            ("len", 1) => Cty::Int,
            ("str", 1) => Cty::Str,
            ("int", 1) => Cty::Int,
            ("float", 1) => Cty::Float,
            ("split", 2) => Cty::List,
            ("join", 2) => Cty::Str,
            ("push", 2) => Cty::List,
            ("at", 2) => Cty::Val,
            ("put", 3) => Cty::Map,
            ("get", 2) => Cty::Val,
            ("keys", 1) => Cty::List,
            ("json_get", 2) => Cty::Val,
            ("unwrap_or", 2) => self.ty(&args[1])?,
            _ => return Ok(None),
        };
        Ok(Some(t))
    }

    fn expr(&mut self, e: &Expr<'a>) -> Result<String, NativeError> {
        Ok(match &e.kind {
            ExprKind::Int(i) => format!("{i}L"),
            ExprKind::Float(f) => format!("{f:?}"),
            ExprKind::Bool(b) => (if *b { "1L" } else { "0L" }).to_string(),
            ExprKind::Str(s) => {
                format!("(&(MxStr){{{}, {}, (char *)\"{}\", 0}})", s.len(), s.len(), c_escape(s))
            }
            ExprKind::Ident(n) => n.to_string(),
            ExprKind::OptNone => "mx_none()".to_string(),
            ExprKind::Unary(UnOp::Neg, inner) => format!("(-{})", self.expr(inner)?),
            ExprKind::Unary(UnOp::Not, inner) => format!("(!{})", self.expr(inner)?),
            ExprKind::List(items) => {
                if items.is_empty() {
                    "mx_list_new()".to_string()
                } else {
                    let mut vals = Vec::new();
                    for it in items {
                        let t = self.ty(it)?;
                        let v = self.expr(it)?;
                        vals.push(to_val(t, &v));
                    }
                    format!("mx_list_lit({}, (MxVal[]){{{}}})", vals.len(), vals.join(", "))
                }
            }
            ExprKind::Map(entries) => {
                if entries.is_empty() {
                    "mx_map_new()".to_string()
                } else {
                    let mut ks = Vec::new();
                    let mut vs = Vec::new();
                    for (k, v) in entries {
                        if self.ty(k)? != Cty::Str {
                            return Err(refuse("a map key that is not a string"));
                        }
                        ks.push(self.expr(k)?);
                        let vt = self.ty(v)?;
                        let vc = self.expr(v)?;
                        vs.push(to_val(vt, &vc));
                    }
                    format!(
                        "mx_map_lit({}, (MxStr *[]){{{}}}, (MxVal[]){{{}}})",
                        ks.len(),
                        ks.join(", "),
                        vs.join(", ")
                    )
                }
            }
            ExprKind::Binary(op, l, r) => {
                let lt = self.ty(l)?;
                let (a, b) = (self.expr(l)?, self.expr(r)?);
                match op {
                    BinOp::Add if lt == Cty::Str => format!("mx_concat({a}, {b})"),
                    BinOp::Eq if lt == Cty::Str => format!("(mx_streq({a}, {b}))"),
                    BinOp::Ne if lt == Cty::Str => format!("(!mx_streq({a}, {b}))"),
                    BinOp::Add if self.checks && lt != Cty::Float => format!("mx_chk_add({a}, {b})"),
                    BinOp::Sub if self.checks && lt != Cty::Float => format!("mx_chk_sub({a}, {b})"),
                    BinOp::Mul if self.checks && lt != Cty::Float => format!("mx_chk_mul({a}, {b})"),
                    BinOp::Div if self.checks && lt != Cty::Float => format!("mx_chk_div({a}, {b})"),
                    BinOp::Rem if self.checks && lt != Cty::Float => format!("mx_chk_rem({a}, {b})"),
                    BinOp::Add => format!("({a} + {b})"),
                    BinOp::Sub => format!("({a} - {b})"),
                    BinOp::Mul => format!("({a} * {b})"),
                    BinOp::Div => format!("({a} / {b})"),
                    BinOp::Rem => format!("({a} % {b})"),
                    BinOp::Eq => format!("({a} == {b})"),
                    BinOp::Ne => format!("({a} != {b})"),
                    BinOp::Lt => format!("({a} < {b})"),
                    BinOp::Le => format!("({a} <= {b})"),
                    BinOp::Gt => format!("({a} > {b})"),
                    BinOp::Ge => format!("({a} >= {b})"),
                    BinOp::And => format!("({a} && {b})"),
                    BinOp::Or => format!("({a} || {b})"),
                }
            }
            ExprKind::Call(name, args) => {
                if *name == "print" {
                    if args.len() != 1 {
                        return Err(refuse("print with more than one argument"));
                    }
                    let t = self.ty(&args[0])?;
                    let v = self.expr(&args[0])?;
                    return Ok(match t {
                        Cty::Int | Cty::Bool => format!("printf(\"%ld\\n\", {v})"),
                        Cty::Float => format!("printf(\"%.17g\\n\", {v})"),
                        Cty::Str => format!("printf(\"%s\\n\", {v}->p)"),
                        _ => format!("(mx_print_val({v}), putchar('\\n'))"),
                    });
                }
                if let Some(t) = self.builtin_ty(name, args)? {
                    return self.builtin_expr(name, args, t);
                }
                let (params, _) = self
                    .funcs
                    .get(name)
                    .ok_or_else(|| refuse(&format!("builtin `{name}`")))?
                    .clone();
                if params.len() != args.len() {
                    return Err(refuse(&format!("arity mismatch calling `{name}`")));
                }
                let mut vals = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    let at = self.ty(a)?;
                    if at != params[i] {
                        return Err(refuse(&format!("argument {i} of `{name}` has the wrong type")));
                    }
                    vals.push(self.expr(a)?);
                }
                format!("{name}({})", vals.join(", "))
            }
            ExprKind::Try(_) => return Err(refuse("the `?` operator")),
        })
    }

    fn builtin_expr(&mut self, name: &str, args: &[Expr<'a>], result: Cty) -> Result<String, NativeError> {
        let _ = result;
        Ok(match name {
            "len" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                match t {
                    Cty::Str | Cty::List | Cty::Map => format!("({v}->len)"),
                    Cty::Val => format!("mx_len_val({v})"),
                    _ => return Err(refuse("len() of a number")),
                }
            }
            "str" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                match t {
                    Cty::Str => v,
                    Cty::Int | Cty::Bool => format!("mx_of_long({v})"),
                    Cty::Float => format!("mx_of_double({v})"),
                    _ => format!("mx_to_str({v})"),
                }
            }
            "int" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                match t {
                    Cty::Str => format!("mx_parse_long({v})"),
                    Cty::Int | Cty::Bool => v,
                    Cty::Float => format!("((long)({v}))"),
                    _ => format!("mx_as_long({v})"),
                }
            }
            "float" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                match t {
                    Cty::Str => format!("mx_parse_double({v})"),
                    Cty::Float => v,
                    Cty::Int | Cty::Bool => format!("((double)({v}))"),
                    _ => format!("mx_as_double({v})"),
                }
            }
            "split" => {
                self.require(args, 0, Cty::Str, "split")?;
                self.require(args, 1, Cty::Str, "split")?;
                format!("mx_split({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            "join" => {
                self.require(args, 0, Cty::List, "join")?;
                self.require(args, 1, Cty::Str, "join")?;
                format!("mx_join({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            "push" => {
                self.require(args, 0, Cty::List, "push")?;
                let vt = self.ty(&args[1])?;
                let v = self.expr(&args[1])?;
                format!("mx_push({}, {})", self.expr(&args[0])?, to_val(vt, &v))
            }
            "at" => {
                self.require(args, 0, Cty::List, "at")?;
                format!("mx_at({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            "put" => {
                self.require(args, 0, Cty::Map, "put")?;
                self.require(args, 1, Cty::Str, "put")?;
                let vt = self.ty(&args[2])?;
                let v = self.expr(&args[2])?;
                format!("mx_put({}, {}, {})", self.expr(&args[0])?, self.expr(&args[1])?, to_val(vt, &v))
            }
            "get" => {
                self.require(args, 0, Cty::Map, "get")?;
                self.require(args, 1, Cty::Str, "get")?;
                format!("mx_get({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            "keys" => {
                self.require(args, 0, Cty::Map, "keys")?;
                format!("mx_keys({})", self.expr(&args[0])?)
            }
            "json_get" => {
                self.require(args, 0, Cty::Str, "json_get")?;
                self.require(args, 1, Cty::Str, "json_get")?;
                format!("mx_json_get({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            "unwrap_or" => {
                let t = self.ty(&args[1])?;
                let (a, b) = (self.expr(&args[0])?, self.expr(&args[1])?);
                match t {
                    Cty::Str => format!("mx_unwrap_str({a}, {b})"),
                    Cty::Int | Cty::Bool => format!("mx_unwrap_long({a}, {b})"),
                    Cty::Float => format!("mx_unwrap_double({a}, {b})"),
                    _ => return Err(refuse("unwrap_or with a collection default")),
                }
            }
            other => return Err(refuse(&format!("builtin `{other}`"))),
        })
    }

    fn require(&self, args: &[Expr<'a>], idx: usize, want: Cty, what: &str) -> Result<(), NativeError> {
        let got = self.ty(&args[idx])?;
        if got != want {
            return Err(refuse(&format!("argument {} of `{what}` has the wrong type", idx + 1)));
        }
        Ok(())
    }

    fn block(&mut self, stmts: &[Stmt<'a>], indent: usize) -> Result<(), NativeError> {
        for s in stmts {
            self.stmt(s, indent)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt<'a>, indent: usize) -> Result<(), NativeError> {
        let pad = "  ".repeat(indent);
        match s {
            Stmt::Let { name, expr, .. } => {
                let t = self.ty(expr)?;
                let v = self.expr(expr)?;
                self.vars.insert(name, t);
                let _ = writeln!(self.out, "{pad}{} {name} = {v};", t.c());
            }
            Stmt::Set { name, expr, .. } => {
                let t = self.ty(expr)?;
                if self.vars.get(name) != Some(&t) {
                    return Err(refuse(&format!("assigning a different type to `{name}`")));
                }
                // `s = s + x` appends in place when the analysis proved `s` is
                // the only holder of its buffer, which turns a quadratic append
                // loop into a linear one without changing what any other
                // reference sees.
                if t == Cty::Str {
                    if let ExprKind::Binary(BinOp::Add, l, r) = &expr.kind {
                        if matches!(&l.kind, ExprKind::Ident(base) if base == name) {
                            let rv = self.expr(r)?;
                            let site = s as *const Stmt as usize;
                            let call = if self.grow.contains(&site) {
                                format!("mx_concat_own({name}, {rv})")
                            } else {
                                format!("mx_concat({name}, {rv})")
                            };
                            let _ = writeln!(self.out, "{pad}{name} = {call};");
                            return Ok(());
                        }
                    }
                }
                let v = self.expr(expr)?;
                let _ = writeln!(self.out, "{pad}{name} = {v};");
            }
            Stmt::Return { expr, .. } => match expr {
                Some(e) => {
                    let v = self.expr(e)?;
                    let _ = writeln!(self.out, "{pad}return {v};");
                }
                None => {
                    let _ = writeln!(self.out, "{pad}return;");
                }
            },
            Stmt::If { cond, then, els, .. } => {
                let c = self.expr(cond)?;
                let _ = writeln!(self.out, "{pad}if ({c}) {{");
                self.block(then, indent + 1)?;
                if els.is_empty() {
                    let _ = writeln!(self.out, "{pad}}}");
                } else {
                    let _ = writeln!(self.out, "{pad}}} else {{");
                    self.block(els, indent + 1)?;
                    let _ = writeln!(self.out, "{pad}}}");
                }
            }
            Stmt::While { cond, body, .. } => {
                let c = self.expr(cond)?;
                let _ = writeln!(self.out, "{pad}while ({c}) {{");
                self.block(body, indent + 1)?;
                let _ = writeln!(self.out, "{pad}}}");
            }
            Stmt::Call { expr, .. } => {
                let v = self.expr(expr)?;
                let _ = writeln!(self.out, "{pad}(void)({v});");
            }
            Stmt::IfLet { .. } => return Err(refuse("`if let`")),
        }
        Ok(())
    }
}

fn is_concat(e: &Expr<'_>) -> bool {
    matches!(e.kind, ExprKind::Binary(BinOp::Add, _, _))
}

/// Any read of a name means another value may hold the same buffer, so the
/// name stops being a proved sole owner.
fn note_reads<'a>(e: &Expr<'a>, state: &mut HashMap<&'a str, bool>) {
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
fn analyze_block<'a>(stmts: &[Stmt<'a>], state: &mut HashMap<&'a str, bool>, grow: &mut HashSet<usize>) {
    for s in stmts {
        match s {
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
            Stmt::Return { expr: Some(e), .. } => note_reads(e, state),
            Stmt::Return { expr: None, .. } => {}
            Stmt::IfLet { .. } => {}
        }
    }
}

fn c_escape(s: &str) -> String {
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

/// Emit the whole program as one C file, compile it with `cc -O2`, and leave the
/// executable at `out`. Refuses (rather than miscompiles) anything outside the
/// covered subset.
pub fn build_program_c(program: &Program<'_>, out: &str) -> Result<(), NativeError> {
    let checks = std::env::var_os("MDX_C_CHECKS").is_some();
    build_program_c_with(program, out, checks)
}

/// Same as [`build_program_c`], with checked arithmetic chosen explicitly
/// rather than by environment. `checks` traps on integer overflow and division
/// by zero instead of wrapping or faulting; BENCHMARKS.md measures what it costs.
pub fn build_program_c_with(program: &Program<'_>, out: &str, checks: bool) -> Result<(), NativeError> {
    let mut funcs = HashMap::new();
    for f in &program.functions {
        let mut params = Vec::new();
        for p in &f.params {
            params.push(ty_of_ast(p.1).ok_or_else(|| refuse(&format!("parameter type of `{}`", f.name)))?);
        }
        let ret = match f.ret {
            mdx_core::ast::Type::Void => None,
            t => Some(ty_of_ast(t).ok_or_else(|| refuse(&format!("return type of `{}`", f.name)))?),
        };
        funcs.insert(f.name, (params, ret));
    }
    let mut grow = HashSet::new();
    for f in &program.functions {
        let mut state: HashMap<&str, bool> = HashMap::new();
        analyze_block(&f.body, &mut state, &mut grow);
    }
    let mut state: HashMap<&str, bool> = HashMap::new();
    analyze_block(&program.exec, &mut state, &mut grow);
    let mut em = Emitter { out: String::new(), checks, funcs: funcs.clone(), vars: HashMap::new(), grow };
    em.out.push_str("/* generated by mdx: C backend */\n");
    if checks {
        em.out.push_str("#define MX_CHECKS 1\n");
    }
    em.out.push_str(RUNTIME);
    em.out.push('\n');

    // prototypes first, so functions can call each other in any order
    for f in &program.functions {
        let (params, ret) = funcs
            .get(f.name)
            .ok_or_else(|| NativeError::Backend("function missing from table".into()))?;
        let ps: Vec<String> = params
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{} {}", t.c(), f.params[i].0))
            .collect();
        let _ = writeln!(
            em.out,
            "static {} {}({});",
            ret.unwrap_or(Cty::Int).c(),
            f.name,
            if ps.is_empty() { "void".to_string() } else { ps.join(", ") }
        );
    }
    em.out.push('\n');

    for f in &program.functions {
        let (params, ret) = funcs
            .get(f.name)
            .ok_or_else(|| NativeError::Backend("function missing from table".into()))?
            .clone();
        em.vars.clear();
        let ps: Vec<String> = params
            .iter()
            .enumerate()
            .map(|(i, t)| format!("{} {}", t.c(), f.params[i].0))
            .collect();
        let _ = writeln!(
            em.out,
            "static {} {}({}) {{",
            ret.unwrap_or(Cty::Int).c(),
            f.name,
            if ps.is_empty() { "void".to_string() } else { ps.join(", ") }
        );
        for (i, p) in f.params.iter().enumerate() {
            em.vars.insert(p.0, params[i]);
        }
        em.block(&f.body, 1)?;
        if ret.is_some() {
            let _ = writeln!(em.out, "  return 0;");
        }
        em.out.push_str("}\n\n");
    }

    // the exec block becomes main
    em.vars.clear();
    em.out.push_str("int main(void) {\n");
    em.block(&program.exec, 1)?;
    em.out.push_str("  return 0;\n}\n");

    let c_path = format!("{out}.c");
    std::fs::write(&c_path, &em.out).map_err(|e| NativeError::Backend(format!("write {c_path}: {e}")))?;
    let status = std::process::Command::new("cc")
        .args(["-O2", "-fno-math-errno", &c_path, "-o", out])
        .status();
    match status {
        Ok(s) if s.success() => {
            if std::env::var_os("MDX_KEEP_C").is_none() {
                let _ = std::fs::remove_file(&c_path);
            }
            Ok(())
        }
        Ok(s) => Err(NativeError::Backend(format!("cc failed with {s}; kept {c_path}"))),
        Err(e) => Err(NativeError::Backend(format!("run cc: {e}"))),
    }
}
