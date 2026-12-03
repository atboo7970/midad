//! A small bytecode executor for the common shape of midad code.
//!
//! The tree walker stays the interpreter of record. This module compiles a
//! block only when every statement in it falls inside a deliberately small
//! subset, and the caller runs the tree walker exactly as before otherwise, so
//! the fast path is an optimisation and never a second language definition.
//!
//! What the subset allows:
//! - `let` at the top level of the block (these become slots);
//! - `set` to those slots, at any depth;
//! - `while`, `if`/`else` with blocks that declare nothing;
//! - expressions of literals, slot reads, unary and binary operators, and calls.
//!
//! Anything else, including a `let` inside a loop body or an assignment to a
//! state variable, makes the compiler refuse the block, and the tree walker
//! runs it. Both paths produce the same values, which is what the tests check.

use crate::ast::{BinOp, Expr, ExprKind, Span, Stmt, UnOp};
use crate::runtime::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Instr {
    PushK(u32),
    Load(u16),
    Store(u16),
    Pop,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Neg,
    Not,
    Jump(u32),
    JumpIfFalse(u32),
    JumpIfTrue(u32),
    /// Call a function or builtin by name with `argc` arguments on the stack.
    Call(u32, u8),
    /// One unit of fuel, carrying the span used for errors.
    Tick(u32),
}

/// A compiled block. `slots` names the variables the block declares, in order.
pub struct Program<'a> {
    pub code: Vec<Instr>,
    pub consts: Vec<Value>,
    pub calls: Vec<&'a str>,
    pub spans: Vec<Span>,
    pub slots: Vec<&'a str>,
}

/// Builtins the fast path may call: pure, answered by the builtin dispatcher,
/// and with no special meaning in the tree walker.
const BUILTINS: &[&str] = &[
    "print", "str", "len", "int", "float", "type_of",
    "split", "join", "upper", "lower", "replace", "trim", "chars",
    "contains", "starts_with", "ends_with",
    "at", "get", "keys", "has",
    "json.stringify", "json.parse", "json.get",
    "abs", "min", "max",
];

struct Compiler<'a> {
    code: Vec<Instr>,
    consts: Vec<Value>,
    calls: Vec<&'a str>,
    spans: Vec<Span>,
    slots: Vec<&'a str>,
}

/// Refusal: the block is not in the subset, so the tree walker should run it.
struct No;

type C<T> = Result<T, No>;

impl<'a> Compiler<'a> {
    fn k(&mut self, v: Value) -> u32 {
        self.consts.push(v);
        (self.consts.len() - 1) as u32
    }

    fn span(&mut self, s: Span) -> u32 {
        self.spans.push(s);
        (self.spans.len() - 1) as u32
    }

    fn slot(&self, name: &str) -> Option<u16> {
        self.slots.iter().position(|n| *n == name).map(|i| i as u16)
    }

