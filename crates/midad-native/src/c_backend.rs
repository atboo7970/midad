//! A C backend: emit the typed subset as C and let an optimizing compiler do
//! the instruction selection.
//!
//! The measured problem it targets: Cranelift does not strength-reduce integer
//! division by a constant, so `x % 7` costs a hardware `idiv` and the `heavy`
//! benchmark runs 1.45x behind Go. GCC at `-O2` does that transform and runs
//! the same program about 2x faster than Go.
//!
//! Coverage: numbers, booleans, strings, lists, maps, `print`, `if`/`while`,
//! `par` loops (pthreads), assignment, calls between functions, and the builtins `len`, `str`, `int`,
//! `float`, `split`, `join`, `push`, `at`, `put`, `get`, `keys`, `json_get` and
//! `unwrap_or`. Options, results, `?`, `if let`, `state` blocks, routes and
//! commands are refused by name, never silently miscompiled.
//!
//! Runtime values inside collections are a tagged `MxVal`; scalars stay plain
//! C types (`long`, `double`, `MxStr *`) so the numeric benchmarks keep the
//! straight-line code the C compiler optimizes.

use midad_core::ast::{BinOp, Expr, ExprKind, Program, Stmt, UnOp};
use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::NativeError;

const RUNTIME: &str = include_str!("c_runtime.h");
/// Shortest-round-trip double formatting, shared with the `--native FN` entry.
pub(crate) const FMT_F64: &str = include_str!("c_fmt.h");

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

impl Cty {
    /// Whether a value of this type is a reference-counted heap object.
    fn heap(self) -> bool {
        matches!(self, Cty::Str | Cty::List | Cty::Map | Cty::Val)
    }
    /// Take a reference: the expression's value, with its count raised.
    fn retain(self, code: &str) -> String {
        match self {
            Cty::Str => format!("mx_rs({code})"),
            Cty::List => format!("mx_rl({code})"),
            Cty::Map => format!("mx_rm({code})"),
            Cty::Val => format!("mx_rv({code})"),
            _ => code.to_string(),
        }
    }
    /// Give a reference back (a statement, not an expression).
    fn release(self, code: &str) -> String {
        match self {
            Cty::Str => format!("mx_rel_s({code});"),
            Cty::List => format!("mx_rel_l({code});"),
            Cty::Map => format!("mx_rel_m({code});"),
            Cty::Val => format!("mx_rel_v({code});"),
            _ => String::new(),
        }
    }
    /// A returned value's reference, handed to the caller's pool.
    fn ret_wrap(self, code: &str) -> String {
        match self {
            Cty::Str => format!("mx_ret_s({code})"),
            Cty::List => format!("mx_ret_l({code})"),
            Cty::Map => format!("mx_ret_m({code})"),
            Cty::Val => format!("mx_ret_v({code})"),
            _ => code.to_string(),
        }
    }
    /// A read of a shared cell (a `state` variable) that the rest of the
    /// statement could reassign: the read keeps its own reference until the
    /// statement ends.
    fn hold(self, code: &str) -> String {
        match self {
            Cty::Str => format!("mx_hold_s({code})"),
            Cty::List => format!("mx_hold_l({code})"),
            Cty::Map => format!("mx_hold_m({code})"),
            Cty::Val => format!("mx_hold({code})"),
            _ => code.to_string(),
        }
    }
}

/// Builtins that only read their arguments and return a number or a boolean:
/// a statement made of nothing else allocates nothing, so it needs no drain.
const SCALAR_BUILTINS: &[&str] = &[
    "len", "idiv", "is_some", "is_none", "is_ok", "is_err", "has", "contains", "int_or", "float_or", "int", "float",
];

fn ty_of_ast(t: midad_core::ast::Type) -> Option<Cty> {
    match t {
        midad_core::ast::Type::Int => Some(Cty::Int),
        midad_core::ast::Type::Float => Some(Cty::Float),
        midad_core::ast::Type::Bool => Some(Cty::Bool),
        midad_core::ast::Type::Str => Some(Cty::Str),
        midad_core::ast::Type::List => Some(Cty::List),
        midad_core::ast::Type::Map => Some(Cty::Map),
        midad_core::ast::Type::Opt | midad_core::ast::Type::Res | midad_core::ast::Type::Any => Some(Cty::Val),
        _ => None,
    }
}

struct Emitter<'a> {
    out: String,
    /// Emit checked integer arithmetic (`MIDAD_C_CHECKS=1`). Measured, not free.
    checks: bool,
    funcs: HashMap<&'a str, (Vec<Cty>, Option<Cty>)>,
    vars: HashMap<&'a str, Cty>,
    /// String literals, emitted as file-scope `MxStr` objects. They must not be
    /// compound literals: a literal's `MxStr *` can outlive the block it was
    /// created in (stored in a list, a map, or an error payload), and an
    /// automatic object would dangle there.
    lits: &'a HashMap<String, usize>,
    /// `Set` statements (keyed by their address) that may append in place:
    /// `s = s + x` where a whole-function analysis proves `s` is the only
    /// holder of its buffer at that point. Any other read of `s` clears the
    /// proof, so `let t = s; s = s + "x";` keeps `t`'s value intact.
    grow: HashSet<usize>,
    /// `state` block variables: emitted as file-scope `static st_NAME` so a
    /// function and the `exec` block share one cell, the way the interpreter
    /// shares one global. `st_` keeps a state named like a C keyword spellable.
    states: &'a HashMap<&'a str, Cty>,
    /// `ai:intent` blocks. A native build has no model to call, so a call to an
    /// intent lowers to the intent's own `fallback` value, which is exactly what
    /// the interpreter returns when no model is configured. An intent with no
    /// fallback is refused by name instead of guessing.
    intents: &'a [midad_core::ast::AiIntent<'a>],
    /// The program's `html:NAME` templates. `html("NAME")` compiles one to a
    /// flat plan (crate::html::plan) and emits a concat chain over its escaped
    /// literal text and escaped hole values.
    html: &'a [midad_core::ast::HtmlTemplate<'a>],
    /// Forward declarations for the `par` worker functions, emitted before any
    /// function body so a `par` inside one can call its worker.
    par_decls: String,
    /// Worker function definitions, emitted after `main`.
    par_defs: String,
    /// `par` statement address to its worker id.
    par_ids: HashMap<usize, usize>,
    par_next: usize,
    /// Worker bodies collected while emitting, defined after `main`.
    par_work: Vec<(usize, &'a str, &'a str, Cty, &'a [Stmt<'a>])>,
    /// Counter for the temporaries an `html` call emits: its buffer, and one
    /// list and one index per template loop.
    temps: usize,
    /// Open scopes, innermost last: the reference-counted variables each one
    /// declared so far, released when the scope ends, or earlier by a `break`,
    /// `continue` or `return` that leaves it.
    scopes: Vec<Vec<(String, Cty)>>,
    /// Open loops: the name of the loop's pool mark, and the index of the scope
    /// its body opened.
    loops: Vec<(String, usize)>,
    /// Counter for block marks.
    marks: usize,
    /// The return type of the function being emitted, and whether the code
    /// being emitted is inside a function at all (`exec` and commands are
    /// `main`, which returns an int and never needs the epilogue).
    in_fn: bool,
    ret: Option<Cty>,
    /// Counter for the temporaries that pin an operand or an argument, so C
    /// evaluates it where the interpreter does (see `has_side_effects`).
    ord: usize,
    /// Expressions an enclosing binary operation or call has already pinned,
    /// keyed by address: `expr` answers the pinned name instead of re-emitting.
    bound: HashMap<usize, String>,
}

fn refuse(what: &str) -> NativeError {
    NativeError::Unsupported(format!(
        "the C backend does not cover this yet: {what} is not supported there"
    ))
}

