//! Native (Cranelift JIT) compilation for the statically typed subset of mdx.
//! The interpreter stays the fallback for everything else.
//!
//! Subset v3: functions whose params and return type are `number`, `float`,
//! `boolean`, `string` or `void`; bodies may use let/const/set/return/if/while,
//! numeric/boolean/string literals, identifiers, unary -/!/not, binary
//! arithmetic/comparison/&&/||, string `+` (concat) and `==`/`!=`, `len(s)`,
//! and calls to other compiled functions.
//! No implicit int/float conversion (matches the language rule).
//! Anything outside the subset is reported as `NativeError::Unsupported` so
//! the caller can fall back to the interpreter.
//!
//! Strings are heap blocks `[len: i64][bytes...]`. Literals live in the JIT
//! data section; concat results come from a global arena that lives until the
//! process exits (v1 limitation: no freeing, no GC).
#![deny(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use cranelift_codegen::ir::{types, AbiParam, Function, InstBuilder, Signature};
use cranelift_codegen::ir::condcodes::{FloatCC, IntCC};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module};

use mdx_core::ast::{BinOp, Expr, ExprKind, FunctionBlock, Program, Stmt, Type, UnOp};

// --- string arena + runtime helpers -----------------------------------------
// The JIT can only call plain function pointers, so string helpers live here
// and share one global arena. Blocks are never freed (documented v1 limit).

static ARENA: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());
static DATA_N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn arena_push(block: Vec<u8>) -> i64 {
    let ptr = block.as_ptr() as i64;
    let mut g = match ARENA.lock() {
        Ok(g) => g,
        Err(p) => p.into_inner(),
    };
    g.push(block);
    ptr
}

/// Allocate a `[len][bytes]` block from raw parts; returns the block pointer.
extern "C" fn mdx_rt_str_new(src: *const u8, len: i64) -> i64 {
    let mut block = Vec::with_capacity(8 + len.max(0) as usize);
    block.extend_from_slice(&len.to_le_bytes());
    if len > 0 && !src.is_null() {
        let bytes = unsafe { std::slice::from_raw_parts(src, len as usize) };
        block.extend_from_slice(bytes);
    }
    arena_push(block)
}

/// Concatenate two blocks; returns a new block pointer.
extern "C" fn mdx_rt_concat(a: i64, b: i64) -> i64 {
    let (ab, bb) = unsafe { (block_bytes(a), block_bytes(b)) };
    let len = (ab.len() + bb.len()) as i64;
    let mut block = Vec::with_capacity(8 + len as usize);
    block.extend_from_slice(&len.to_le_bytes());
    block.extend_from_slice(ab);
    block.extend_from_slice(bb);
    arena_push(block)
}

/// Byte length of a block.
extern "C" fn mdx_rt_strlen(a: i64) -> i64 {
    unsafe { block_bytes(a) }.len() as i64
}

/// Byte equality of two blocks (0/1).
extern "C" fn mdx_rt_streq(a: i64, b: i64) -> i64 {
    let eq = unsafe { block_bytes(a) == block_bytes(b) };
    i64::from(eq)
}

/// # Safety
/// `p` must point to a `[len: i64][bytes...]` block produced by this module
/// (arena or JIT data section).
/// Free all arena memory. Only safe between calls when no previously returned string is still in use.
pub fn clear_arena() {
    if let Ok(mut a) = ARENA.lock() {
        a.clear();
    }
}

unsafe fn block_bytes(p: i64) -> &'static [u8] {
    let len = unsafe { std::ptr::read_unaligned(p as *const i64) } as usize;
    unsafe { std::slice::from_raw_parts((p + 8) as *const u8, len) }
}

fn block_of(s: &str) -> Vec<u8> {
    let mut block = Vec::with_capacity(8 + s.len());
    block.extend_from_slice(&(s.len() as i64).to_le_bytes());
    block.extend_from_slice(s.as_bytes());
    block
}

#[derive(Debug, PartialEq)]
pub enum NativeError {
    /// A function uses something outside the supported subset.
    Unsupported(String),
    /// Cranelift or module failure.
    Backend(String),
    /// Asked to call a function that was not compiled.
    UnknownFunction(String),
}

