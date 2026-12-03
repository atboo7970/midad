//! Native (Cranelift JIT) compilation for the statically typed, all-integer
//! subset of mdx. The interpreter stays the fallback for everything else.
//!
//! Subset v1: functions whose params and return type are all `int`; bodies may
//! use let/set/return/if/while, integer and boolean literals, identifiers,
//! unary -/!, binary arithmetic/comparison/and/or, and calls to other
//! compiled int functions. Anything outside the subset is reported as
//! `NativeError::Unsupported` so the caller can fall back to the interpreter.
#![deny(clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;

use cranelift_codegen::ir::{types, AbiParam, Function, InstBuilder, Signature};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Variable};
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module};

use mdx_core::ast::{BinOp, Expr, ExprKind, FunctionBlock, Program, Stmt, Type, UnOp};

#[derive(Debug)]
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

/// True when a function is inside the all-int typed subset.
pub fn is_int_subset(f: &FunctionBlock<'_>) -> bool {
    f.ret == Type::Int && f.params.iter().all(|(_, t)| *t == Type::Int)
}

struct FuncSig {
    id: FuncId,
    arity: usize,
}

/// A JIT-compiled set of int functions from one program.
pub struct Jit {
    module: JITModule,
    funcs: HashMap<String, FuncSig>,
}

impl Jit {
    /// Call a compiled function by name. Trapping code (e.g. integer division
    /// by zero) is undefined for now; the interpreter handles those checks.
    pub fn call(&mut self, name: &str, args: &[i64]) -> Result<i64, NativeError> {
        let sig = self
            .funcs
            .get(name)
            .ok_or_else(|| NativeError::UnknownFunction(name.to_string()))?;
        if args.len() != sig.arity {
            return Err(NativeError::Unsupported(format!(
                "arity mismatch calling {name}: want {}, got {}",
                sig.arity,
                args.len()
            )));
        }
        let ptr = self.module.get_finalized_function(sig.id);
        let v = match args.len() {
            0 => unsafe {
                let f: fn() -> i64 = std::mem::transmute(ptr);
                f()
            },
            1 => unsafe {
                let f: fn(i64) -> i64 = std::mem::transmute(ptr);
                f(args[0])
            },
            2 => unsafe {
                let f: fn(i64, i64) -> i64 = std::mem::transmute(ptr);
                f(args[0], args[1])
            },
            3 => unsafe {
                let f: fn(i64, i64, i64) -> i64 = std::mem::transmute(ptr);
                f(args[0], args[1], args[2])
            },
            n => {
                return Err(NativeError::Unsupported(format!(
                    "native calls support at most 3 args for now, got {n}"
                )))
            }
        };
        Ok(v)
    }
}

