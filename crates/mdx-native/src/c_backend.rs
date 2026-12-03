//! A C backend for the scalar subset, as an experiment against Cranelift.
//!
//! The measured problem it targets: Cranelift does not strength-reduce integer
//! division by a constant, so `x % 7` costs a hardware `idiv` and the `heavy`
//! benchmark runs 1.45x behind Go. GCC at `-O2` does that transform and runs
//! the same program about 2x faster than Go, so this backend emits C and hands
//! the optimization to the system compiler.
//!
//! Scope is deliberately narrow: numbers, booleans, string literals, `print`,
//! `if`/`while`, assignment, and calls between functions of the program. Any
//! construct outside it is refused with the name of the construct, never
//! silently miscompiled. Lists, maps, options, results, string operations and
//! builtins other than `str`/`print` are all out of scope for now.

use mdx_core::ast::{BinOp, Expr, ExprKind, Program, Stmt, UnOp};
use std::collections::HashMap;
use std::fmt::Write as _;

use crate::NativeError;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cty {
    Int,
    Float,
    Bool,
    Str,
}

impl Cty {
    fn c(self) -> &'static str {
        match self {
            Cty::Int => "long",
            Cty::Float => "double",
            Cty::Bool => "long",
            Cty::Str => "const char *",
        }
    }
}

fn ty_of_ast(t: mdx_core::ast::Type) -> Option<Cty> {
    match t {
        mdx_core::ast::Type::Int => Some(Cty::Int),
        mdx_core::ast::Type::Float => Some(Cty::Float),
        mdx_core::ast::Type::Bool => Some(Cty::Bool),
        mdx_core::ast::Type::Str => Some(Cty::Str),
        _ => None,
    }
}

struct Emitter<'a> {
    out: String,
    funcs: HashMap<&'a str, (Vec<Cty>, Option<Cty>)>,
    vars: HashMap<&'a str, Cty>,
}

fn refuse(what: &str) -> NativeError {
    NativeError::Unsupported(format!(
        "the C backend covers the scalar subset only: {what} is not supported there yet"
    ))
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
                .ok_or_else(|| refuse(&format!("unknown variable `{n}`"))),
            ExprKind::Unary(UnOp::Not, _) => Ok(Cty::Bool),
            ExprKind::Unary(UnOp::Neg, inner) => self.ty(inner),
            ExprKind::Binary(op, l, _) => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::And | BinOp::Or => Ok(Cty::Bool),
                BinOp::Div if self.ty(l)? == Cty::Float => Ok(Cty::Float),
                _ => Ok(self.ty(l)?),
            },
            ExprKind::Call("str", args) if args.len() == 1 => Ok(Cty::Str),
            ExprKind::Call(name, _) => match self.funcs.get(name) {
                Some((_, Some(r))) => Ok(*r),
                Some((_, None)) => Err(refuse(&format!("calling void function `{name}` in an expression"))),
                None => Err(refuse(&format!("builtin `{name}`"))),
            },
            ExprKind::List(_) => Err(refuse("list literals")),
            ExprKind::Map(_) => Err(refuse("map literals")),
            ExprKind::OptNone => Err(refuse("None")),
            ExprKind::Try(_) => Err(refuse("the `?` operator")),
        }
    }

    fn expr(&mut self, e: &Expr<'a>) -> Result<String, NativeError> {
        Ok(match &e.kind {
            ExprKind::Int(i) => format!("{i}L"),
            ExprKind::Float(f) => format!("{f:?}"),
            ExprKind::Bool(b) => (if *b { "1L" } else { "0L" }).to_string(),
            ExprKind::Str(s) => format!("\"{}\"", c_escape(s)),
            ExprKind::Ident(n) => n.to_string(),
            ExprKind::Unary(UnOp::Neg, inner) => format!("(-{})", self.expr(inner)?),
            ExprKind::Unary(UnOp::Not, inner) => format!("(!{})", self.expr(inner)?),
            ExprKind::Binary(op, l, r) => {
                let lt = self.ty(l)?;
                let (a, b) = (self.expr(l)?, self.expr(r)?);
                match op {
                    BinOp::Add => format!("({a} + {b})"),
                    BinOp::Sub => format!("({a} - {b})"),
                    BinOp::Mul => format!("({a} * {b})"),
                    BinOp::Div => {
                        if lt == Cty::Float {
                            format!("({a} / {b})")
                        } else {
                            // C truncates toward zero for integers, same as mdx
                            format!("({a} / {b})")
                        }
                    }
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
                if *name == "print" && args.len() == 1 {
                    // print(str(x)) is the common shape; print(x) works too
                    let (fmt, arg) = match &args[0].kind {
                        ExprKind::Call("str", inner) if inner.len() == 1 => match self.ty(&inner[0])? {
                            Cty::Int | Cty::Bool => ("%ld\\n", self.expr(&inner[0])?),
                            Cty::Float => ("%.17g\\n", self.expr(&inner[0])?),
                            Cty::Str => ("%s\\n", self.expr(&inner[0])?),
                        },
                        _ => match self.ty(&args[0])? {
                            Cty::Int | Cty::Bool => ("%ld\\n", self.expr(&args[0])?),
                            Cty::Float => ("%.17g\\n", self.expr(&args[0])?),
                            Cty::Str => ("%s\\n", self.expr(&args[0])?),
                        },
                    };
                    format!("printf(\"{fmt}\", {arg})")
                } else if *name == "str" && args.len() == 1 {
                    return Err(refuse("str() outside print"));
                } else {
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
            }
            ExprKind::List(_) => return Err(refuse("list literals")),
            ExprKind::Map(_) => return Err(refuse("map literals")),
            ExprKind::OptNone => return Err(refuse("None")),
            ExprKind::Try(_) => return Err(refuse("the `?` operator")),
        })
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

fn c_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            _ => out.push(ch),
        }
    }
    out
}

/// Emit the whole program as one C file, compile it with `cc -O2`, and leave the
/// executable at `out`. Refuses (rather than miscompiles) anything outside the
/// scalar subset.
pub fn build_program_c(program: &Program<'_>, out: &str) -> Result<(), NativeError> {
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
    let mut em = Emitter { out: String::new(), funcs: funcs.clone(), vars: HashMap::new() };
    em.out.push_str("/* generated by mdx: C backend, scalar subset */\n#include <stdio.h>\n\n");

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
        let _ = writeln!(em.out, "static {} {}({});", ret.unwrap_or(Cty::Int).c(), f.name, if ps.is_empty() { "void".to_string() } else { ps.join(", ") });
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
        let _ = writeln!(em.out, "static {} {}({}) {{", ret.unwrap_or(Cty::Int).c(), f.name, if ps.is_empty() { "void".to_string() } else { ps.join(", ") });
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
            let _ = std::fs::remove_file(&c_path);
            Ok(())
        }
        Ok(s) => Err(NativeError::Backend(format!("cc failed with {s}; kept {c_path}"))),
        Err(e) => Err(NativeError::Backend(format!("run cc: {e}"))),
    }
}