impl std::fmt::Display for NativeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NativeError::Unsupported(m) => write!(f, "unsupported in native subset: {m}"),
            NativeError::Backend(m) => write!(f, "native backend error: {m}"),
            NativeError::UnknownFunction(m) => write!(f, "unknown native function: {m}"),
        }
    }
}

impl std::error::Error for NativeError {}

/// Value carried through compilation: a Cranelift value plus its mdx type.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ty {
    Int,
    Float,
    Bool,
    Str,
}

impl Ty {
    fn of(t: Type) -> Option<Ty> {
        match t {
            Type::Int => Some(Ty::Int),
            Type::Float => Some(Ty::Float),
            Type::Bool => Some(Ty::Bool),
            Type::Str => Some(Ty::Str),
            _ => None,
        }
    }
    fn cl(self) -> cranelift_codegen::ir::Type {
        match self {
            Ty::Int => types::I64,
            Ty::Float => types::F64,
            Ty::Bool => types::I8,
            Ty::Str => types::I64, // pointer to [len: i64][bytes...]
        }
    }
}

#[derive(Clone, Copy)]
struct V {
    val: cranelift_codegen::ir::Value,
    ty: Ty,
}

/// True when a function is inside the statically typed scalar subset.
pub fn is_native_subset(f: &FunctionBlock<'_>) -> bool {
    (f.ret == Type::Void || Ty::of(f.ret).is_some())
        && f.params.iter().all(|(_, t)| Ty::of(*t).is_some())
}

struct FuncSig {
    id: FuncId,
    params: Vec<Ty>,
    ret: Option<Ty>, // None = void
}

/// A JIT-compiled set of scalar functions from one program.
pub struct Jit {
    module: JITModule,
    funcs: HashMap<String, FuncSig>,
}

/// Runtime helper functions the compiled code can call.
#[derive(Clone, Copy)]
struct Helpers {
    concat: FuncId,
    strlen: FuncId,
    streq: FuncId,
}

/// Return value from a native call.
#[derive(Debug, Clone, PartialEq)]
pub enum Ret {
    Int(i64),
    Float(f64),
    Bool(bool),
    Str(String),
    Void,
}