/// Compile every all-int function in the program into one JIT module.
pub fn compile(program: &Program<'_>) -> Result<Jit, NativeError> {
    let mut flags = settings::builder();
    flags
        .set("opt_level", "speed")
        .map_err(|e| NativeError::Backend(e.to_string()))?;
    let isa = cranelift_native::builder()
        .map_err(|e| NativeError::Backend(e.to_string()))?
        .finish(settings::Flags::new(flags))
        .map_err(|e| NativeError::Backend(e.to_string()))?;
    let mut module = JITModule::new(JITBuilder::with_isa(
        isa,
        cranelift_module::default_libcall_names(),
    ));

    // Pass 1: declare every int-subset function.
    let mut funcs: HashMap<String, FuncSig> = HashMap::new();
    for f in &program.functions {
        if !is_int_subset(f) {
            continue;
        }
        let mut sig = Signature::new(CallConv::SystemV);
        for _ in &f.params {
            sig.params.push(AbiParam::new(types::I64));
        }
        sig.returns.push(AbiParam::new(types::I64));
        let id = module
            .declare_function(f.name, Linkage::Local, &sig)
            .map_err(|e| NativeError::Backend(e.to_string()))?;
        funcs.insert(
            f.name.to_string(),
            FuncSig {
                id,
                arity: f.params.len(),
            },
        );
    }
    if funcs.is_empty() {
        return Err(NativeError::Unsupported(
            "no all-int functions to compile".to_string(),
        ));
    }

    // Pass 2: build bodies.
    let mut ctx = module.make_context();
    let mut fb_ctx = FunctionBuilderContext::new();
    for f in &program.functions {
        if !is_int_subset(f) {
            continue;
        }
        let sig = match funcs.get(f.name) {
            Some(s) => s,
            None => continue,
        };
        let mut sig_ir = Signature::new(CallConv::SystemV);
        for _ in &f.params {
            sig_ir.params.push(AbiParam::new(types::I64));
        }
        sig_ir.returns.push(AbiParam::new(types::I64));
        ctx.func = Function::with_name_signature(
            cranelift_codegen::ir::UserFuncName::user(0, sig.id.as_u32()),
            sig_ir,
        );
        {
            let mut b = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            build_body(&mut b, f, &funcs, &mut module)?;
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
    vars: HashMap<&'s str, Variable>,
    builder: &'b mut FunctionBuilder<'f>,
}

fn declare_var<'f>(b: &mut FunctionBuilder<'_>, name: &'f str, vars: &mut HashMap<&'f str, Variable>) {
    if vars.contains_key(name) {
        return;
    }
    let v = b.declare_var(types::I64);
    vars.insert(name, v);
}

fn build_body<'s>(
    b: &mut FunctionBuilder<'_>,
    f: &FunctionBlock<'s>,
    funcs: &HashMap<String, FuncSig>,
    module: &mut JITModule,
) -> Result<(), NativeError> {
    let entry = b.create_block();
    b.append_block_params_for_function_params(entry);
    b.switch_to_block(entry);
    b.seal_block(entry);

    let mut vars: HashMap<&str, Variable> = HashMap::new();
    for (i, (name, _)) in f.params.iter().enumerate() {
        declare_var(b, name, &mut vars);
        let v = *match vars.get(name) {
            Some(v) => v,
            None => return Err(NativeError::Backend("param var missing".into())),
        };
        let pv = b.block_params(entry)[i];
        b.def_var(v, pv);
    }
    let mut cx = BodyCx { vars, builder: b };
    let terminated = build_stmts(&mut cx, &f.body, funcs, module)?;
    if !terminated {
        let zero = cx.builder.ins().iconst(types::I64, 0);
        cx.builder.ins().return_(&[zero]);
    }
    Ok(())
}

/// Returns true when every path through `stmts` ends in a return.
fn build_stmts<'s>(
    cx: &mut BodyCx<'s, '_, '_>,
    stmts: &[Stmt<'s>],
    funcs: &HashMap<String, FuncSig>,
    module: &mut JITModule,
) -> Result<bool, NativeError> {
    for (i, s) in stmts.iter().enumerate() {
        match s {
            Stmt::Let { name, expr, span: _, .. } | Stmt::Set { name, expr, .. } => {
                let v = build_expr(cx, expr, funcs, module)?;
                declare_var(cx.builder, name, &mut cx.vars);
                let var = *match cx.vars.get(name) {
                    Some(v) => v,
                    None => return Err(NativeError::Backend("var missing".into())),
                };
                cx.builder.def_var(var, v);
            }
            Stmt::Return { expr, .. } => {
                let v = match expr {
                    Some(e) => build_expr(cx, e, funcs, module)?,
                    None => cx.builder.ins().iconst(types::I64, 0),
                };
                cx.builder.ins().return_(&[v]);
                return Ok(i + 1 == stmts.len());
            }
            Stmt::If {
                cond,
                then,
                els,
                ..
            } => {
                let c = build_expr(cx, cond, funcs, module)?;
                let then_b = cx.builder.create_block();
                let else_b = cx.builder.create_block();
                let merge = cx.builder.create_block();
                cx.builder.ins().brif(c, then_b, &[], else_b, &[]);

                cx.builder.switch_to_block(then_b);
                cx.builder.seal_block(then_b);
                let t_term = build_stmts(cx, then, funcs, module)?;
                if !t_term {
                    cx.builder.ins().jump(merge, &[]);
                }

                cx.builder.switch_to_block(else_b);
                cx.builder.seal_block(else_b);
                let e_term = build_stmts(cx, els, funcs, module)?;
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
                let c = build_expr(cx, cond, funcs, module)?;
                cx.builder.ins().brif(c, body_b, &[], exit, &[]);
                cx.builder.seal_block(head);

                cx.builder.switch_to_block(body_b);
                build_stmts(cx, body, funcs, module)?;
                cx.builder.ins().jump(head, &[]);
                cx.builder.seal_block(body_b);

                cx.builder.switch_to_block(exit);
                cx.builder.seal_block(exit);
            }
            Stmt::Call { expr, .. } => {
                build_expr(cx, expr, funcs, module)?;
            }
        }
    }
    Ok(false)
}