/// Whether evaluating `e` can change something another expression can see. A
/// call is the only way to change anything (a `state` write hides inside one),
/// so a binary operation or a call whose operands are all reads keeps C's own
/// order, and one with a call in it is pinned left to right.
fn has_side_effects(e: &Expr<'_>) -> bool {
    match &e.kind {
        ExprKind::Call(..) => true,
        ExprKind::Try(inner) | ExprKind::Unary(_, inner) => has_side_effects(inner),
        ExprKind::Binary(_, l, r) => has_side_effects(l) || has_side_effects(r),
        ExprKind::List(items) => items.iter().any(has_side_effects),
        ExprKind::Map(pairs) => pairs.iter().any(|(k, v)| has_side_effects(k) || has_side_effects(v)),
        _ => false,
    }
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
                .or_else(|| self.states.get(n))
                .copied()
                .ok_or_else(|| {
                    refuse(&format!(
                        "variable `{n}` (it is not a local or a `state` variable, and `ai` blocks are not covered)"
                    ))
                }),
            ExprKind::Unary(UnOp::Not, _) => Ok(Cty::Bool),
            ExprKind::Unary(UnOp::Neg, inner) => self.ty(inner),
            ExprKind::Binary(op, l, _) => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge | BinOp::And | BinOp::Or => Ok(Cty::Bool),
                BinOp::Div => Ok(Cty::Float),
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
                if self.intents.iter().any(|i| i.name == *name) {
                    // an intent returns its declared output type; native lowers
                    // it to the fallback, which the checker already tied to it
                    return Ok(Cty::Str);
                }
                match self.funcs.get(name) {
                    Some((_, Some(r))) => Ok(*r),
                    Some((_, None)) => Err(refuse(&format!("calling void function `{name}` in an expression"))),
                    None => Err(refuse(&format!("builtin `{name}`"))),
                }
            }
        }
    }

    /// Convert an expression of type `from` into one of type `to`, where the
    /// conversion is one the runtime can make without losing information we
    /// rely on. Dynamic values (options, results, `at`, `get`) coerce to the
    /// static type their use demands.
    fn coerce(&self, from: Cty, to: Cty, code: String) -> Result<String, NativeError> {
        if from == to {
            return Ok(code);
        }
        Ok(match (from, to) {
            (Cty::Val, Cty::Int) | (Cty::Val, Cty::Bool) => format!("mx_as_long({code})"),
            (Cty::Val, Cty::Float) => format!("mx_as_double({code})"),
            (Cty::Val, Cty::Str) => format!("mx_to_str({code})"),
            (Cty::Val, Cty::List) => format!("mx_as_list({code})"),
            (Cty::Val, Cty::Map) => format!("mx_as_map({code})"),
            (Cty::Int, Cty::Val) | (Cty::Bool, Cty::Val) => format!("mx_int({code})"),
            (Cty::Float, Cty::Val) => format!("mx_float({code})"),
            (Cty::Str, Cty::Val) => format!("mx_str({code})"),
            (Cty::List, Cty::Val) => format!("mx_list_val({code})"),
            (Cty::Map, Cty::Val) => format!("mx_map_val({code})"),
            (Cty::Int, Cty::Float) | (Cty::Bool, Cty::Float) => format!("((double)({code}))"),
            (Cty::Float, Cty::Int) | (Cty::Float, Cty::Bool) => format!("((long)({code}))"),
            (Cty::Int, Cty::Str) | (Cty::Bool, Cty::Str) => format!("mx_of_long({code})"),
            (Cty::Float, Cty::Str) => format!("mx_of_double({code})"),
            _ => return Err(refuse(&format!("converting {} to {}", from.c(), to.c()))),
        })
    }

    /// Result type of a builtin, or `None` when `name` is not a builtin we cover.
    fn builtin_ty(&self, name: &str, args: &[Expr<'a>]) -> Result<Option<Cty>, NativeError> {
        let t = match (name, args.len()) {
            ("Some", 1) | ("Ok", 1) | ("Err", 1) => Cty::Val,
            ("is_some", 1) | ("is_none", 1) | ("is_ok", 1) | ("is_err", 1) => Cty::Bool,
            ("print", _) => return Ok(None),
            ("len", 1) => Cty::Int,
            ("str", 1) => Cty::Str,
            ("int", 1) => Cty::Int,
            ("int.parse", 1) | ("float.parse", 1) => Cty::Val,
            ("read_file", 1) => Cty::Val,
            ("int_or", 2) => Cty::Int,
            ("idiv", 2) => Cty::Int,
            ("float_or", 2) => Cty::Float,
            ("float", 1) => Cty::Float,
            ("html", 1) | ("html", 2) => Cty::Str,
            ("split", 2) => Cty::List,
            ("join", 2) => Cty::Str,
            ("push", 2) => Cty::List,
            ("at", 2) => Cty::Val,
            ("put", 3) => Cty::Map,
            ("get", 2) => Cty::Val,
            ("keys", 1) => Cty::List,
            ("json_get", 2) => Cty::Val,
            ("has", 2) => Cty::Bool,
            ("respond", 2) => Cty::Map,
            ("type_of", 1) => Cty::Str,
            ("upper", 1) | ("lower", 1) => Cty::Str,
            ("replace", 3) => Cty::Str,
            ("contains", 2) => Cty::Bool,
            ("chars", 1) => Cty::List,
            ("trim", 1) => Cty::Str,
            ("unwrap_or", 2) => self.ty(&args[1])?,
            _ => return Ok(None),
        };
        Ok(Some(t))
    }

    fn expr(&mut self, e: &Expr<'a>) -> Result<String, NativeError> {
        if let Some(name) = self.bound.get(&(e as *const Expr as usize)) {
            return Ok(name.clone());
        }
        Ok(match &e.kind {
            ExprKind::Int(i) => format!("{i}L"),
            ExprKind::Float(f) => format!("{f:?}"),
            ExprKind::Bool(b) => (if *b { "1L" } else { "0L" }).to_string(),
            ExprKind::Str(text) => match self.lits.get(&text.to_string()) {
                Some(i) => format!("(&mx_lit_{i})"),
                None => return Err(NativeError::Backend("string literal missing from the table".into())),
            },
            ExprKind::Ident(n) => {
                if self.vars.contains_key(n) {
                    n.to_string()
                } else if let Some(st) = self.states.get(n) {
                    st.hold(&format!("st_{n}"))
                } else {
                    return Err(refuse(&format!("variable `{n}`")));
                }
            }
            ExprKind::OptNone => "mx_none()".to_string(),
            ExprKind::Unary(UnOp::Neg, inner) => {
                let v = self.expr(inner)?;
                if self.checks && self.ty(inner)? == Cty::Int {
                    format!("mx_chk_sub(0, {v})")
                } else {
                    format!("(-{v})")
                }
            }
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
                let mut lt = self.ty(l)?;
                let rt = self.ty(r)?;
                // Left to right, the way the interpreter evaluates. `&&` and
                // `||` are already sequenced in C, and pinning them would
                // evaluate the right side when the left one decides the answer.
                let ordered = !matches!(op, BinOp::And | BinOp::Or)
                    && (has_side_effects(l) || has_side_effects(r));
                let mut head = String::new();
                let (mut a, mut b) = if ordered {
                    let a = self.pin(l, &mut head)?;
                    let b = self.pin(r, &mut head)?;
                    (a, b)
                } else {
                    (self.expr(l)?, self.expr(r)?)
                };
                // a dynamic value (from `at`, `get`, an option binding) takes
                // the type of the other side; two dynamic values are numbers
                if lt == Cty::Val || rt == Cty::Val {
                    let want = if lt != Cty::Val {
                        lt
                    } else if rt != Cty::Val {
                        rt
                    } else {
                        Cty::Int
                    };
                    a = self.coerce(lt, want, a)?;
                    b = self.coerce(rt, want, b)?;
                    lt = want;
                }
                let out = match op {
                    BinOp::Add if lt == Cty::Str => format!("mx_concat({a}, {b})"),
                    BinOp::Eq if lt == Cty::Str => format!("(mx_streq({a}, {b}))"),
                    BinOp::Ne if lt == Cty::Str => format!("(!mx_streq({a}, {b}))"),
                    BinOp::Lt if lt == Cty::Str => format!("(mx_strcmp({a}, {b}) < 0)"),
                    BinOp::Le if lt == Cty::Str => format!("(mx_strcmp({a}, {b}) <= 0)"),
                    BinOp::Gt if lt == Cty::Str => format!("(mx_strcmp({a}, {b}) > 0)"),
                    BinOp::Ge if lt == Cty::Str => format!("(mx_strcmp({a}, {b}) >= 0)"),
                    BinOp::Add if self.checks && lt != Cty::Float => format!("mx_chk_add({a}, {b})"),
                    BinOp::Sub if self.checks && lt != Cty::Float => format!("mx_chk_sub({a}, {b})"),
                    BinOp::Mul if self.checks && lt != Cty::Float => format!("mx_chk_mul({a}, {b})"),
                    BinOp::Div if lt != Cty::Float => format!("mx_div({a}, {b})"),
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
                };
                if !ordered {
                    return Ok(out);
                }
                self.unpin(l);
                self.unpin(r);
                format!("({{ {head}{out}; }})")
            }
            ExprKind::Call(name, args) => {
                // Arguments are evaluated left to right, the way the
                // interpreter does; C leaves the order to the compiler, and gcc
                // goes right to left. A statement expression is the one place
                // in C where the written order is the order that runs.
                let ordered = args.len() > 1 && args.iter().any(has_side_effects);
                let mut head = String::new();
                if ordered {
                    for a in args.iter() {
                        self.pin(a, &mut head)?;
                    }
                }
                let out = self.call_expr(name, args)?;
                if !ordered {
                    return Ok(out);
                }
                for a in args.iter() {
                    self.unpin(a);
                }
                format!("({{ {head}{out}; }})")
            }
            ExprKind::Try(_) => return Err(refuse("the `?` operator")),
        })
    }

    /// A call's own expression. Its arguments are already pinned by `expr` when
    /// the call needed its argument order fixed.
    fn call_expr(&mut self, name: &&'a str, args: &[Expr<'a>]) -> Result<String, NativeError> {
        if *name == "print" {
            if args.len() != 1 {
                return Err(refuse("print with more than one argument"));
            }
            let t = self.ty(&args[0])?;
            let v = self.expr(&args[0])?;
            return Ok(match t {
                Cty::Int => format!("printf(\"%ld\\n\", {v})"),
                Cty::Bool => format!("printf(\"%s\\n\", {v} ? \"true\" : \"false\")"),
                Cty::Float => format!("printf(\"%s\\n\", mx_fmt_f64({v}))"),
                Cty::Str => format!("(mx_print_str({v}), putchar('\\n'))"),
                _ => format!("(mx_print_val({v}), putchar('\\n'))"),
            });
        }
        if let Some(t) = self.builtin_ty(name, args)? {
            return self.builtin_expr(name, args, t);
        }
        if let Some(intent) = self.intents.iter().find(|i| i.name == *name) {
            return match &intent.fallback {
                Some(fb) => {
                    let t = self.ty(fb)?;
                    let v = self.expr(fb)?;
                    Ok(self.coerce(t, Cty::Str, v)?)
                }
                None => Err(refuse(&format!(
                    "`ai:intent {name}`: a native build has no model, and the intent has no fallback to use instead"
                ))),
            };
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
            let code = self.expr(a)?;
            vals.push(self.coerce(at, params[i], code).map_err(|_| {
                refuse(&format!("argument {} of `{name}` has the wrong type", i + 1))
            })?);
        }
        Ok(format!("{}({})", c_fn_name(name), vals.join(", ")))
    }

    /// Pin `e` into a local inside the statement expression being built, and
    /// answer the local's name. The statements land in `head` in the order they
    /// were written, which is the order the interpreter evaluates them in.
    fn pin(&mut self, e: &Expr<'a>, head: &mut String) -> Result<String, NativeError> {
        let t = self.ty(e)?;
        let code = self.expr(e)?;
        let name = format!("mx_o{}", self.ord);
        self.ord += 1;
        head.push_str(&format!("{} {name} = {code}; ", t.c()));
        self.bound.insert(e as *const Expr as usize, name.clone());
        Ok(name)
    }

    /// Drop a pin once the expression that used it is built.
    fn unpin(&mut self, e: &Expr<'a>) {
        self.bound.remove(&(e as *const Expr as usize));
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
                    Cty::Bool => format!("mx_of_bool({v})"),
                    Cty::Int => format!("mx_of_long({v})"),
                    Cty::Float => format!("mx_of_double({v})"),
                    // A list or a map used to fall through to `mx_to_str(v)`,
                    // which takes an MxVal while the expression is an MxList *,
                    // so the program died inside cc with a type mismatch and no
                    // explanation. Refuse here with the words the Cranelift
                    // backend uses for the same program.
                    Cty::List | Cty::Map => {
                        return Err(NativeError::Unsupported(
                            "native str() supports number, boolean and string for now".into(),
                        ))
                    }
                    _ => format!("mx_to_str({v})"),
                }
            }
            "int.parse" | "int_or" | "float.parse" | "float_or" => {
                let want_str = self.ty(&args[0])?;
                if want_str != Cty::Str {
                    return Err(refuse(&format!("{name}() needs a string first")));
                }
                let v = self.expr(&args[0])?;
                match name {
                    "int.parse" => format!("mx_parse_long_opt({v})"),
                    "float.parse" => format!("mx_parse_double_opt({v})"),
                    "int_or" => {
                        let f = self.expr(&args[1])?;
                        format!("mx_parse_long_or({v}, {f})")
                    }
                    _ => {
                        let f = self.expr(&args[1])?;
                        format!("mx_parse_double_or({v}, {f})")
                    }
                }
            }
            "int" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                match t {
                    Cty::Str => format!("mx_parse_long({v})"),
                    Cty::Int | Cty::Bool => v,
                    Cty::Float => format!("mx_double_to_long({v})"),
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
            // html("NAME"): render an `html:NAME` template as one concat chain
            // over its escaped literal text and escaped hole values. The plan
            // comes from crate::html, the same traversal the interpreter and
            // the Cranelift backend use, so all three render the same bytes.
            "html" => {
                let tname = match args.first().map(|a| &a.kind) {
                    Some(ExprKind::Str(t)) => t.to_string(),
                    _ => {
                        return Err(refuse(
                            "`html` with something other than a template name literal, e.g. html(\"page\")",
                        ))
                    }
                };
                let tpl = match self.html.iter().find(|t| t.name == tname) {
                    Some(t) => t,
                    None => return Err(refuse(&format!("`html:{tname}` (no such template block)"))),
                };
                // A native build reads a template's holes from variables of
                // the same name, so the map form is accepted only when every
                // key maps the variable of that name. Anything else would read
                // a different variable, or none, and silently render the wrong
                // thing: refused by name instead.
                if let Some(m) = args.get(1) {
                    let ExprKind::Map(pairs) = &m.kind else {
                        return Err(refuse(
                            "`html` with a map held in a variable: a native build binds a template's holes by name, so write the map out at the call as {\"name\": name}",
                        ));
                    };
                    for (k, v) in pairs {
                        let ExprKind::Str(key) = &k.kind else {
                            return Err(refuse("`html` with a computed hole name"));
                        };
                        if !matches!(&v.kind, ExprKind::Ident(n) if *n == key.as_str()) {
                            return Err(refuse(&format!(
                                "`html` mapping `{key}` to something other than the variable `{key}`: a native build reads a template's holes by name"
                            )));
                        }
                    }
                }
                // Every template goes out as its instruction list, flat or
                // not: one growable buffer takes the literals and the holes,
                // so a render allocates one string and nothing per piece.
                let (ops, sites) = midad_core::html::program(&tpl.nodes);
                return self.html_ops(&tname, &ops, &sites);
            }
            "split" => {
                self.require(args, 0, Cty::Str, "split")?;
                self.require(args, 1, Cty::Str, "split")?;
                format!("mx_split({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            "idiv" => {
                self.require(args, 0, Cty::Int, "idiv")?;
                self.require(args, 1, Cty::Int, "idiv")?;
                format!("mx_idiv({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            "read_file" => {
                self.require(args, 0, Cty::Str, "read_file")?;
                format!("mx_read_file({})", self.expr(&args[0])?)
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
                self.require(args, 1, Cty::Str, "get")?;
                // A map taken out of another map or a list is a dynamic value,
                // and the interpreter indexes it when it holds a map (a route
                // handler reads `req["params"]` that way). `mx_as_map` is the
                // same runtime check the interpreter makes.
                let t = self.ty(&args[0])?;
                let m = self.expr(&args[0])?;
                let m = match t {
                    Cty::Map => m,
                    Cty::Val => format!("mx_as_map({m})"),
                    _ => return Err(refuse("get() of something that is not a map")),
                };
                format!("mx_get({m}, {})", self.expr(&args[1])?)
            }
            "keys" => {
                let t = self.ty(&args[0])?;
                let m = self.expr(&args[0])?;
                let m = match t {
                    Cty::Map => m,
                    Cty::Val => format!("mx_as_map({m})"),
                    _ => return Err(refuse("keys() of something that is not a map")),
                };
                format!("mx_keys({m})")
            }
            // The interpreter maps the whole of Unicode here (Rust's
            // to_uppercase and to_lowercase). The C runtime carries no case
            // tables, so this refuses instead of mapping ASCII and quietly
            // disagreeing on every other script.
            "upper" | "lower" => {
                return Err(NativeError::Unsupported(format!(
                    "native {name}() is not supported yet: Unicode case mapping needs tables the C runtime does not carry; the interpreter has it"
                )))
            }
            "replace" => {
                self.require(args, 0, Cty::Str, "replace")?;
                self.require(args, 1, Cty::Str, "replace")?;
                self.require(args, 2, Cty::Str, "replace")?;
                format!(
                    "mx_replace({}, {}, {})",
                    self.expr(&args[0])?,
                    self.expr(&args[1])?,
                    self.expr(&args[2])?
                )
            }
            "contains" => {
                self.require(args, 0, Cty::Str, "contains")?;
                self.require(args, 1, Cty::Str, "contains")?;
                format!("mx_contains({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            // `respond(status, body)`: the map a route answers with, the same
            // shape the interpreter builds ({"status": n, "body": v}).
            "respond" => {
                self.require(args, 0, Cty::Int, "respond")?;
                let st = self.expr(&args[0])?;
                let bt = self.ty(&args[1])?;
                let b = self.expr(&args[1])?;
                format!("mx_respond({st}, {})", to_val(bt, &b))
            }
            "type_of" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                let as_val = to_val(t, &v);
                format!("mx_type_of({as_val})")
            }
            "has" => {
                self.require(args, 1, Cty::Str, "has")?;
                let t = self.ty(&args[0])?;
                let m = self.expr(&args[0])?;
                let m = match t {
                    Cty::Map => m,
                    Cty::Val => format!("mx_as_map({m})"),
                    _ => return Err(refuse("has() of something that is not a map")),
                };
                format!("mx_has({m}, {})", self.expr(&args[1])?)
            }
            "chars" => {
                self.require(args, 0, Cty::Str, "chars")?;
                format!("mx_chars({})", self.expr(&args[0])?)
            }
            "trim" => {
                self.require(args, 0, Cty::Str, "trim")?;
                format!("mx_trim({})", self.expr(&args[0])?)
            }
            "json_get" => {
                self.require(args, 0, Cty::Str, "json_get")?;
                self.require(args, 1, Cty::Str, "json_get")?;
                format!("mx_json_get({}, {})", self.expr(&args[0])?, self.expr(&args[1])?)
            }
            "Some" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                format!("mx_some({})", to_val(t, &v))
            }
            "Ok" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                to_val(t, &v)
            }
            "Err" => {
                let t = self.ty(&args[0])?;
                let v = self.expr(&args[0])?;
                format!("mx_err({})", to_val(t, &v))
            }
            "is_some" => {
                self.require(args, 0, Cty::Val, "is_some")?;
                format!("({}.tag == MX_SOME)", self.expr(&args[0])?)
            }
            "is_none" => {
                self.require(args, 0, Cty::Val, "is_none")?;
                format!("({}.tag != MX_SOME)", self.expr(&args[0])?)
            }
            "is_ok" => {
                self.require(args, 0, Cty::Val, "is_ok")?;
                format!("({}.tag != MX_ERR)", self.expr(&args[0])?)
            }
            "is_err" => {
                self.require(args, 0, Cty::Val, "is_err")?;
                format!("({}.tag == MX_ERR)", self.expr(&args[0])?)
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

    /// Emit a template's instruction list as C statements.
    ///
    /// One buffer holds the output and is appended in place (`mx_concat_own`
    /// checks the refcount, and only this local holds it), a branch is a real
    /// `if`, and a loop is a `for` over the list's items with the loop variable
    /// declared in a block of its own, so two loops may bind the same name.
    /// Jump targets are C labels, which keeps the emission a flat walk over the
    /// ops instead of a recursive tree walk that could drift from the list.
    fn html_ops(
        &mut self,
        tname: &str,
        ops: &[midad_core::html::Op<'a>],
        sites: &[midad_core::html::Site<'a, 'a>],
    ) -> Result<String, NativeError> {
        self.temps += 1;
        // Labels are function-scoped in C, so the id is part of every one of
        // them: two calls to the same template in one function would otherwise
        // emit the same labels twice.
        let id = self.temps;
        let buf = format!("mx_h{id}");
        // Pre-sized from the template's static text: a render of a page this
        // shape then never grows the buffer, and every literal and hole is
        // copied straight into it instead of allocating a string per piece.
        let hint: usize = ops
            .iter()
            .map(|op| match op {
                midad_core::html::Op::Lit(t) => t.len(),
                _ => 8,
            })
            .sum();
        let _ = writeln!(self.out, "  MxBuf {buf}; mx_buf_init(&{buf}, {hint});");
        // One frame per open loop: its C list, its C index, and the type the
        // name had before the loop bound it, so shadowing can be undone.
        let mut open: Vec<(&'a str, String, String, Option<Cty>)> = Vec::new();
        // A loop binds its variable where the body starts, not where the list is
        // checked: the back edge jumps to the body's first label, so the
        // assignment is written just after that label.
        let mut pending: Option<String> = None;
        for (i, op) in ops.iter().enumerate() {
            let _ = writeln!(self.out, "  mx_l{id}_{i}:;");
            if let Some(assign) = pending.take() {
                let _ = writeln!(self.out, "  {assign}");
            }
            match op {
                midad_core::html::Op::Lit(text) => {
                    let idx = self.lits.get(text.as_str()).ok_or_else(|| {
                        NativeError::Backend(format!("`html:{tname}`: a literal missing from the table"))
                    })?;
                    let _ = writeln!(
                        self.out,
                        "  mx_buf_put(&{buf}, mx_lit_{idx}.p, mx_lit_{idx}.len);"
                    );
                }
                midad_core::html::Op::Hole { site } => {
                    let s = sites.get(*site).ok_or_else(|| {
                        NativeError::Backend(format!("`html:{tname}`: a hole site out of range"))
                    })?;
                    let put = self.hole_put(&buf, s.expr, s.raw)?;
                    let _ = writeln!(self.out, "  {put}");
                }
                midad_core::html::Op::JumpIfFalse { site, target } => {
                    let s = sites.get(*site).ok_or_else(|| {
                        NativeError::Backend(format!("`html:{tname}`: a condition site out of range"))
                    })?;
                    let c = self.expr(s.expr)?;
                    let _ = writeln!(self.out, "  if (!({c})) goto mx_l{id}_{target};");
                }
                midad_core::html::Op::Jump(target) => {
                    let _ = writeln!(self.out, "  goto mx_l{id}_{target};");
                }
                midad_core::html::Op::Iter { site, var, end } => {
                    let s = sites.get(*site).ok_or_else(|| {
                        NativeError::Backend(format!("`html:{tname}`: a loop site out of range"))
                    })?;
                    let t = self.ty(s.expr)?;
                    let v = self.expr(s.expr)?;
                    let list = if t == Cty::List { v } else { format!("mx_as_list({})", to_val(t, &v)) };
                    self.temps += 1;
                    let k = self.temps;
                    let (it, ix) = (format!("mx_it{k}"), format!("mx_ix{k}"));
                    let _ = writeln!(self.out, "  {{ MxList *{it} = {list}; long {ix} = 0; MxVal {var};");
                    let _ = writeln!(self.out, "  if ({it}->len == 0) goto mx_l{id}_{end};");
                    let prev = self.vars.insert(var, Cty::Val);
                    pending = Some(format!("{var} = {it}->items[{ix}];"));
                    open.push((var, it, ix, prev));
                }
                midad_core::html::Op::Next { var, start } => {
                    let (_, it, ix, prev) = match open.pop() {
                        Some(f) if f.0 == *var => f,
                        _ => {
                            return Err(NativeError::Backend(format!(
                                "`html:{tname}`: a `for` ended without starting"
                            )))
                        }
                    };
                    let _ = writeln!(self.out, "  {ix} += 1; if ({ix} < {it}->len) goto mx_l{id}_{start}; }}");
                    match prev {
                        Some(t) => {
                            self.vars.insert(var, t);
                        }
                        None => {
                            self.vars.remove(var);
                        }
                    }
                }
            }
        }
        let _ = writeln!(self.out, "  mx_l{id}_{}:;", ops.len());
        if !open.is_empty() {
            return Err(NativeError::Backend(format!("`html:{tname}`: a `for` never ended")));
        }
        let _ = writeln!(self.out, "  MxStr *mx_out{id} = mx_buf_finish(&{buf});");
        Ok(format!("mx_out{id}"))
    }

    /// The statement that appends a hole to the render buffer: the value goes
    /// in place, escaped unless the hole is raw, with no string in between.
    fn hole_put(&mut self, buf: &str, expr: &'a Expr<'a>, raw: bool) -> Result<String, NativeError> {
        let t = self.ty(expr)?;
        let v = self.expr(expr)?;
        Ok(match (t, raw) {
            (Cty::Str, true) => format!("mx_buf_put_str(&{buf}, {v});"),
            (Cty::Str, false) => format!("mx_buf_put_escaped(&{buf}, {v});"),
            (other, true) => format!("mx_buf_put_val(&{buf}, {});", to_val(other, &v)),
            (other, false) => format!("mx_buf_put_val_escaped(&{buf}, {});", to_val(other, &v)),
        })
    }

    fn block(&mut self, stmts: &'a [Stmt<'a>], indent: usize) -> Result<(), NativeError> {
        self.block_with(stmts, indent, Vec::new())
    }

    /// Whether evaluating this expression can allocate: a call to anything but
    /// a scalar builtin, a literal list or map, a string concatenation.
    fn allocs(&self, e: &Expr<'a>) -> bool {
        match &e.kind {
            ExprKind::Call(name, args) => {
                *name != "print" && !SCALAR_BUILTINS.contains(name) || args.iter().any(|a| self.allocs(a))
            }
            ExprKind::List(_) | ExprKind::Map(_) | ExprKind::Try(_) => true,
            ExprKind::Binary(op, l, r) => {
                (matches!(op, BinOp::Add) && self.ty(l).map(|t| t == Cty::Str).unwrap_or(true))
                    || self.allocs(l)
                    || self.allocs(r)
            }
            ExprKind::Unary(_, inner) => self.allocs(inner),
            _ => false,
        }
    }

    /// The statements that release every reference-counted variable of the
    /// scopes from `from` outward, innermost first.
    fn release_scopes(&self, from: usize, pad: &str) -> String {
        let mut out = String::new();
        for sc in self.scopes[from..].iter().rev() {
            for (name, t) in sc.iter().rev() {
                out.push_str(&format!("{pad}{}\n", t.release(name)));
            }
        }
        out
    }

    /// A block: its own scope and pool mark. Every statement that can allocate
    /// is followed by a drain back to the mark, so temporaries live exactly as
    /// long as the statement that made them; the variables the block declared
    /// are released where it ends.
    fn block_with(
        &mut self,
        stmts: &'a [Stmt<'a>],
        indent: usize,
        pre: Vec<(String, Cty)>,
    ) -> Result<(), NativeError> {
        let pad = "  ".repeat(indent);
        self.marks += 1;
        let m = format!("mx_m{}", self.marks);
        let _ = writeln!(self.out, "{pad}size_t {m} = MX_MARK(); (void){m};");
        self.scopes.push(pre);
        for s in stmts {
            self.stmt(s, indent)?;
            let drain = match s {
                Stmt::Let { expr, .. } | Stmt::Set { expr, .. } | Stmt::Call { expr, .. } => self.allocs(expr),
                Stmt::If { cond, .. } | Stmt::While { cond, .. } => self.allocs(cond),
                Stmt::IfLet { .. } => true,
                _ => false,
            };
            if drain {
                let _ = writeln!(self.out, "{pad}MX_DRAIN({m});");
            }
        }
        let rel = self.release_scopes(self.scopes.len() - 1, &pad);
        self.out.push_str(&rel);
        self.scopes.pop();
        let _ = writeln!(self.out, "{pad}MX_DRAIN({m});");
        Ok(())
    }

    /// `return`, with the function's epilogue: the value takes a reference of
    /// its own before the locals give theirs back, the pool is drained to the
    /// function's entry mark, and the value's reference goes to the caller's
    /// pool.
    fn emit_return(&mut self, pad: &str, val: Option<String>) {
        if !self.in_fn {
            match val {
                Some(v) => {
                    let _ = writeln!(self.out, "{pad}return {v};");
                }
                None => {
                    let _ = writeln!(self.out, "{pad}return;");
                }
            }
            return;
        }
        let rel = self.release_scopes(0, &format!("{pad}  "));
        match (self.ret, val) {
            (Some(t), Some(v)) => {
                let _ = writeln!(self.out, "{pad}{{ {} mx_r = {v};", t.c());
                if t.heap() {
                    let _ = writeln!(self.out, "{pad}  {};", t.retain("mx_r"));
                }
                self.out.push_str(&rel);
                let _ = writeln!(self.out, "{pad}  MX_DRAIN(mx_fm);");
                if t.heap() {
                    let _ = writeln!(self.out, "{pad}  {};", t.ret_wrap("mx_r"));
                }
                let _ = writeln!(self.out, "{pad}  return mx_r; }}");
            }
            _ => {
                let _ = writeln!(self.out, "{pad}{{");
                self.out.push_str(&rel);
                let _ = writeln!(self.out, "{pad}  MX_DRAIN(mx_fm);");
                let _ = writeln!(self.out, "{pad}  return; }}");
            }
        }
    }

    fn stmt(&mut self, s: &'a Stmt<'a>, indent: usize) -> Result<(), NativeError> {
        let pad = "  ".repeat(indent);
        match s {
            // C's own `break` and `continue` mean exactly what midad's do
            // inside the `while` this backend emits, so they pass straight
            // through. The checker has already refused them outside a loop.
            Stmt::Break { .. } | Stmt::Continue { .. } => {
                let (mark, depth) = self
                    .loops
                    .last()
                    .cloned()
                    .ok_or_else(|| NativeError::Backend("`break` or `continue` outside a loop reached codegen".into()))?;
                let rel = self.release_scopes(depth, &format!("{pad}  "));
                let word = if matches!(s, Stmt::Break { .. }) { "break" } else { "continue" };
                let _ = writeln!(self.out, "{pad}{{");
                self.out.push_str(&rel);
                let _ = writeln!(self.out, "{pad}  MX_DRAIN({mark}); {word}; }}");
            }
            Stmt::Let { name, expr, .. } => {
                if let ExprKind::Try(inner) = &expr.kind {
                    // `let v = f()?;` unwraps, or returns the None/Err from here
                    let it = self.ty(inner)?;
                    let code = self.expr(inner)?;
                    let t = it;
                    let _ = writeln!(self.out, "{pad}MxVal mx_t_{name} = {code};");
                    let _ = writeln!(self.out, "{pad}if (mx_t_{name}.tag == MX_NONE) {{");
                    self.emit_return(&format!("{pad}  "), Some("mx_none()".to_string()));
                    let _ = writeln!(self.out, "{pad}}}");
                    let _ = writeln!(self.out, "{pad}if (mx_t_{name}.tag == MX_ERR) {{");
                    self.emit_return(&format!("{pad}  "), Some(format!("mx_t_{name}")));
                    let _ = writeln!(self.out, "{pad}}}");
                    let _ = writeln!(self.out, "{pad}mx_t_{name} = mx_some_payload(mx_t_{name});");
                    let inner_code = self.coerce(it, t, format!("mx_t_{name}"))?;
                    let _ = writeln!(self.out, "{pad}{} {name} = {};", t.c(), t.retain(&inner_code));
                    self.vars.insert(name, t);
                    if t.heap() {
                        if let Some(sc) = self.scopes.last_mut() {
                            sc.push((name.to_string(), t));
                        }
                    }
                    return Ok(());
                }
                let t = self.ty(expr)?;
                let v = self.expr(expr)?;
                self.vars.insert(name, t);
                let _ = writeln!(self.out, "{pad}{} {name} = {};", t.c(), t.retain(&v));
                if t.heap() {
                    if let Some(sc) = self.scopes.last_mut() {
                        sc.push((name.to_string(), t));
                    }
                }
            }
            Stmt::Set { name, expr, .. } => {
                let t = self.ty(expr)?;
                let target = if self.vars.contains_key(name) {
                    name.to_string()
                } else if let Some(st) = self.states.get(name) {
                    if *st != t {
                        return Err(refuse(&format!("assigning a different type to `{name}`")));
                    }
                    format!("st_{name}")
                } else {
                    return Err(refuse(&format!("assigning to unknown `{name}`")));
                };
                let name: &str = target.as_str();
                // `s = s + x` appends in place when the analysis proved `s` is
                // the only holder of its buffer, which turns a quadratic append
                // loop into a linear one without changing what any other
                // reference sees.
                if t == Cty::Str {
                    if let ExprKind::Binary(BinOp::Add, l, r) = &expr.kind {
                        if matches!(&l.kind, ExprKind::Ident(base) if *base == name) {
                            let rv = self.expr(r)?;
                            let site = s as *const Stmt as usize;
                            if self.grow.contains(&site) {
                                let _ = writeln!(self.out, "{pad}mx_concat_own(&{name}, {rv});");
                            } else {
                                let _ = writeln!(
                                    self.out,
                                    "{pad}{{ MxStr *mx_n = mx_rs(mx_concat({name}, {rv})); mx_rel_s({name}); {name} = mx_n; }}"
                                );
                            }
                            return Ok(());
                        }
                    }
                }
                let v = self.expr(expr)?;
                if t.heap() {
                    let _ = writeln!(
                        self.out,
                        "{pad}{{ {} mx_n = {}; {} {name} = mx_n; }}",
                        t.c(),
                        t.retain(&v),
                        t.release(name)
                    );
                } else {
                    let _ = writeln!(self.out, "{pad}{name} = {v};");
                }
            }
            Stmt::Return { expr, .. } => match expr {
                Some(e) => {
                    let v = self.expr(e)?;
                    self.emit_return(&pad, Some(v));
                }
                None => self.emit_return(&pad, None),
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
                self.marks += 1;
                let lm = format!("mx_lm{}", self.marks);
                let _ = writeln!(self.out, "{pad}while (1) {{");
                let _ = writeln!(self.out, "{pad}  size_t {lm} = MX_MARK(); (void){lm};");
                let _ = writeln!(self.out, "{pad}  if (!({c})) {{ MX_DRAIN({lm}); break; }}");
                self.loops.push((lm.clone(), self.scopes.len()));
                let r = self.block(body, indent + 1);
                self.loops.pop();
                r?;
                let _ = writeln!(self.out, "{pad}  MX_DRAIN({lm});");
                let _ = writeln!(self.out, "{pad}}}");
            }
            Stmt::Par { var, lo, hi, acc, body, .. } => {
                let site = s as *const Stmt as usize;
                let k = *self
                    .par_ids
                    .get(&site)
                    .ok_or_else(|| NativeError::Backend("a `par` loop reached codegen without an id".into()))?;
                let acc_ty = *self
                    .vars
                    .get(acc)
                    .ok_or_else(|| refuse(&format!("a `par` accumulator `{acc}` that is not a local number")))?;
                if !matches!(acc_ty, Cty::Int | Cty::Float) {
                    return Err(refuse("a `par` accumulator that is not a number"));
                }
                let lo_c = self.expr(lo)?;
                let hi_c = self.expr(hi)?;
                let (job, aty) = if acc_ty == Cty::Float { ("MxParJobD", "double") } else { ("MxParJobL", "long") };
                let _ = writeln!(self.out, "{pad}{{");
                let _ = writeln!(self.out, "{pad}  long mx_lo_{k} = {lo_c};");
                let _ = writeln!(self.out, "{pad}  long mx_hi_{k} = {hi_c};");
                let _ = writeln!(self.out, "{pad}  long mx_n_{k} = mx_threads(mx_hi_{k} - mx_lo_{k});");
                let _ = writeln!(self.out, "{pad}  long mx_chunk_{k} = (mx_hi_{k} - mx_lo_{k} + mx_n_{k} - 1) / mx_n_{k};");
                let _ = writeln!(self.out, "{pad}  {job} *mx_jobs_{k} = ({job} *)mx_alloc(sizeof({job}) * (size_t)mx_n_{k});");
                let _ = writeln!(self.out, "{pad}  pthread_t *mx_th_{k} = (pthread_t *)mx_alloc(sizeof(pthread_t) * (size_t)mx_n_{k});");
                let _ = writeln!(self.out, "{pad}  unsigned char *mx_ran_{k} = (unsigned char *)mx_alloc((size_t)mx_n_{k});");
                let _ = writeln!(self.out, "{pad}  for (long mx_t_{k} = 0; mx_t_{k} < mx_n_{k}; mx_t_{k}++) {{");
                let _ = writeln!(self.out, "{pad}    long mx_a_{k} = mx_lo_{k} + mx_t_{k} * mx_chunk_{k};");
                let _ = writeln!(self.out, "{pad}    long mx_b_{k} = mx_a_{k} + mx_chunk_{k};");
                let _ = writeln!(self.out, "{pad}    if (mx_a_{k} > mx_hi_{k}) mx_a_{k} = mx_hi_{k};");
                let _ = writeln!(self.out, "{pad}    if (mx_b_{k} > mx_hi_{k}) mx_b_{k} = mx_hi_{k};");
                let _ = writeln!(self.out, "{pad}    mx_jobs_{k}[mx_t_{k}].lo = mx_a_{k};");
                let _ = writeln!(self.out, "{pad}    mx_jobs_{k}[mx_t_{k}].hi = mx_b_{k};");
                let _ = writeln!(self.out, "{pad}    mx_jobs_{k}[mx_t_{k}].acc = ({aty})0;");
                let _ = writeln!(self.out, "{pad}    if (pthread_create(&mx_th_{k}[mx_t_{k}], NULL, mx_par_worker_{k}, &mx_jobs_{k}[mx_t_{k}]) == 0) {{");
                let _ = writeln!(self.out, "{pad}      mx_ran_{k}[mx_t_{k}] = 1;");
                let _ = writeln!(self.out, "{pad}    }} else {{");
                let _ = writeln!(self.out, "{pad}      /* no thread: run the chunk here rather than drop it */");
                let _ = writeln!(self.out, "{pad}      mx_par_worker_{k}(&mx_jobs_{k}[mx_t_{k}]);");
                let _ = writeln!(self.out, "{pad}    }}");
                let _ = writeln!(self.out, "{pad}  }}");
                let _ = writeln!(self.out, "{pad}  for (long mx_t_{k} = 0; mx_t_{k} < mx_n_{k}; mx_t_{k}++) {{");
                let _ = writeln!(self.out, "{pad}    if (mx_ran_{k}[mx_t_{k}]) pthread_join(mx_th_{k}[mx_t_{k}], NULL);");
                let _ = writeln!(self.out, "{pad}    {acc} = {acc} + mx_jobs_{k}[mx_t_{k}].acc;");
                let _ = writeln!(self.out, "{pad}  }}");
                let _ = writeln!(self.out, "{pad}  free(mx_jobs_{k}); free(mx_th_{k}); free(mx_ran_{k});");
                let _ = writeln!(self.out, "{pad}}}");
                self.par_work.push((k, var, acc, acc_ty, body.as_slice()));
            }
            Stmt::Call { expr, .. } => {
                // `push(l, x)` and `put(m, k, v)` answer a new container in the
                // interpreter, so a bare statement throws that answer away and
                // leaves the original alone. The C runtime grows the container
                // in place, so the same statement would change it. Refuse rather
                // than pick one of the two meanings.
                if let ExprKind::Call(name, args) = &expr.kind {
                    if matches!(*name, "push" | "put") && !args.is_empty() {
                        return Err(NativeError::Unsupported(format!(
                            "`{name}(...)` as a statement throws its result away, and the interpreter leaves the container unchanged; a native build grows it in place, so this refuses instead of disagreeing. Assign the result instead: `xs = {name}(xs, ...)`."
                        )));
                    }
                }
                let v = self.expr(expr)?;
                let _ = writeln!(self.out, "{pad}(void)({v});");
            }
            Stmt::IfLet { pat, name, expr, then, els, .. } => {
                let code = self.expr(expr)?;
                let cond = match pat {
                    midad_core::ast::IfLetPat::Some => "mx_t.tag == MX_SOME",
                    midad_core::ast::IfLetPat::Ok => "mx_t.tag != MX_ERR",
                    midad_core::ast::IfLetPat::Err => "mx_t.tag == MX_ERR",
                };
                let bound = match pat {
                    midad_core::ast::IfLetPat::Some => "mx_some_payload(mx_t)".to_string(),
                    midad_core::ast::IfLetPat::Ok => "mx_t".to_string(),
                    midad_core::ast::IfLetPat::Err => "mx_err_payload(mx_t)".to_string(),
                };
                let cond = cond.replace("mx_t", &format!("mx_t_{name}"));
                let bound = bound.replace("mx_t", &format!("mx_t_{name}"));
                let _ = writeln!(self.out, "{pad}{{ MxVal mx_t_{name} = {code};");
                let _ = writeln!(self.out, "{pad}  if ({cond}) {{");
                let _ = writeln!(self.out, "{pad}    MxVal {name} = mx_rv({bound});");
                self.vars.insert(name, Cty::Val);
                self.block_with(then, indent + 2, vec![(name.to_string(), Cty::Val)])?;
                if els.is_empty() {
                    let _ = writeln!(self.out, "{pad}  }}");
                } else {
                    let _ = writeln!(self.out, "{pad}  }} else {{");
                    self.block(els, indent + 2)?;
                    let _ = writeln!(self.out, "{pad}  }}");
                }
                let _ = writeln!(self.out, "{pad}}}");
            }
        }
        Ok(())
    }

    /// Emit the worker functions for every `par` loop met while walking the
    /// program. They go after `main`; their forward declarations were already
    /// emitted before the function bodies.
    fn emit_par_workers(&mut self) -> Result<(), NativeError> {
        let work = std::mem::take(&mut self.par_work);
        for (k, var, acc, acc_ty, body) in work {
            let (job, ty) = if acc_ty == Cty::Float { ("MxParJobD", "double") } else { ("MxParJobL", "long") };
            let saved_vars = std::mem::take(&mut self.vars);
            let saved_out = std::mem::take(&mut self.out);
            let _ = writeln!(self.out, "static void *mx_par_worker_{k}(void *arg) {{");
            let _ = writeln!(self.out, "  {job} *mx_job = ({job} *)arg;");
            let _ = writeln!(self.out, "  {ty} {acc} = ({ty})0;");
            let _ = writeln!(self.out, "  long mx_end = mx_job->hi;");
            let saved_fn = self.in_fn;
            self.in_fn = false;
            let _ = writeln!(self.out, "  for (long {var} = mx_job->lo; {var} < mx_end; {var}++) {{");
            self.vars.insert(var, Cty::Int);
            self.vars.insert(acc, acc_ty);
            self.block(body, 2)?;
            let _ = writeln!(self.out, "  }}");
            self.in_fn = saved_fn;
            let _ = writeln!(self.out, "  mx_pool_done();");
            let _ = writeln!(self.out, "  mx_job->acc = {acc};");
            let _ = writeln!(self.out, "  return NULL;");
            let _ = writeln!(self.out, "}}\n");
            let code = std::mem::replace(&mut self.out, saved_out);
            self.vars = saved_vars;
            self.par_defs.push_str(&code);
        }
        Ok(())
    }
}

/// Give every `par` statement an id and emit its worker's forward declaration.
fn register_pars<'a>(em: &mut Emitter<'a>, stmts: &[Stmt<'a>]) -> Result<(), NativeError> {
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
fn zero_of(t: Cty) -> &'static str {
    match t {
        Cty::Int | Cty::Bool => "0L",
        Cty::Float => "0.0",
        Cty::Str => "mx_str_new(\"\", 0)",
        Cty::List => "mx_list_new()",
        Cty::Map => "mx_map_new()",
        Cty::Val => "mx_none()",
    }
}

fn collect_lits<'a>(e: &Expr<'a>, out: &mut HashMap<String, usize>) {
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

fn collect_lits_block<'a>(stmts: &[Stmt<'a>], out: &mut HashMap<String, usize>) {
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
const C_KEYWORDS: &[&str] = &[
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
fn c_fn_name(name: &str) -> String {
    if name == "main" || C_KEYWORDS.contains(&name) {
        format!("mxf_{name}")
    } else {
        name.to_string()
    }
}

fn check_c_names<'a>(stmts: &[Stmt<'a>], names: &mut HashSet<&'a str>) {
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
/// Extra flags for `cc` from `MIDAD_C_CFLAGS`, for development: a sanitizer, or
/// `-DMX_STATS` to have the binary report how many heap objects it made and how
/// many are still live when it exits.
fn extra_cflags() -> Vec<String> {
    std::env::var("MIDAD_C_CFLAGS")
        .map(|v| v.split_whitespace().map(str::to_string).collect())
        .unwrap_or_default()
}

pub fn build_program_c(program: &Program<'_>, out: &str) -> Result<(), NativeError> {
    let checks = std::env::var_os("MIDAD_C_UNCHECKED").is_none();
    build_program_c_with(program, out, checks)
}

/// Same as [`build_program_c`], with checked arithmetic chosen explicitly
/// rather than by environment. `checks` traps on integer overflow and division
/// by zero instead of wrapping or faulting; BENCHMARKS.md measures what it costs.
pub fn build_program_c_with(program: &Program<'_>, out: &str, checks: bool) -> Result<(), NativeError> {
    build_program_c_flags(program, out, checks, &extra_cflags())
}

/// [`build_program_c_with`] plus extra `cc` flags, for tests that build with a
/// sanitizer or `-DMX_STATS` without touching the process environment.
pub fn build_program_c_flags(
    program: &Program<'_>,
    out: &str,
    checks: bool,
    flags: &[String],
) -> Result<(), NativeError> {
    let source = emit_program_c(program, checks)?;
    let c_path = format!("{out}.c");
    std::fs::write(&c_path, &source).map_err(|e| NativeError::Backend(format!("write {c_path}: {e}")))?;
    let status = std::process::Command::new("cc")
        .args(["-O2", "-fno-math-errno", "-pthread"])
        .args(flags)
        .args([&c_path, "-o", out])
        .status();
    match status {
        Ok(s) if s.success() => {
            if std::env::var_os("MIDAD_KEEP_C").is_none() {
                let _ = std::fs::remove_file(&c_path);
            }
            Ok(())
        }
        Ok(s) => Err(NativeError::Backend(format!("cc failed with {s}; kept {c_path}"))),
        Err(e) => Err(NativeError::Backend(format!("run cc: {e}"))),
    }
}

/// The C source a native build compiles: the runtime header, the program's
/// functions, its commands, `exec`, `main`, and one exported entry point per
/// route handler. Public so a test can compile it with its own driver and call a
/// handler the way a server would.
pub fn emit_program_c(program: &Program<'_>, checks: bool) -> Result<String, NativeError> {
    // A route's handler is an ordinary `function h(req: map): map`, which is
    // exactly the shape a server can call: one map in, one map out. A route
    // written inline has no such function, so it is refused by name rather than
    // compiled into a binary that ignores it.
    for r in &program.routes {
        if r.handler.is_none() {
            return Err(NativeError::Unsupported(format!(
                "route:{} {}: a native build serves a route only when it is answered by a named handler (`handler: name`), not by an inline body",
                r.method, r.path
            )));
        }
    }
    // `persist:` writes the `state` block back after every run. Nothing in the
    // native runtime does that yet, and a binary that ran without persisting
    // would look like it worked: refused by name instead of losing the state.
    if program.front.persist.is_some() {
        return Err(refuse(
            "`persist:` is interpreter-only for now: a native build would run without saving the `state` block, so it refuses rather than losing it (run it interpreted, or drop `persist:`)",
        ));
    }
    let mut funcs = HashMap::new();
    for f in &program.functions {
        let mut params = Vec::new();
        for p in &f.params {
            params.push(ty_of_ast(p.1).ok_or_else(|| refuse(&format!("parameter type of `{}`", f.name)))?);
        }
        let ret = match f.ret {
            midad_core::ast::Type::Void => None,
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
    for c in &program.commands {
        let mut state: HashMap<&str, bool> = HashMap::new();
        analyze_block(&c.body, &mut state, &mut grow);
    }
    // A name C cannot spell is refused here, once, rather than failing later as
    // a `cc` error the user has to read.
    let mut names: HashSet<&str> = HashSet::new();
    for f in &program.functions {
        // function names are mangled, so only parameters and locals are checked
        for p in &f.params {
            names.insert(p.0);
        }
        check_c_names(&f.body, &mut names);
    }
    check_c_names(&program.exec, &mut names);
    for c in &program.commands {
        check_c_names(&c.body, &mut names);
    }
    let mut bad: Vec<&&str> = names.iter().filter(|n| C_KEYWORDS.contains(*n)).collect();
    bad.sort();
    if let Some(name) = bad.first() {
        return Err(refuse(&format!(
            "a variable named `{name}`: it is a C keyword, so the C backend cannot emit it (rename it)"
        )));
    }
    let mut states: HashMap<&str, Cty> = HashMap::new();
    for st in &program.states {
        let t = ty_of_ast(st.ty)
            .ok_or_else(|| refuse(&format!("the type of state `{}`", st.name)))?;
        states.insert(st.name, t);
    }
    // a state name is emitted as `st_NAME`, so a keyword there is fine
    names.retain(|n| !states.contains_key(*n));
    let mut lits: HashMap<String, usize> = HashMap::new();
    for f in &program.functions {
        collect_lits_block(&f.body, &mut lits);
    }
    collect_lits_block(&program.exec, &mut lits);
    for c in &program.commands {
        collect_lits_block(&c.body, &mut lits);
    }
    // State initialisers and intent fallbacks are emitted too (a state cell is
    // initialised in `main`, an intent lowers to its fallback).
    for st in &program.states {
        collect_lits(&st.init, &mut lits);
    }
    for it in &program.intents {
        if let Some(fb) = &it.fallback {
            collect_lits(fb, &mut lits);
        }
    }
    // Template literal text is emitted as data-section strings too: a plan's
    // `Lit` segments are the escaped text the interpreter would write, and the
    // concat chain needs each one as an `mx_lit_N`.
    for t in &program.html {
        let (ops, sites) = midad_core::html::program(&t.nodes);
        for op in ops {
            if let midad_core::html::Op::Lit(text) = op {
                let next = lits.len();
                lits.entry(text).or_insert(next);
            }
        }
        // A template's holes and conditions are expressions rendered at the
        // call site, so a string literal written in one needs a slot too: a
        // hole like `{{ "hi" }}` used to fail the build with "string literal
        // missing from the table".
        for s in sites {
            collect_lits(s.expr, &mut lits);
        }
    }
    let mut em = Emitter {
        out: String::new(),
        checks,
        lits: &lits,
        funcs: funcs.clone(),
        vars: HashMap::new(),
        grow,
        states: &states,
        intents: &program.intents,
        html: &program.html,
        par_decls: String::new(),
        par_defs: String::new(),
        par_ids: HashMap::new(),
        par_next: 0,
        par_work: Vec::new(),
        temps: 0,
        ord: 0,
        bound: HashMap::new(),
        scopes: Vec::new(),
        loops: Vec::new(),
        marks: 0,
        in_fn: false,
        ret: None,
    };
    for f in &program.functions {
        register_pars(&mut em, &f.body)?;
    }
    register_pars(&mut em, &program.exec)?;
    em.out.push_str("/* generated by mdx: C backend */\n");
    if checks {
        em.out.push_str("#define MX_CHECKS 1\n");
    }
    // Worker threads share objects, so counts are atomic when the program has a
    // `par` loop and plain otherwise.
    if !em.par_ids.is_empty() {
        em.out.push_str("#define MX_PAR 1\n");
    }
    em.out.push_str("#include <math.h>\n#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n");
    em.out.push_str(FMT_F64);
    em.out.push_str(RUNTIME);
    em.out.push('\n');
    let mut ordered: Vec<(&String, &usize)> = lits.iter().collect();
    ordered.sort_by_key(|(_, i)| **i);
    for (text, i) in ordered {
        let _ = writeln!(
            em.out,
            "static MxStr mx_lit_{i} = {{{}, {}, (char *)\"{}\", 0, MX_IMMORTAL, 0}};",
            text.len(),
            text.len(),
            c_escape(text)
        );
    }
    em.out.push('\n');

    // prototypes first, so functions can call each other in any order
    // `state` variables are file-scope cells so functions and `exec` share them
    for st in &program.states {
        let t = states
            .get(st.name)
            .copied()
            .ok_or_else(|| refuse(&format!("state `{}` has a type the C backend cannot emit", st.name)))?;
        let _ = writeln!(em.out, "static {} st_{};", t.c(), st.name);
    }
    em.out.push('\n');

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
            c_fn_name(f.name),
            if ps.is_empty() { "void".to_string() } else { ps.join(", ") }
        );
    }
    em.out.push('\n');
    em.out.push_str(&em.par_decls);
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
            c_fn_name(f.name),
            if ps.is_empty() { "void".to_string() } else { ps.join(", ") }
        );
        let mut pre: Vec<(String, Cty)> = Vec::new();
        let _ = writeln!(em.out, "  size_t mx_fm = MX_MARK(); (void)mx_fm;");
        for (i, p) in f.params.iter().enumerate() {
            em.vars.insert(p.0, params[i]);
            // the callee holds its own reference to a parameter, so assigning
            // to it cannot give back one the caller still owns
            if params[i].heap() {
                let _ = writeln!(em.out, "  {};", params[i].retain(p.0));
                pre.push((p.0.to_string(), params[i]));
            }
        }
        em.in_fn = true;
        em.ret = ret;
        em.scopes.clear();
        em.loops.clear();
        let r = em.block_with(&f.body, 1, pre);
        em.in_fn = false;
        r?;
        if let Some(r) = ret {
            let _ = writeln!(em.out, "  return {};", zero_of(r));
        }
        em.out.push_str("}\n\n");
    }

    // the exec block becomes main
    em.vars.clear();
    em.out.push_str("int main(int argc, char **argv) {\n");
    // state initialisers run once, before the `exec` block, like the interpreter
    for st in &program.states {
        let t = states
            .get(st.name)
            .copied()
            .ok_or_else(|| refuse(&format!("state `{}` has a type the C backend cannot emit", st.name)))?;
        let v = em.expr(&st.init)?;
        let _ = writeln!(em.out, "  st_{} = {};", st.name, t.retain(&v));
    }
    // A named command runs on its own, with `args` as the words after it, and
    // `exec` does not run: the same dispatch the interpreter does.
    if !program.commands.is_empty() {
        em.out.push_str("  if (argc > 1) {\n");
        for c in &program.commands {
            let _ = writeln!(em.out, "    if (strcmp(argv[1], \"{}\") == 0) {{", c.name);
            em.out.push_str("      MxList *args = mx_args_from(argc, argv, 2);\n");
            em.vars.clear();
            em.vars.insert("args", Cty::List);
            em.block(&c.body, 3)?;
            em.out.push_str("      return 0;\n    }\n");
        }
        em.out.push_str("    fprintf(stderr, \"unknown command `%s`\\n\", argv[1]);\n");
        em.out.push_str("    return 2;\n  }\n");
        em.vars.clear();
    }
    em.block(&program.exec, 1)?;
    // The interpreter runs `exec` and then the entry function (`entry:` or
    // `main`), so the binary does the same. A program whose work is all in
    // `function main()` otherwise builds into something that prints nothing.
    let entry = program.front.entry.as_deref().unwrap_or("main");
    if program.functions.iter().any(|f| f.name == entry) {
        let _ = writeln!(em.out, "  {}( );", c_fn_name(entry));
    }
    em.out.push_str("  return 0;\n}\n");
    em.emit_par_workers()?;
    em.out.push_str(&em.par_defs);

    // A route handler is an ordinary `function h(req: map): map`, so the ABI at
    // the boundary is the one it already has. The wrapper gives the caller a
    // reference it owns and drains everything the call made: the caller is
    // outside the runtime and has no pool to give them back to.
    let mut seen: HashSet<&str> = HashSet::new();
    for r in &program.routes {
        let Some(h) = r.handler else { continue };
        if !seen.insert(h) {
            continue;
        }
        let (params, ret) = funcs
            .get(h)
            .ok_or_else(|| refuse(&format!("route handler `{h}` (no such function)")))?
            .clone();
        if params.as_slice() != [Cty::Map] || ret != Some(Cty::Map) {
            return Err(NativeError::Unsupported(format!(
                "route handler `{h}`: a native build calls it as `function {h}(req: map): map`, which is what a server can pass a request to"
            )));
        }
        let _ = writeln!(
            em.out,
            "\nMxMap *mx_route_{}(MxMap *req) {{\n  size_t mx_fm = MX_MARK(); (void)mx_fm;\n  MxMap *out = {}(req);\n  mx_rm(out);\n  MX_DRAIN(mx_fm);\n  return out;\n}}",
            c_fn_name(h),
            c_fn_name(h)
        );
    }
    Ok(em.out)
}