impl Jit {
    /// Call a compiled function by name. Trapping code (e.g. integer division
    /// by zero) traps the process for now; the interpreter handles those
    /// checks, so keep native calls to validated hot paths.
    pub fn call(&mut self, name: &str, args: &[Ret]) -> Result<Ret, NativeError> {
        let sig = self
            .funcs
            .get(name)
            .ok_or_else(|| NativeError::UnknownFunction(name.to_string()))?;
        if args.len() != sig.params.len() {
            return Err(NativeError::Unsupported(format!(
                "arity mismatch calling {name}: want {}, got {}",
                sig.params.len(),
                args.len()
            )));
        }
        for (a, want) in args.iter().zip(&sig.params) {
            let ok = matches!(
                (a, want),
                (Ret::Int(_), Ty::Int)
                    | (Ret::Float(_), Ty::Float)
                    | (Ret::Bool(_), Ty::Bool)
                    | (Ret::Str(_), Ty::Str)
            );
            if !ok {
                return Err(NativeError::Unsupported(format!(
                    "type mismatch calling {name}: expected {want:?}, got {a:?}"
                )));
            }
        }
        let ptr = self.module.get_finalized_function(sig.id);
        let ints: Vec<i64> = args
            .iter()
            .map(|a| match a {
                Ret::Int(v) => *v,
                Ret::Float(v) => v.to_bits() as i64,
                Ret::Bool(v) => i64::from(*v),
                Ret::Str(v) => arena_push(block_of(v)),
                Ret::Void => 0,
            })
            .collect();
        if sig.params.iter().any(|t| *t == Ty::Float) {
            return Err(NativeError::Unsupported(
                "calling functions with float parameters is not supported by the JIT shim yet; \
                 floats can be computed and returned, or used inside compiled code"
                    .to_string(),
            ));
        }
        if ints.len() > 3 {
            return Err(NativeError::Unsupported(format!(
                "native calls support at most 3 args for now, got {}",
                ints.len()
            )));
        }
        // One dispatch on (return type, arity); integer args only.
        Ok(match (sig.ret, ints.len()) {
            (None, 0) => unsafe { let f: fn() = std::mem::transmute(ptr); f(); Ret::Void },
            (None, 1) => unsafe { let f: fn(i64) = std::mem::transmute(ptr); f(ints[0]); Ret::Void },
            (None, 2) => unsafe { let f: fn(i64, i64) = std::mem::transmute(ptr); f(ints[0], ints[1]); Ret::Void },
            (None, _) => unsafe { let f: fn(i64, i64, i64) = std::mem::transmute(ptr); f(ints[0], ints[1], ints[2]); Ret::Void },
            (Some(Ty::Int), 0) => Ret::Int(unsafe { let f: fn() -> i64 = std::mem::transmute(ptr); f() }),
            (Some(Ty::Int), 1) => Ret::Int(unsafe { let f: fn(i64) -> i64 = std::mem::transmute(ptr); f(ints[0]) }),
            (Some(Ty::Int), 2) => Ret::Int(unsafe { let f: fn(i64, i64) -> i64 = std::mem::transmute(ptr); f(ints[0], ints[1]) }),
            (Some(Ty::Int), _) => Ret::Int(unsafe { let f: fn(i64, i64, i64) -> i64 = std::mem::transmute(ptr); f(ints[0], ints[1], ints[2]) }),
            (Some(Ty::Bool), 0) => Ret::Bool(unsafe { let f: fn() -> i8 = std::mem::transmute(ptr); f() } != 0),
            (Some(Ty::Bool), 1) => Ret::Bool(unsafe { let f: fn(i64) -> i8 = std::mem::transmute(ptr); f(ints[0]) } != 0),
            (Some(Ty::Bool), 2) => Ret::Bool(unsafe { let f: fn(i64, i64) -> i8 = std::mem::transmute(ptr); f(ints[0], ints[1]) } != 0),
            (Some(Ty::Bool), _) => Ret::Bool(unsafe { let f: fn(i64, i64, i64) -> i8 = std::mem::transmute(ptr); f(ints[0], ints[1], ints[2]) } != 0),
            (Some(Ty::Float), 0) => Ret::Float(unsafe { let f: fn() -> f64 = std::mem::transmute(ptr); f() }),
            (Some(Ty::Float), 1) => Ret::Float(unsafe { let f: fn(i64) -> f64 = std::mem::transmute(ptr); f(ints[0]) }),
            (Some(Ty::Float), 2) => Ret::Float(unsafe { let f: fn(i64, i64) -> f64 = std::mem::transmute(ptr); f(ints[0], ints[1]) }),
            (Some(Ty::Float), _) => Ret::Float(unsafe { let f: fn(i64, i64, i64) -> f64 = std::mem::transmute(ptr); f(ints[0], ints[1], ints[2]) }),
            (Some(Ty::Str), 0) => Ret::Str(unsafe { let f: fn() -> i64 = std::mem::transmute(ptr); String::from_utf8_lossy(block_bytes(f())).into_owned() }),
            (Some(Ty::Str), 1) => Ret::Str(unsafe { let f: fn(i64) -> i64 = std::mem::transmute(ptr); String::from_utf8_lossy(block_bytes(f(ints[0]))).into_owned() }),
            (Some(Ty::Str), 2) => Ret::Str(unsafe { let f: fn(i64, i64) -> i64 = std::mem::transmute(ptr); String::from_utf8_lossy(block_bytes(f(ints[0], ints[1]))).into_owned() }),
            (Some(Ty::Str), _) => Ret::Str(unsafe { let f: fn(i64, i64, i64) -> i64 = std::mem::transmute(ptr); String::from_utf8_lossy(block_bytes(f(ints[0], ints[1], ints[2]))).into_owned() }),
        })
    }
}