fn build_expr<'s>(
    cx: &mut BodyCx<'s, '_, '_>,
    e: &Expr<'s>,
    funcs: &HashMap<String, FuncSig>,
    module: &mut JITModule,
) -> Result<cranelift_codegen::ir::Value, NativeError> {
    use cranelift_codegen::ir::condcodes::IntCC;
    let b = &mut *cx.builder;
    let v = match &e.kind {
        ExprKind::Int(n) => b.ins().iconst(types::I64, *n),
        ExprKind::Bool(x) => b.ins().iconst(types::I64, i64::from(*x)),
        ExprKind::Ident(name) => {
            let var = match cx.vars.get(name) {
                Some(v) => *v,
                None => {
                    return Err(NativeError::Unsupported(format!(
                        "unknown identifier {name} in native subset"
                    )))
                }
            };
            b.use_var(var)
        }
        ExprKind::Unary(UnOp::Neg, inner) => {
            let v = build_expr(cx, inner, funcs, module)?;
            cx.builder.ins().ineg(v)
        }
        ExprKind::Unary(UnOp::Not, inner) => {
            let v = build_expr(cx, inner, funcs, module)?;
            let z = cx.builder.ins().iconst(types::I64, 0);
            let cmp = cx.builder.ins().icmp(IntCC::Equal, v, z);
            cx.builder.ins().uextend(types::I64, cmp)
        }
        ExprKind::Binary(op, l, r) => {
            let lv = build_expr(cx, l, funcs, module)?;
            let rv = build_expr(cx, r, funcs, module)?;
            let b = &mut *cx.builder;
            match op {
                BinOp::Add => b.ins().iadd(lv, rv),
                BinOp::Sub => b.ins().isub(lv, rv),
                BinOp::Mul => b.ins().imul(lv, rv),
                BinOp::Div => b.ins().sdiv(lv, rv),
                BinOp::Rem => b.ins().srem(lv, rv),
                BinOp::And => b.ins().band(lv, rv),
                BinOp::Or => b.ins().bor(lv, rv),
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    let cc = match op {
                        BinOp::Eq => IntCC::Equal,
                        BinOp::Ne => IntCC::NotEqual,
                        BinOp::Lt => IntCC::SignedLessThan,
                        BinOp::Le => IntCC::SignedLessThanOrEqual,
                        BinOp::Gt => IntCC::SignedGreaterThan,
                        _ => IntCC::SignedGreaterThanOrEqual,
                    };
                    let cmp = b.ins().icmp(cc, lv, rv);
                    b.ins().uextend(types::I64, cmp)
                }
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
            if args.len() != sig.arity {
                return Err(NativeError::Unsupported(format!(
                    "arity mismatch in call to {name}"
                )));
            }
            let mut argv = Vec::with_capacity(args.len());
            for a in args {
                argv.push(build_expr(cx, a, funcs, module)?);
            }
            let callee = module.declare_func_in_func(sig.id, &mut cx.builder.func);
            let call = cx.builder.ins().call(callee, &argv);
            let results = cx.builder.inst_results(call);
            match results.first() {
                Some(v) => *v,
                None => return Err(NativeError::Backend("call produced no value".into())),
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
