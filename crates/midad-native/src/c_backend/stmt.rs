//! Statement lowering: blocks, scopes, returns, `par` workers.
use super::*;

impl<'a> Emitter<'a> {
    pub(super) fn block(&mut self, stmts: &'a [Stmt<'a>], indent: usize) -> Result<(), NativeError> {
        self.block_with(stmts, indent, Vec::new())
    }

    /// Whether evaluating this expression can allocate: a call to anything but
    /// a scalar builtin, a literal list or map, a string concatenation.
    pub(super) fn allocs(&self, e: &Expr<'a>) -> bool {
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
    pub(super) fn release_scopes(&self, from: usize, pad: &str) -> String {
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
    pub(super) fn block_with(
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
    pub(super) fn emit_return(&mut self, pad: &str, val: Option<String>) {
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

    pub(super) fn stmt(&mut self, s: &'a Stmt<'a>, indent: usize) -> Result<(), NativeError> {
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
                // The variable's own type, not the expression's: `let s = 0;`
                // is a C `long`, and `s = get(m, k)` hands it a boxed `MxVal`.
                // Emitting the assignment without unboxing was a compile error
                // in C ("incompatible type for argument 1 of 'mx_rel_v'"), found
                // by the `db` benchmark: a typed local takes the value unboxed,
                // which is what the local's type says it holds.
                let (target, vt) = if let Some(vt) = self.vars.get(name).copied() {
                    (name.to_string(), vt)
                } else if let Some(st) = self.states.get(name).copied() {
                    if st != t {
                        return Err(refuse(&format!("assigning a different type to `{name}`")));
                    }
                    (format!("st_{name}"), st)
                } else {
                    return Err(refuse(&format!("assigning to unknown `{name}`")));
                };
                let name: &str = target.as_str();
                // `s = s + x` appends in place when the analysis proved `s` is
                // the only holder of its buffer, which turns a quadratic append
                // loop into a linear one without changing what any other
                // reference sees.
                if vt == Cty::Str && t == Cty::Str {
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
                let v = self.coerce(t, vt, v)?;
                if vt.heap() {
                    let _ = writeln!(
                        self.out,
                        "{pad}{{ {} mx_n = {}; {} {name} = mx_n; }}",
                        vt.c(),
                        vt.retain(&v),
                        vt.release(name)
                    );
                } else {
                    let _ = writeln!(self.out, "{pad}{name} = {v};");
                }
            }
            Stmt::Return { expr, .. } => match expr {
                Some(e) => {
                    // Same unbox as an assignment: a `return get(m, k)` in a
                    // function declared `: int` hands back a boxed value, and
                    // the epilogue stores it in a `long`.
                    let t = self.ty(e)?;
                    let v = self.expr(e)?;
                    let v = match self.ret {
                        Some(rt) => self.coerce(t, rt, v)?,
                        None => v,
                    };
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
                // One step of the request budget per iteration. It sits at the
                // top of the loop, not the bottom, so a `continue` passes
                // through it too.
                if self.budget {
                    let _ = writeln!(self.out, "{pad}  MX_BUDGET_TICK();");
                }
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
                // `put(m, k, v)` answers a new map in the interpreter, so a bare
                // statement throws that answer away and leaves the original
                // alone. The C runtime grows the map in place, so the same
                // statement would change it. Refuse rather than pick one of the
                // two meanings. `push`, `set_at` and `sort` are statements by
                // definition now (the mutation rule), so they are emitted.
                if let ExprKind::Call(name, args) = &expr.kind {
                    if matches!(*name, "put") && !args.is_empty() {
                        return Err(NativeError::Unsupported(format!(
                            "`{name}(...)` as a statement throws its result away, and the interpreter leaves the map unchanged; a native build changes it in place, so this refuses instead of disagreeing."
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
    pub(super) fn emit_par_workers(&mut self) -> Result<(), NativeError> {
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