/// Compile every scalar-subset function in the program into one JIT module.
pub fn compile(program: &Program<'_>) -> Result<Jit, NativeError> {
    let mut flags = settings::builder();
    flags
        .set("opt_level", "speed")
        .map_err(|e| NativeError::Backend(e.to_string()))?;
    let isa = cranelift_native::builder()
        .map_err(|e| NativeError::Backend(e.to_string()))?
        .finish(settings::Flags::new(flags))
        .map_err(|e| NativeError::Backend(e.to_string()))?;
    let mut jb = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
    jb.symbol("mdx_rt_concat", mdx_rt_concat as *const u8);
    jb.symbol("mdx_rt_strlen", mdx_rt_strlen as *const u8);
    jb.symbol("mdx_rt_streq", mdx_rt_streq as *const u8);
    let mut module = JITModule::new(jb);

    let helpers = {
        let mut cat_sig = Signature::new(CallConv::SystemV);
        cat_sig.params.push(AbiParam::new(types::I64));
        cat_sig.params.push(AbiParam::new(types::I64));
        cat_sig.returns.push(AbiParam::new(types::I64));
        let concat = module
            .declare_function("mdx_rt_concat", Linkage::Import, &cat_sig)
            .map_err(|e| NativeError::Backend(e.to_string()))?;
        let mut one = Signature::new(CallConv::SystemV);
        one.params.push(AbiParam::new(types::I64));
        one.returns.push(AbiParam::new(types::I64));
        let strlen = module
            .declare_function("mdx_rt_strlen", Linkage::Import, &one)
            .map_err(|e| NativeError::Backend(e.to_string()))?;
        let mut two = Signature::new(CallConv::SystemV);
        two.params.push(AbiParam::new(types::I64));
        two.params.push(AbiParam::new(types::I64));
        two.returns.push(AbiParam::new(types::I64));
        let streq = module
            .declare_function("mdx_rt_streq", Linkage::Import, &two)
            .map_err(|e| NativeError::Backend(e.to_string()))?;
        Helpers { concat, strlen, streq }
    };

    // Pass 1: declare every scalar-subset function.
    let mut funcs: HashMap<String, FuncSig> = HashMap::new();
    for f in &program.functions {
        if !is_native_subset(f) {
            continue;
        }
        let params: Vec<Ty> = f
            .params
            .iter()
            .filter_map(|(_, t)| Ty::of(*t))
            .collect();
        let mut sig = Signature::new(CallConv::SystemV);
        for t in &params {
            sig.params.push(AbiParam::new(t.cl()));
        }
        let ret = Ty::of(f.ret);
        if let Some(t) = ret {
            sig.returns.push(AbiParam::new(t.cl()));
        }
        let id = module
            .declare_function(f.name, Linkage::Local, &sig)
            .map_err(|e| NativeError::Backend(e.to_string()))?;
        funcs.insert(f.name.to_string(), FuncSig { id, params, ret });
    }
    if funcs.is_empty() {
        return Err(NativeError::Unsupported(
            "no scalar-subset functions to compile".to_string(),
        ));
    }

    // Pass 2: build bodies.
    let mut ctx = module.make_context();
    let mut fb_ctx = FunctionBuilderContext::new();
    for f in &program.functions {
        if !is_native_subset(f) {
            continue;
        }
        let sig = match funcs.get(f.name) {
            Some(s) => s,
            None => continue,
        };
        let mut sig_ir = Signature::new(CallConv::SystemV);
        for t in &sig.params {
            sig_ir.params.push(AbiParam::new(t.cl()));
        }
        if let Some(t) = sig.ret {
            sig_ir.returns.push(AbiParam::new(t.cl()));
        }
        ctx.func = Function::with_name_signature(
            cranelift_codegen::ir::UserFuncName::user(0, sig.id.as_u32()),
            sig_ir,
        );
        {
            let mut b = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            build_body(&mut b, f, &funcs, &helpers, &mut module)?;
            b.finalize();
        }
        module
            .define_function(sig.id, &mut ctx)
            .map_err(|e| NativeError::Backend(e.to_string()))?;
        module.clear_context(&mut ctx);
    }
    module
        .finalize_definitions()
        .map_err(|e| NativeError::Backend(e.to_string()))?;
    Ok(Jit { module, funcs })
}

struct BodyCx<'s, 'f, 'b> {
    vars: HashMap<&'s str, (Variable, Ty)>,
    builder: &'b mut FunctionBuilder<'f>,
}

fn declare_var<'f>(
    b: &mut FunctionBuilder<'_>,
    name: &'f str,
    ty: Ty,
    vars: &mut HashMap<&'f str, (Variable, Ty)>,
) {
    if vars.contains_key(name) {
        return;
    }
    let v = b.declare_var(ty.cl());
    vars.insert(name, (v, ty));
}