    /// Compile a statement list. `top` allows `let`; nested blocks do not, so
    /// that a loop body never re-declares a slot.
    fn block(&mut self, body: &'a [Stmt<'a>], top: bool) -> C<()> {
        for s in body {
            match s {
                Stmt::Let { name, expr, span, .. } if top => {
                    let at = self.span(*span);
                    self.code.push(Instr::Tick(at));
                    self.expr(expr)?;
                    if self.slot(name).is_none() {
                        self.slots.push(name);
                    }
                    let idx = self.slot(name).ok_or(No)?;
                    self.code.push(Instr::Store(idx));
                }
                Stmt::Set { name, expr, span } => {
                    let at = self.span(*span);
                    self.code.push(Instr::Tick(at));
                    self.expr(expr)?;
                    let idx = self.slot(name).ok_or(No)?;
                    self.code.push(Instr::Store(idx));
                }
                Stmt::If { cond, then, els, span } => {
                    let at = self.span(*span);
                    self.code.push(Instr::Tick(at));
                    self.expr(cond)?;
                    let jf = self.code.len();
                    self.code.push(Instr::JumpIfFalse(0));
                    self.block(then, false)?;
                    let jend = self.code.len();
                    self.code.push(Instr::Jump(0));
                    let else_at = self.code.len() as u32;
                    self.code[jf] = Instr::JumpIfFalse(else_at);
                    self.block(els, false)?;
                    let end = self.code.len() as u32;
                    self.code[jend] = Instr::Jump(end);
                }
                Stmt::While { cond, body, span } => {
                    let at = self.span(*span);
                    let start = self.code.len() as u32;
                    self.code.push(Instr::Tick(at));
                    self.expr(cond)?;
                    let jf = self.code.len();
                    self.code.push(Instr::JumpIfFalse(0));
                    self.block(body, false)?;
                    self.code.push(Instr::Jump(start));
                    let end = self.code.len() as u32;
                    self.code[jf] = Instr::JumpIfFalse(end);
                }
                Stmt::Call { expr, span } => {
                    let at = self.span(*span);
                    self.code.push(Instr::Tick(at));
                    self.expr(expr)?;
                    self.code.push(Instr::Pop);
                }
                // `return`, `par`, `if let` and anything newer: leave it to the
                // tree walker rather than teach this executor every feature.
                _ => return Err(No),
            }
        }
        Ok(())
    }

    fn expr(&mut self, e: &'a Expr<'a>) -> C<()> {
        match &e.kind {
            ExprKind::Int(i) => {
                let k = self.k(Value::Int(*i));
                self.code.push(Instr::PushK(k));
            }
            ExprKind::Float(f) => {
                let k = self.k(Value::Float(*f));
                self.code.push(Instr::PushK(k));
            }
            ExprKind::Bool(b) => {
                let k = self.k(Value::Bool(*b));
                self.code.push(Instr::PushK(k));
            }
            ExprKind::Str(s) => {
                let k = self.k(Value::Str(s.clone()));
                self.code.push(Instr::PushK(k));
            }
            ExprKind::Ident(n) => {
                let idx = self.slot(n).ok_or(No)?;
                self.code.push(Instr::Load(idx));
            }
            ExprKind::Unary(op, inner) => {
                self.expr(inner)?;
                self.code.push(match op {
                    UnOp::Neg => Instr::Neg,
                    UnOp::Not => Instr::Not,
                });
            }
            ExprKind::Binary(BinOp::And, l, r) => {
                self.expr(l)?;
                let jf = self.code.len();
                self.code.push(Instr::JumpIfFalse(0));
                self.expr(r)?;
                let end = self.code.len() as u32;
                self.code[jf] = Instr::JumpIfFalse(end);
            }
            ExprKind::Binary(BinOp::Or, l, r) => {
                self.expr(l)?;
                let jt = self.code.len();
                self.code.push(Instr::JumpIfTrue(0));
                self.expr(r)?;
                let end = self.code.len() as u32;
                self.code[jt] = Instr::JumpIfTrue(end);
            }
            ExprKind::Binary(op, l, r) => {
                self.expr(l)?;
                self.expr(r)?;
                self.code.push(match op {
                    BinOp::Add => Instr::Add,
                    BinOp::Sub => Instr::Sub,
                    BinOp::Mul => Instr::Mul,
                    BinOp::Div => Instr::Div,
                    BinOp::Rem => Instr::Rem,
                    BinOp::Eq => Instr::Eq,
                    BinOp::Ne => Instr::Ne,
                    BinOp::Lt => Instr::Lt,
                    BinOp::Le => Instr::Le,
                    BinOp::Gt => Instr::Gt,
                    BinOp::Ge => Instr::Ge,
                    BinOp::And | BinOp::Or => return Err(No),
                });
            }
            ExprKind::Call(name, args) => {
                // Only calls that the builtin dispatcher answers directly. A
                // user function, or a call the tree walker treats specially
                // (`html`, `push`/`put` in-place mutation), sends the block back
                // to the tree walker rather than risk a different meaning.
                if !BUILTINS.contains(name) {
                    return Err(No);
                }
                for a in args {
                    self.expr(a)?;
                }
                self.calls.push(name);
                let idx = (self.calls.len() - 1) as u32;
                self.code.push(Instr::Call(idx, args.len() as u8));
            }
            // Options, lists, maps, `?` and `None` stay with the tree walker.
            _ => return Err(No),
        }
        Ok(())
    }
}

/// Compile a block, or `None` when it is outside the subset.
pub fn compile<'a>(body: &'a [Stmt<'a>]) -> Option<Program<'a>> {
    let mut c = Compiler { code: Vec::new(), consts: Vec::new(), calls: Vec::new(), spans: Vec::new(), slots: Vec::new() };
    c.block(body, true).ok()?;
    Some(Program { code: c.code, consts: c.consts, calls: c.calls, spans: c.spans, slots: c.slots })
}