fn build_body<'s>(
    b: &mut FunctionBuilder<'_>,
    f: &FunctionBlock<'s>,
    funcs: &HashMap<String, FuncSig>,
    helpers: &Helpers,
    module: &mut JITModule,
) -> Result<(), NativeError> {
    let entry = b.create_block();
    b.append_block_params_for_function_params(entry);
    b.switch_to_block(entry);
    b.seal_block(entry);

    let mut vars: HashMap<&str, (Variable, Ty)> = HashMap::new();
    for (i, (name, t)) in f.params.iter().enumerate() {
        let ty = Ty::of(*t).ok_or_else(|| NativeError::Unsupported(format!("param {name}")))?;
        declare_var(b, name, ty, &mut vars);
        let (v, _) = *match vars.get(name) {
            Some(v) => v,
            None => return Err(NativeError::Backend("param var missing".into())),
        };
        let pv = b.block_params(entry)[i];
        b.def_var(v, pv);
    }
    let mut cx = BodyCx { vars, builder: b };
    let terminated = build_stmts(&mut cx, &f.body, funcs, helpers, module)?;
    if !terminated {
        // Falling off the end: return a zero value of the declared type.
        let ret = Ty::of(f.ret);
        match ret {
            None => {
                cx.builder.ins().return_(&[]);
            }
            Some(t) => {
                let z = zero(&mut cx, t);
                cx.builder.ins().return_(&[z]);
            }
        }
    }
    Ok(())
}

fn zero(cx: &mut BodyCx<'_, '_, '_>, t: Ty) -> cranelift_codegen::ir::Value {
    match t {
        Ty::Int | Ty::Bool => cx.builder.ins().iconst(t.cl(), 0),
        Ty::Float => cx.builder.ins().f64const(0.0),
        // empty string: a static 8-byte zero block
        Ty::Str => cx.builder.ins().iconst(types::I64, arena_push(Vec::new())),
    }
}

/// Returns true when every path through `stmts` ends in a return.
fn build_stmts<'s>(
    cx: &mut BodyCx<'s, '_, '_>,
    stmts: &[Stmt<'s>],
    funcs: &HashMap<String, FuncSig>,
    helpers: &Helpers,
    module: &mut JITModule,
) -> Result<bool, NativeError> {
    for (i, s) in stmts.iter().enumerate() {
        match s {
            Stmt::Let { name, expr, .. } | Stmt::Set { name, expr, .. } => {
                let v = build_expr(cx, expr, funcs, helpers, module)?;
                if let Some((var, ty)) = cx.vars.get(name).copied() {
                    if ty != v.ty {
                        return Err(NativeError::Unsupported(format!(
                            "variable {name} changes type in native subset"
                        )));
                    }
                    cx.builder.def_var(var, v.val);
                } else {
                    declare_var(cx.builder, name, v.ty, &mut cx.vars);
                    let (var, _) = *match cx.vars.get(name) {
                        Some(v) => v,
                        None => return Err(NativeError::Backend("var missing".into())),
                    };
                    cx.builder.def_var(var, v.val);
                }
            }
            Stmt::Return { expr, .. } => {
                match expr {
                    Some(e) => {
                        let v = build_expr(cx, e, funcs, helpers, module)?;
                        cx.builder.ins().return_(&[v.val]);
                    }
                    None => {
                        cx.builder.ins().return_(&[]);
                    }
                }
                return Ok(i + 1 == stmts.len());
            }
            Stmt::If { cond, then, els, .. } => {
                let c = build_expr(cx, cond, funcs, helpers, module)?;
                if c.ty != Ty::Bool {
                    return Err(NativeError::Unsupported(
                        "if condition must be boolean in native subset".into(),
                    ));
                }
                let then_b = cx.builder.create_block();
                let else_b = cx.builder.create_block();
                let merge = cx.builder.create_block();
                cx.builder.ins().brif(c.val, then_b, &[], else_b, &[]);

                cx.builder.switch_to_block(then_b);
                cx.builder.seal_block(then_b);
                let t_term = build_stmts(cx, then, funcs, helpers, module)?;
                if !t_term {
                    cx.builder.ins().jump(merge, &[]);
                }

                cx.builder.switch_to_block(else_b);
                cx.builder.seal_block(else_b);
                let e_term = build_stmts(cx, els, funcs, helpers, module)?;
                if !e_term {
                    cx.builder.ins().jump(merge, &[]);
                }

                cx.builder.switch_to_block(merge);
                if t_term && e_term {
                    if i + 1 == stmts.len() {
                        cx.builder.seal_block(merge);
                        return Ok(true);
                    }
                    return Err(NativeError::Unsupported(
                        "unreachable statements after diverging if".into(),
                    ));
                }
                cx.builder.seal_block(merge);
            }
            Stmt::While { cond, body, .. } => {
                let head = cx.builder.create_block();
                let body_b = cx.builder.create_block();
                let exit = cx.builder.create_block();
                cx.builder.ins().jump(head, &[]);
                cx.builder.switch_to_block(head);
                let c = build_expr(cx, cond, funcs, helpers, module)?;
                if c.ty != Ty::Bool {
                    return Err(NativeError::Unsupported(
                        "while condition must be boolean in native subset".into(),
                    ));
                }
                cx.builder.ins().brif(c.val, body_b, &[], exit, &[]);
                // the header is sealed only after the back-edge jump exists:
                // cranelift requires all predecessors before sealing

                cx.builder.switch_to_block(body_b);
                let body_term = build_stmts(cx, body, funcs, helpers, module)?;
                if !body_term {
                    cx.builder.ins().jump(head, &[]);
                }
                cx.builder.seal_block(body_b);
                cx.builder.seal_block(head);

                cx.builder.switch_to_block(exit);
                cx.builder.seal_block(exit);
            }
            Stmt::Call { expr, .. } => {
                build_expr(cx, expr, funcs, helpers, module)?;
            }
        }
    }
    Ok(false)
}

fn build_expr<'s>(
    cx: &mut BodyCx<'s, '_, '_>,
    e: &Expr<'s>,
    funcs: &HashMap<String, FuncSig>,
    helpers: &Helpers,
    module: &mut JITModule,
) -> Result<V, NativeError> {
    let v = match &e.kind {
        ExprKind::Int(n) => V {
            val: cx.builder.ins().iconst(types::I64, *n),
            ty: Ty::Int,
        },
        ExprKind::Float(x) => V {
            val: cx.builder.ins().f64const(*x),
            ty: Ty::Float,
        },
        ExprKind::Bool(x) => V {
            val: cx.builder.ins().iconst(types::I8, i64::from(*x)),
            ty: Ty::Bool,
        },
        ExprKind::Str(text) => {
            let id = DATA_N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dname = format!("mdx_str_{id}");
            let data_id = module
                .declare_data(&dname, Linkage::Local, false, false)
                .map_err(|e| NativeError::Backend(e.to_string()))?;
            let mut desc = cranelift_module::DataDescription::new();
            desc.define(block_of(text).into_boxed_slice());
            module
                .define_data(data_id, &desc)
                .map_err(|e| NativeError::Backend(e.to_string()))?;
            let gv = module.declare_data_in_func(data_id, &mut cx.builder.func);
            V {
                val: cx.builder.ins().global_value(types::I64, gv),
                ty: Ty::Str,
            }
        }
        ExprKind::Ident(name) => {
            let (var, ty) = match cx.vars.get(name) {
                Some(v) => *v,
                None => {
                    return Err(NativeError::Unsupported(format!(
                        "unknown identifier {name} in native subset"
                    )))
                }
            };
            V {
                val: cx.builder.use_var(var),
                ty,
            }
        }
        ExprKind::Unary(UnOp::Neg, inner) => {
            let v = build_expr(cx, inner, funcs, helpers, module)?;
            match v.ty {
                Ty::Int => V {
                    val: cx.builder.ins().ineg(v.val),
                    ty: Ty::Int,
                },
                Ty::Float => V {
                    val: cx.builder.ins().fneg(v.val),
                    ty: Ty::Float,
                },
                Ty::Bool | Ty::Str => {
                    return Err(NativeError::Unsupported(
                        "cannot negate this type in native subset".into(),
                    ))
                }
            }
        }
        ExprKind::Unary(UnOp::Not, inner) => {
            let v = build_expr(cx, inner, funcs, helpers, module)?;
            if v.ty != Ty::Bool {
                return Err(NativeError::Unsupported(
                    "!/not needs a boolean operand in native subset".into(),
                ));
            }
            let one = cx.builder.ins().iconst(types::I8, 1);
            V {
                val: cx.builder.ins().bxor(v.val, one),
                ty: Ty::Bool,
            }
        }
        ExprKind::Binary(op, l, r) => build_binary(cx, op.clone(), l, r, funcs, helpers, module)?,
        ExprKind::Call("len", args) if args.len() == 1 => {
            let v = build_expr(cx, &args[0], funcs, helpers, module)?;
            if v.ty != Ty::Str {
                return Err(NativeError::Unsupported(
                    "native len() only supports strings (no lists/maps yet)".into(),
                ));
            }
            let callee = module.declare_func_in_func(helpers.strlen, &mut cx.builder.func);
            let call = cx.builder.ins().call(callee, &[v.val]);
            let results = cx.builder.inst_results(call);
            match results.first() {
                Some(v) => V { val: *v, ty: Ty::Int },
                None => return Err(NativeError::Backend("strlen produced no value".into())),
            }
        }
        ExprKind::Call(name, args) => {
            let sig = match funcs.get(*name) {
                Some(s) => s,
                None => {
                    return Err(NativeError::Unsupported(format!(
                        "call to non-native function {name} in native subset"
                    )))
                }
            };
            if args.len() != sig.params.len() {
                return Err(NativeError::Unsupported(format!(
                    "arity mismatch in call to {name}"
                )));
            }
            let mut argv = Vec::with_capacity(args.len());
            for (a, want) in args.iter().zip(&sig.params) {
                let v = build_expr(cx, a, funcs, helpers, module)?;
                if v.ty != *want {
                    return Err(NativeError::Unsupported(format!(
                        "type mismatch in call to {name}: expected {want:?}, got {:?}",
                        v.ty
                    )));
                }
                argv.push(v.val);
            }
            let callee = module.declare_func_in_func(sig.id, &mut cx.builder.func);
            let call = cx.builder.ins().call(callee, &argv);
            let results = cx.builder.inst_results(call);
            match (sig.ret, results.first()) {
                (Some(t), Some(v)) => V { val: *v, ty: t },
                (None, _) => {
                    return Err(NativeError::Unsupported(
                        "void call used as a value in native subset".into(),
                    ))
                }
                (Some(_), None) => {
                    return Err(NativeError::Backend("call produced no value".into()))
                }
            }
        }
        other => {
            return Err(NativeError::Unsupported(format!(
                "expression form {other:?} not in native subset"
            )))
        }
    };
    Ok(v)
}

fn build_binary<'s>(
    cx: &mut BodyCx<'s, '_, '_>,
    op: BinOp,
    l: &Expr<'s>,
    r: &Expr<'s>,
    funcs: &HashMap<String, FuncSig>,
    helpers: &Helpers,
    module: &mut JITModule,
) -> Result<V, NativeError> {
    // boolean operators first: operands must be bool
    if matches!(op, BinOp::And | BinOp::Or) {
        let lv = build_expr(cx, l, funcs, helpers, module)?;
        let rv = build_expr(cx, r, funcs, helpers, module)?;
        if lv.ty != Ty::Bool || rv.ty != Ty::Bool {
            return Err(NativeError::Unsupported(
                "&&/|| need boolean operands in native subset".into(),
            ));
        }
        let val = match op {
            BinOp::And => cx.builder.ins().band(lv.val, rv.val),
            _ => cx.builder.ins().bor(lv.val, rv.val),
        };
        return Ok(V { val, ty: Ty::Bool });
    }
    let lv = build_expr(cx, l, funcs, helpers, module)?;
    let rv = build_expr(cx, r, funcs, helpers, module)?;
    if lv.ty != rv.ty {
        return Err(NativeError::Unsupported(
            "no implicit number/float conversion in native subset".into(),
        ));
    }
    if lv.ty == Ty::Str {
        return match op {
            BinOp::Add => {
                let callee = module.declare_func_in_func(helpers.concat, &mut cx.builder.func);
                let call = cx.builder.ins().call(callee, &[lv.val, rv.val]);
                let results = cx.builder.inst_results(call);
                match results.first() {
                    Some(v) => Ok(V { val: *v, ty: Ty::Str }),
                    None => Err(NativeError::Backend("concat produced no value".into())),
                }
            }
            BinOp::Eq | BinOp::Ne => {
                let callee = module.declare_func_in_func(helpers.streq, &mut cx.builder.func);
                let call = cx.builder.ins().call(callee, &[lv.val, rv.val]);
                let results = cx.builder.inst_results(call);
                let eq = match results.first() {
                    Some(v) => *v,
                    None => return Err(NativeError::Backend("streq produced no value".into())),
                };
                let z = cx.builder.ins().iconst(types::I64, 0);
                let cc = if matches!(op, BinOp::Eq) { IntCC::NotEqual } else { IntCC::Equal };
                let cmp = cx.builder.ins().icmp(cc, eq, z);
                Ok(V { val: cmp, ty: Ty::Bool })
            }
            _ => Err(NativeError::Unsupported(format!(
                "operator on strings not in native subset"
            ))),
        };
    }
    let b = &mut *cx.builder;
    let v = match (&op, lv.ty) {
        (BinOp::Add, Ty::Int) => V { val: b.ins().iadd(lv.val, rv.val), ty: Ty::Int },
        (BinOp::Sub, Ty::Int) => V { val: b.ins().isub(lv.val, rv.val), ty: Ty::Int },
        (BinOp::Mul, Ty::Int) => V { val: b.ins().imul(lv.val, rv.val), ty: Ty::Int },
        (BinOp::Div, Ty::Int) => V { val: b.ins().sdiv(lv.val, rv.val), ty: Ty::Int },
        (BinOp::Rem, Ty::Int) => V { val: b.ins().srem(lv.val, rv.val), ty: Ty::Int },
        (BinOp::Add, Ty::Float) => V { val: b.ins().fadd(lv.val, rv.val), ty: Ty::Float },
        (BinOp::Sub, Ty::Float) => V { val: b.ins().fsub(lv.val, rv.val), ty: Ty::Float },
        (BinOp::Mul, Ty::Float) => V { val: b.ins().fmul(lv.val, rv.val), ty: Ty::Float },
        (BinOp::Div, Ty::Float) => V { val: b.ins().fdiv(lv.val, rv.val), ty: Ty::Float },
        (BinOp::Rem, Ty::Float) => {
            return Err(NativeError::Unsupported(
                "% is not defined on float in mdx".into(),
            ))
        }
        (BinOp::Eq | BinOp::Ne, Ty::Bool) => {
            let cc = if matches!(op, BinOp::Eq) { IntCC::Equal } else { IntCC::NotEqual };
            let cmp = b.ins().icmp(cc, lv.val, rv.val);
            V { val: cmp, ty: Ty::Bool }
        }
        (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, Ty::Int) => {
            let cc = match op {
                BinOp::Eq => IntCC::Equal,
                BinOp::Ne => IntCC::NotEqual,
                BinOp::Lt => IntCC::SignedLessThan,
                BinOp::Le => IntCC::SignedLessThanOrEqual,
                BinOp::Gt => IntCC::SignedGreaterThan,
                _ => IntCC::SignedGreaterThanOrEqual,
            };
            let cmp = b.ins().icmp(cc, lv.val, rv.val);
            V { val: cmp, ty: Ty::Bool }
        }
        (BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge, Ty::Float) => {
            let cc = match op {
                BinOp::Eq => FloatCC::Equal,
                BinOp::Ne => FloatCC::NotEqual,
                BinOp::Lt => FloatCC::LessThan,
                BinOp::Le => FloatCC::LessThanOrEqual,
                BinOp::Gt => FloatCC::GreaterThan,
                _ => FloatCC::GreaterThanOrEqual,
            };
            let cmp = b.ins().fcmp(cc, lv.val, rv.val);
            V { val: cmp, ty: Ty::Bool }
        }
        _ => {
            return Err(NativeError::Unsupported(format!(
                "operator on {:?} not in native subset",
                lv.ty
            )))
        }
    };
    Ok(v)
}
