#![allow(clippy::expect_used)]
//! Tests for the Cranelift native subset: ints, floats, booleans, early returns.
use midad_native::{compile, compile_object, ErrVal, Ret};

/// The runtime archive the whole-program builds link against. `cargo test` runs
/// with the crate directory as the working directory, so the default relative
/// path in the library would miss it: find it from the manifest directory and
/// point `MIDAD_RT_A` at it, which the library reads.
fn runtime_archive_ready() -> bool {
    if std::env::var("MIDAD_RT_A").is_ok() {
        return true;
    }
    let archive = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/release/libmidad_rt.a");
    if !archive.exists() {
        return false;
    }
    std::env::set_var("MIDAD_RT_A", &archive);
    true
}

fn prog(body: &str) -> midad_core::ast::Program<'static> {
    let src = format!("---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  fs_read: [\"/tmp/mdx_stdlib_test.txt\"]\n  fs_write: [\"/tmp/mdx_stdlib_test.txt\"]\n---\n{body}\n```exec\nprint(\"x\");\n```\n");
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.iter().all(|x| x.is_warning()), "static errors: {d:?}");
    p.expect("program")
}

#[test]
fn int_fib_still_works() {
    let p = prog("```fn\nfunction fib(n: number): number {\n  if (n < 2) {\n    return n;\n  }\n  return fib(n - 1) + fib(n - 2);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("fib", &[Ret::Int(20)]), Ok(Ret::Int(6765)));
}

#[test]
fn float_arithmetic() {
    let p = prog("```fn\nfunction area2(r: number): float {\n  const pi = 3.141592653589793;\n  const rf = 2.0;\n  return pi * rf * rf;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    match j.call("area2", &[Ret::Int(1)]) {
        Ok(Ret::Float(v)) => assert!((v - 12.566370614359172).abs() < 1e-12, "{v}"),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn bool_return_and_early_returns() {
    let p = prog("```fn\nfunction is_prime(n: number): boolean {\n  if (n < 2) {\n    return false;\n  }\n  let i = 2;\n  while (i * i <= n) {\n    if (n % i == 0) {\n      return false;\n    }\n    i = i + 1;\n  }\n  return true;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("is_prime", &[Ret::Int(97)]), Ok(Ret::Bool(true)));
    assert_eq!(j.call("is_prime", &[Ret::Int(91)]), Ok(Ret::Bool(false)));
    assert_eq!(j.call("is_prime", &[Ret::Int(1)]), Ok(Ret::Bool(false)));
}

#[test]
fn bool_ops_and_not() {
    let p = prog("```fn\nfunction pick(a: number, b: number): boolean {\n  const big = a > 10 && b > 10;\n  const any = a > 10 || b > 10;\n  if (!big && any) {\n    return true;\n  }\n  return false;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("pick", &[Ret::Int(20), Ret::Int(1)]), Ok(Ret::Bool(true)));
    assert_eq!(j.call("pick", &[Ret::Int(20), Ret::Int(30)]), Ok(Ret::Bool(false)));
    assert_eq!(j.call("pick", &[Ret::Int(1), Ret::Int(2)]), Ok(Ret::Bool(false)));
}

#[test]
fn void_function_compiles() {
    let p = prog("```fn\nfunction noop(n: number) {\n  let x = n;\n  while (x > 0) {\n    x = x - 1;\n  }\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("noop", &[Ret::Int(10)]), Ok(Ret::Void));
}

#[test]
fn mixed_int_float_rejected() {
    // the static checker rejects mixing number and float before native sees it
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```exec\nprint(\"x\");\n```\n```fn\nfunction bad(n: number): float {\n  return n + 1.5;\n}\n```\n";
    let (_, d) = midad_core::analyze(src);
    assert!(d.iter().any(|x| x.code == "E0230"), "{d:?}");
}

#[test]
fn const_is_immutable_in_native_too() {
    // const reassignment is caught statically (E0234), so analyze rejects it
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```fn\nfunction f(n: number): number {\n  const x = 1;\n  x = 2;\n  return x;\n}\n```\n";
    let (_, d) = midad_core::analyze(src);
    assert!(d.iter().any(|x| x.code == "E0234"), "{d:?}");
}

#[test]
fn string_concat_and_len() {
    let p = prog("```fn\nfunction shout(word: string): string {\n  const big = word + \"!\";\n  return big + big;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("shout", &[Ret::Str("hey".to_string())]),
        Ok(Ret::Str("hey!hey!".to_string()))
    );
}

#[test]
fn string_len_and_equality() {
    let p = prog("```fn\nfunction same_len(a: string, b: string): boolean {\n  if (a == b) {\n    return true;\n  }\n  return len(a) == len(b);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("same_len", &[Ret::Str("ab".to_string()), Ret::Str("ab".to_string())]),
        Ok(Ret::Bool(true))
    );
    assert_eq!(
        j.call("same_len", &[Ret::Str("ab".to_string()), Ret::Str("xy".to_string())]),
        Ok(Ret::Bool(true))
    );
    assert_eq!(
        j.call("same_len", &[Ret::Str("ab".to_string()), Ret::Str("xyz".to_string())]),
        Ok(Ret::Bool(false))
    );
}

#[test]
fn string_literal_only_function() {
    let p = prog("```fn\nfunction greet(): string {\n  return \"hello\" + \" \" + \"mdx\";\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("greet", &[]), Ok(Ret::Str("hello mdx".to_string())));
}

#[test]
fn aot_object_compiles_and_exports_entry() {
    let p = prog("```fn\nfunction double_it(n: number): number {\n  return n * 2;\n}\n```\n");
    let (obj, funcs) = compile_object(&p, "double_it").expect("compile_object");
    assert!(obj.len() >= 4);
    assert!(funcs.contains_key("double_it"));
    // The Cranelift object backend emits the host's object format, so the
    // header is Mach-O on macOS and ELF elsewhere. Checked per target: asserting
    // ELF everywhere failed on a Mac, where it is Mach-O.
    let magic = &obj[0..4];
    if cfg!(target_os = "macos") {
        assert_eq!(magic, b"\xcf\xfa\xed\xfe", "a macOS object file starts with MH_MAGIC_64");
    } else {
        assert_eq!(magic, b"\x7fELF", "an object file on this target starts with the ELF magic");
    }
}

#[test]
fn string_memory_is_reclaimed() {
    // 100k concat iterations: with the old arena this would pin ~10 GB and
    // get the process OOM-killed; with refcounting it reuses memory.
    let p = prog("```fn\nfunction build(n: number): number {\n  let s = \"\";\n  let i = 0;\n  while (i < n) {\n    s = s + \"ab\";\n    i = i + 1;\n  }\n  return len(s);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("build", &[Ret::Int(100000)]), Ok(Ret::Int(200000)));
}

#[test]
fn stdlib_files_roundtrip() {
    let p = prog("```fn\nfunction roundtrip(data: string): string {\n  if (is_ok(write_file(\"/tmp/mdx_stdlib_test.txt\", data))) {\n    return unwrap_or(read_file(\"/tmp/mdx_stdlib_test.txt\"), \"read failed\");\n  }\n  return \"write failed\";\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("roundtrip", &[Ret::Str("hello mdx".to_string())]),
        Ok(Ret::Str("hello mdx".to_string()))
    );
}

#[test]
fn stdlib_json_get() {
    let p = prog("```fn\nfunction name_of(doc: string): string {\n  return unwrap_or(json_get(doc, \"name\"), \"\");\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("name_of", &[Ret::Str("{\"name\": \"mdx\", \"v\": 1}".to_string())]),
        Ok(Ret::Str("mdx".to_string()))
    );
}

#[test]
fn stdlib_json_nested_path() {
    let p = prog("```fn\nfunction city_of(doc: string): string {\n  return unwrap_or(json_get(doc, \"user.address.city\"), \"\");\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("city_of", &[Ret::Str("{\"user\": {\"address\": {\"city\": \"Cairo\"}}}".to_string())]),
        Ok(Ret::Str("Cairo".to_string()))
    );
}

#[test]
fn int_division_works_and_zero_guard_compiles() {
    let p = prog("```fn\nfunction div(a: number, b: number): number {\n  return idiv(a, b);\n}\nfunction rem(a: number, b: number): number {\n  return a % b;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("div", &[Ret::Int(20), Ret::Int(3)]), Ok(Ret::Int(6)));
    // idiv floors, so a negative numerator goes down, not toward zero.
    assert_eq!(j.call("div", &[Ret::Int(-20), Ret::Int(3)]), Ok(Ret::Int(-7)));
    assert_eq!(j.call("rem", &[Ret::Int(20), Ret::Int(3)]), Ok(Ret::Int(2)));
}

#[test]
fn int_option_return_and_unwrap() {
    let p = prog("```fn\nfunction pick(a: number, b: number): number? {\n  if (a > b) {\n    return Some(a);\n  }\n  return None;\n}\nfunction best(a: number, b: number): number {\n  return unwrap_or(pick(a, b), 0);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("pick", &[Ret::Int(7), Ret::Int(3)]), Ok(Ret::OptInt(Some(7))));
    assert_eq!(j.call("pick", &[Ret::Int(1), Ret::Int(3)]), Ok(Ret::OptInt(None)));
    assert_eq!(j.call("best", &[Ret::Int(1), Ret::Int(3)]), Ok(Ret::Int(0)));
    assert_eq!(j.call("best", &[Ret::Int(9), Ret::Int(3)]), Ok(Ret::Int(9)));
}

#[test]
fn int_option_if_let_binds_payload() {
    let p = prog("```fn\nfunction twice_if(a: number, b: number): number {\n  let out = 0;\n  if let Some(v) = pick(a, b) {\n    out = v * 2;\n  }\n  return out;\n}\nfunction pick(a: number, b: number): number? {\n  if (a > b) {\n    return Some(a);\n  }\n  return None;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("twice_if", &[Ret::Int(7), Ret::Int(3)]), Ok(Ret::Int(14)));
    assert_eq!(j.call("twice_if", &[Ret::Int(1), Ret::Int(3)]), Ok(Ret::Int(0)));
}

#[test]
fn int_option_is_some_is_none() {
    let p = prog("```fn\nfunction pick(a: number): number? {\n  if (a > 0) {\n    return Some(a);\n  }\n  return None;\n}\nfunction has_v(a: number): boolean {\n  return is_some(pick(a));\n}\nfunction lacks(a: number): boolean {\n  return is_none(pick(a));\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("has_v", &[Ret::Int(5)]), Ok(Ret::Bool(true)));
    assert_eq!(j.call("has_v", &[Ret::Int(-5)]), Ok(Ret::Bool(false)));
    assert_eq!(j.call("lacks", &[Ret::Int(-5)]), Ok(Ret::Bool(true)));
}

#[test]
fn bool_and_float_options() {
    let p = prog("```fn\nfunction maybe_flag(a: number): boolean? {\n  if (a > 0) {\n    return Some(true);\n  }\n  return None;\n}\nfunction flag_or(a: number): boolean {\n  return unwrap_or(maybe_flag(a), false);\n}\nfunction maybe_half(a: number): float? {\n  if (a > 0) {\n    return Some(3.5);\n  }\n  return None;\n}\nfunction half_or(a: number): float {\n  return unwrap_or(maybe_half(a), 0.0);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("maybe_flag", &[Ret::Int(1)]), Ok(Ret::OptBool(Some(true))));
    assert_eq!(j.call("maybe_flag", &[Ret::Int(-1)]), Ok(Ret::OptBool(None)));
    assert_eq!(j.call("flag_or", &[Ret::Int(1)]), Ok(Ret::Bool(true)));
    match j.call("maybe_half", &[Ret::Int(7)]) {
        Ok(Ret::OptFloat(Some(v))) => assert!((v - 3.5).abs() < 1e-12, "{v}"),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(j.call("maybe_half", &[Ret::Int(-7)]), Ok(Ret::OptFloat(None)));
    match j.call("half_or", &[Ret::Int(7)]) {
        Ok(Ret::Float(v)) => assert!((v - 3.5).abs() < 1e-12, "{v}"),
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn int_lists_build_index_and_sum() {
    let p = prog("```fn\nfunction sum_squares(n: number): number {\n  let ns = [];\n  let i = 0;\n  while (i < n) {\n    push(ns, i * i);\n    i = i + 1;\n  }\n  let s = 0;\n  let j = 0;\n  while (j < len(ns)) {\n    s = s + at(ns, j);\n    j = j + 1;\n  }\n  return s;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("sum_squares", &[Ret::Int(5)]), Ok(Ret::Int(30)));
    assert_eq!(j.call("sum_squares", &[Ret::Int(0)]), Ok(Ret::Int(0)));
}

#[test]
fn int_list_literal_and_set_at() {
    let p = prog("```fn\nfunction bump(n: number): number {\n  let ns = [1, 2, 3];\n  set_at(ns, 1, n);\n  return at(ns, 0) + at(ns, 1) + at(ns, 2) + len(ns);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("bump", &[Ret::Int(10)]), Ok(Ret::Int(17)));
}

#[test]
fn int_list_copy_on_write_keeps_originals() {
    let p = prog("```fn\nfunction both(n: number): number {\n  let a = [1, 2];\n  let b = a;\n  push(b, n);\n  set_at(a, 0, 100);\n  return at(a, 0) * 1000 + at(b, 0) * 100 + len(a) * 10 + len(b);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    // a becomes [100, 2], b stays [1, 2, n]
    assert_eq!(j.call("both", &[Ret::Int(7)]), Ok(Ret::Int(100_123)));
}

#[test]
fn string_int_maps_put_get_has() {
    let p = prog("```fn\nfunction score(n: number): number {\n  let m = {\"a\": 1, \"b\": 2};\n  m = put(m, \"b\", n);\n  m = put(m, \"c\", 30);\n  let bonus = 0;\n  if (has(m, \"c\")) {\n    bonus = 1000;\n  }\n  return get(m, \"a\") * 100 + get(m, \"b\") * 10 + get(m, \"c\") + bonus;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("score", &[Ret::Int(5)]), Ok(Ret::Int(100 + 50 + 30 + 1000)));
}

#[test]
fn string_int_map_copy_on_write() {
    let p = prog("```fn\nfunction both(n: number): number {\n  let a = {\"x\": 1};\n  let b = put(a, \"y\", n);\n  a = put(a, \"x\", 100);\n  let hy = 0;\n  if (has(b, \"y\")) {\n    hy = 1;\n  }\n  return get(a, \"x\") * 100 + get(b, \"x\") * 10 + hy;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    // a = {x: 100}, b = {x: 1, y: n}
    assert_eq!(j.call("both", &[Ret::Int(7)]), Ok(Ret::Int(10_011)));
}

#[test]
fn try_operator_unwraps_and_propagates_none() {
    let p = prog("```fn\nfunction inner(a: number): number? {\n  if (a > 0) {\n    return Some(a);\n  }\n  return None;\n}\nfunction outer(a: number): number? {\n  let v = inner(a)?;\n  return Some(v * 2);\n}\nfunction use_it(a: number): number {\n  return unwrap_or(outer(a), -1);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("outer", &[Ret::Int(3)]), Ok(Ret::OptInt(Some(6))));
    assert_eq!(j.call("outer", &[Ret::Int(-1)]), Ok(Ret::OptInt(None)));
    assert_eq!(j.call("use_it", &[Ret::Int(3)]), Ok(Ret::Int(6)));
    assert_eq!(j.call("use_it", &[Ret::Int(-1)]), Ok(Ret::Int(-1)));
}

#[test]
fn try_operator_chains_through_two_calls() {
    let p = prog("```fn\nfunction base(a: number): number? {\n  if (a > 10) {\n    return Some(a);\n  }\n  return None;\n}\nfunction mid(a: number): number? {\n  let v = base(a)?;\n  return Some(v + 1);\n}\nfunction top(a: number): number? {\n  let v = mid(a)?;\n  return Some(v * 10);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("top", &[Ret::Int(20)]), Ok(Ret::OptInt(Some(210))));
    assert_eq!(j.call("top", &[Ret::Int(5)]), Ok(Ret::OptInt(None)));
}

#[test]
fn try_operator_on_string_option() {
    let p = prog("```fn\nfunction maybe_word(flag: number): string? {\n  if (flag > 0) {\n    return Some(\"hi\");\n  }\n  return None;\n}\nfunction shout(flag: number): string? {\n  let w = maybe_word(flag)?;\n  return Some(w);\n}\nfunction entry(flag: number): string {\n  return unwrap_or(shout(flag), \"none\");\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("entry", &[Ret::Int(1)]), Ok(Ret::Str("hi".into())));
    assert_eq!(j.call("entry", &[Ret::Int(0)]), Ok(Ret::Str("none".into())));
}

#[test]
fn result_construct_check_and_unwrap() {
    let p = prog("```fn\nfunction div_checked(a: number, b: number): result {\n  if (b == 0) {\n    return Err(\"div by zero\");\n  }\n  return Ok(idiv(a, b));\n}\nfunction entry(a: number, b: number): number {\n  return unwrap_or(div_checked(a, b), -1);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("div_checked", &[Ret::Int(10), Ret::Int(2)]), Ok(Ret::ResInt(Ok(5))));
    assert_eq!(
        j.call("div_checked", &[Ret::Int(1), Ret::Int(0)]),
        Ok(Ret::ResInt(Err("div by zero".into())))
    );
    assert_eq!(j.call("entry", &[Ret::Int(10), Ret::Int(2)]), Ok(Ret::Int(5)));
    assert_eq!(j.call("entry", &[Ret::Int(1), Ret::Int(0)]), Ok(Ret::Int(-1)));
}

#[test]
fn result_try_propagates_err() {
    let p = prog("```fn\nfunction inner(a: number): result {\n  if (a > 0) {\n    return Ok(a);\n  }\n  return Err(\"neg\");\n}\nfunction outer(a: number): result {\n  let v = inner(a)?;\n  return Ok(v * 2);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("outer", &[Ret::Int(3)]), Ok(Ret::ResInt(Ok(6))));
    assert_eq!(j.call("outer", &[Ret::Int(-1)]), Ok(Ret::ResInt(Err("neg".into()))));
}

#[test]
fn result_is_ok_is_err_and_if_let() {
    let p = prog("```fn\nfunction inner(a: number): result {\n  if (a > 0) {\n    return Ok(a);\n  }\n  return Err(\"bad\");\n}\nfunction ok_flag(a: number): boolean {\n  return is_ok(inner(a));\n}\nfunction err_flag(a: number): boolean {\n  return is_err(inner(a));\n}\nfunction via_ok(a: number): number {\n  if let Ok(v) = inner(a) {\n    return v * 10;\n  }\n  return 0;\n}\nfunction via_err(a: number): number {\n  if let Err(e) = inner(a) {\n    return len(e);\n  }\n  return 0;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("ok_flag", &[Ret::Int(1)]), Ok(Ret::Bool(true)));
    assert_eq!(j.call("ok_flag", &[Ret::Int(-1)]), Ok(Ret::Bool(false)));
    assert_eq!(j.call("err_flag", &[Ret::Int(-1)]), Ok(Ret::Bool(true)));
    assert_eq!(j.call("via_ok", &[Ret::Int(4)]), Ok(Ret::Int(40)));
    assert_eq!(j.call("via_ok", &[Ret::Int(-4)]), Ok(Ret::Int(0)));
    assert_eq!(j.call("via_err", &[Ret::Int(-1)]), Ok(Ret::Int(3)));
    assert_eq!(j.call("via_err", &[Ret::Int(1)]), Ok(Ret::Int(0)));
}

#[test]
fn result_string_payloads() {
    let p = prog("```fn\nfunction check(flag: number): result {\n  if (flag > 0) {\n    return Ok(\"yes\");\n  }\n  return Err(\"no\");\n}\nfunction pick(flag: number): string {\n  return unwrap_or(check(flag), \"def\");\n}\nfunction shout(flag: number): result {\n  let w = check(flag)?;\n  return Ok(w);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("check", &[Ret::Int(1)]), Ok(Ret::ResStr(Ok("yes".into()))));
    assert_eq!(j.call("check", &[Ret::Int(0)]), Ok(Ret::ResStr(Err("no".into()))));
    assert_eq!(j.call("pick", &[Ret::Int(1)]), Ok(Ret::Str("yes".into())));
    assert_eq!(j.call("pick", &[Ret::Int(0)]), Ok(Ret::Str("def".into())));
    assert_eq!(j.call("shout", &[Ret::Int(1)]), Ok(Ret::ResStr(Ok("yes".into()))));
    assert_eq!(j.call("shout", &[Ret::Int(0)]), Ok(Ret::ResStr(Err("no".into()))));
}

#[test]
fn list_param_and_return() {
    let p = prog("```fn\nfunction sum(xs: list): number {\n  let total = 0;\n  let i = 0;\n  while (i < len(xs)) {\n    total = total + at(xs, i);\n    i = i + 1;\n  }\n  return total;\n}\nfunction doubles(xs: list): list {\n  let out = [];\n  let i = 0;\n  while (i < len(xs)) {\n    push(out, at(xs, i) * 2);\n    i = i + 1;\n  }\n  return out;\n}\nfunction make(): list {\n  let out = [1];\n  push(out, 2);\n  push(out, 3);\n  return out;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("sum", &[Ret::List(vec![1, 2, 3, 4])]), Ok(Ret::Int(10)));
    assert_eq!(j.call("sum", &[Ret::List(vec![])]), Ok(Ret::Int(0)));
    assert_eq!(
        j.call("doubles", &[Ret::List(vec![1, 2, 3])]),
        Ok(Ret::List(vec![2, 4, 6]))
    );
    assert_eq!(j.call("make", &[]), Ok(Ret::List(vec![1, 2, 3])));
}

#[test]
fn map_param_and_return() {
    let p = prog("```fn\nfunction lookup(m: map, key: string): number {\n  if (has(m, key)) {\n    return get(m, key);\n  }\n  return -1;\n}\nfunction bump(m: map, key: string): map {\n  return put(m, key, get(m, key) + 1);\n}\nfunction tally(): map {\n  return put({\"a\": 1}, \"b\", 2);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    let m = Ret::Map(vec![("a".to_string(), 1), ("b".to_string(), 2)]);
    assert_eq!(j.call("lookup", &[m.clone(), Ret::Str("b".into())]), Ok(Ret::Int(2)));
    assert_eq!(j.call("lookup", &[m.clone(), Ret::Str("zz".into())]), Ok(Ret::Int(-1)));
    assert_eq!(
        j.call("bump", &[m, Ret::Str("a".into())]),
        Ok(Ret::Map(vec![("a".to_string(), 2), ("b".to_string(), 2)]))
    );
    assert_eq!(
        j.call("tally", &[]),
        Ok(Ret::Map(vec![("a".to_string(), 1), ("b".to_string(), 2)]))
    );
}

#[test]
fn list_param_shared_with_caller_copies_on_write() {
    // push inside the callee must not mutate the caller's list (COW)
    let p = prog("```fn\nfunction extend(xs: list): list {\n  push(xs, 99);\n  return xs;\n}\nfunction entry(): number {\n  let base = [1, 2];\n  let longer = extend(base);\n  return len(base) * 100 + len(longer);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("entry", &[]), Ok(Ret::Int(203)));
}

#[test]
fn result_param_unwrap_or_infers_payload() {
    let p = prog("```fn\nfunction or_zero(r: result): number {\n  return unwrap_or(r, 0);\n}\nfunction double_or_default(r: result): number {\n  return unwrap_or(r, -1) * 2;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("or_zero", &[Ret::ResInt(Ok(7))]), Ok(Ret::Int(7)));
    assert_eq!(
        j.call("or_zero", &[Ret::ResInt(Err("x".into()))]),
        Ok(Ret::Int(0))
    );
    assert_eq!(
        j.call("double_or_default", &[Ret::ResInt(Ok(5))]),
        Ok(Ret::Int(10))
    );
    assert_eq!(
        j.call("double_or_default", &[Ret::ResInt(Err("bad".into()))]),
        Ok(Ret::Int(-2))
    );
}

#[test]
fn result_param_string_payload() {
    let p = prog("```fn\nfunction greet_or(r: result): string {\n  return unwrap_or(r, \"anon\");\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("greet_or", &[Ret::ResStr(Ok("mo".into()))]),
        Ok(Ret::Str("mo".into()))
    );
    assert_eq!(
        j.call("greet_or", &[Ret::ResStr(Err("nope".into()))]),
        Ok(Ret::Str("anon".into()))
    );
}

#[test]
fn result_param_try_propagates_err() {
    let p = prog("```fn\nfunction bump(r: result): result {\n  let v = r?;\n  return Ok(v + 1);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("bump", &[Ret::ResInt(Ok(4))]), Ok(Ret::ResInt(Ok(5))));
    assert_eq!(
        j.call("bump", &[Ret::ResInt(Err("nope".into()))]),
        Ok(Ret::ResInt(Err("nope".into())))
    );
}

#[test]
fn result_param_if_let_ok_and_err() {
    let p = prog("```fn\nfunction score(r: result): number {\n  if let Ok(v) = r {\n    return v * 10;\n  }\n  if let Err(e) = r {\n    return len(e);\n  }\n  return -1;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("score", &[Ret::ResInt(Ok(3))]), Ok(Ret::Int(30)));
    assert_eq!(
        j.call("score", &[Ret::ResInt(Err("oops".into()))]),
        Ok(Ret::Int(4))
    );
}

#[test]
fn result_param_without_inference_stays_interpreter_only() {
    // `r: result` is never unwrapped with a typed default, so its payload
    // cannot be inferred and the function stays out of the native subset.
    let p = prog("```fn\nfunction rebox(r: result): result {\n  return r;\n}\n```\n");
    assert!(compile(&p).is_err() || {
        let mut j = compile(&p).expect("compile");
        j.call("rebox", &[Ret::ResInt(Ok(1))]).is_err()
    });
}

#[test]
fn option_param_unwrap_or_infers_payload() {
    let p = prog("```fn\nfunction or_zero(o: option): number {\n  return unwrap_or(o, 0);\n}\nfunction twice_or_default(o: option): number {\n  return unwrap_or(o, -1) * 2;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("or_zero", &[Ret::OptInt(Some(7))]), Ok(Ret::Int(7)));
    assert_eq!(j.call("or_zero", &[Ret::OptInt(None)]), Ok(Ret::Int(0)));
    assert_eq!(
        j.call("twice_or_default", &[Ret::OptInt(Some(5))]),
        Ok(Ret::Int(10))
    );
    assert_eq!(
        j.call("twice_or_default", &[Ret::OptInt(None)]),
        Ok(Ret::Int(-2))
    );
}

#[test]
fn option_param_try_and_if_let() {
    let p = prog("```fn\nfunction bump(o: option): option {\n  let v = o?;\n  return Some(v + 1);\n}\nfunction show(o: option): number {\n  if let Some(v) = o {\n    return v * 10;\n  }\n  return -1;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("bump", &[Ret::OptInt(Some(4))]), Ok(Ret::OptInt(Some(5))));
    assert_eq!(j.call("bump", &[Ret::OptInt(None)]), Ok(Ret::OptInt(None)));
    assert_eq!(j.call("show", &[Ret::OptInt(Some(3))]), Ok(Ret::Int(30)));
    assert_eq!(j.call("show", &[Ret::OptInt(None)]), Ok(Ret::Int(-1)));
}

#[test]
fn option_none_literal_as_argument() {
    let p = prog("```fn\nfunction or_default(o: option): number {\n  return unwrap_or(o, 42);\n}\nfunction entry(flag: number): number {\n  if (flag > 0) {\n    return or_default(Some(1));\n  }\n  return or_default(None);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("entry", &[Ret::Int(1)]), Ok(Ret::Int(1)));
    assert_eq!(j.call("entry", &[Ret::Int(0)]), Ok(Ret::Int(42)));
}

#[test]
fn option_param_without_inference_stays_interpreter_only() {
    // `o: option` is never used in a way that pins its payload, so the
    // function stays out of the native subset.
    let p = prog("```fn\nfunction rebox(o: option): option {\n  return o;\n}\n```\n");
    assert!(compile(&p).is_err() || {
        let mut j = compile(&p).expect("compile");
        j.call("rebox", &[Ret::OptInt(Some(1))]).is_err()
    });
}

#[test]
fn result_scalar_err_payloads() {
    let p = prog("```fn\nfunction checked(a: number): result {\n  if (a < 0) {\n    return Err(a);\n  }\n  return Ok(a * 2);\n}\nfunction via_err(a: number): number {\n  if let Err(e) = checked(a) {\n    return e * 10;\n  }\n  return 0;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("checked", &[Ret::Int(-3)]),
        Ok(Ret::ResInt(Err(ErrVal::Int(-3))))
    );
    assert_eq!(
        j.call("checked", &[Ret::Int(4)]),
        Ok(Ret::ResInt(Ok(8)))
    );
    assert_eq!(j.call("via_err", &[Ret::Int(-3)]), Ok(Ret::Int(-30)));
    assert_eq!(j.call("via_err", &[Ret::Int(4)]), Ok(Ret::Int(0)));
}

#[test]
fn result_float_and_bool_err_payloads() {
    let p = prog("```fn\nfunction f_err(flag: number): result {\n  if (flag > 0) {\n    return Ok(1);\n  }\n  return Err(2.5);\n}\nfunction b_err(flag: number): result {\n  if (flag > 0) {\n    return Ok(1);\n  }\n  return Err(true);\n}\nfunction use_f(flag: number): float {\n  if let Err(e) = f_err(flag) {\n    return e * 2.0;\n  }\n  return 0.0;\n}\nfunction use_b(flag: number): number {\n  if let Err(e) = b_err(flag) {\n    if (e) {\n      return 1;\n    }\n    return 2;\n  }\n  return 0;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("f_err", &[Ret::Int(0)]),
        Ok(Ret::ResInt(Err(ErrVal::Float(2.5))))
    );
    assert_eq!(
        j.call("b_err", &[Ret::Int(0)]),
        Ok(Ret::ResInt(Err(ErrVal::Bool(true))))
    );
    match j.call("use_f", &[Ret::Int(0)]) {
        Ok(Ret::Float(v)) => assert!((v - 5.0).abs() < 1e-12, "{v}"),
        other => panic!("unexpected {other:?}"),
    }
    assert_eq!(j.call("use_b", &[Ret::Int(0)]), Ok(Ret::Int(1)));
}

#[test]
fn result_scalar_err_propagates_through_try() {
    let p = prog("```fn\nfunction inner(a: number): result {\n  if (a < 0) {\n    return Err(a);\n  }\n  return Ok(a);\n}\nfunction outer(a: number): result {\n  let v = inner(a)?;\n  return Ok(v + 1);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("outer", &[Ret::Int(-7)]),
        Ok(Ret::ResInt(Err(ErrVal::Int(-7))))
    );
    assert_eq!(j.call("outer", &[Ret::Int(3)]), Ok(Ret::ResInt(Ok(4))));
}

#[test]
fn result_mixed_err_types_stay_interpreter_only() {
    // Err(1) and Err("x") in one function disagree, so neither function is
    // in the native subset.
    let p = prog("```fn\nfunction mixed(a: number): result {\n  if (a > 0) {\n    return Err(1);\n  }\n  return Err(\"neg\");\n}\n```\n");
    assert!(compile(&p).is_err() || {
        let mut j = compile(&p).expect("compile");
        j.call("mixed", &[Ret::Int(1)]).is_err()
    });
}

#[test]
fn result_passthrough_return_infers() {
    let p = prog("```fn\nfunction inner(a: number): result {\n  if (a < 0) {\n    return Err(a);\n  }\n  return Ok(a * 2);\n}\nfunction outer(a: number): result {\n  return inner(a);\n}\nfunction via_outer(a: number): number {\n  if let Err(e) = outer(a) {\n    return e + 1;\n  }\n  return 0;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("outer", &[Ret::Int(3)]), Ok(Ret::ResInt(Ok(6))));
    assert_eq!(
        j.call("outer", &[Ret::Int(-4)]),
        Ok(Ret::ResInt(Err(ErrVal::Int(-4))))
    );
    // the scalar Err type passes through to outer's callers
    assert_eq!(j.call("via_outer", &[Ret::Int(-4)]), Ok(Ret::Int(-3)));
}

#[test]
fn option_passthrough_return_infers() {
    let p = prog("```fn\nfunction maybe(flag: number): option {\n  if (flag > 0) {\n    return Some(flag * 10);\n  }\n  return None;\n}\nfunction again(flag: number): option {\n  return maybe(flag);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("again", &[Ret::Int(2)]), Ok(Ret::OptInt(Some(20))));
    assert_eq!(j.call("again", &[Ret::Int(0)]), Ok(Ret::OptInt(None)));
}

#[test]
fn string_option_param_and_return_through_jit() {
    let p = prog("```fn\nfunction or_anon(o: option): string {\n  return unwrap_or(o, \"anon\");\n}\nfunction pick(flag: number): string? {\n  if (flag > 0) {\n    return Some(\"yes\");\n  }\n  return None;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("or_anon", &[Ret::OptStr(Some("mo".into()))]),
        Ok(Ret::Str("mo".into()))
    );
    assert_eq!(
        j.call("or_anon", &[Ret::OptStr(None)]),
        Ok(Ret::Str("anon".into()))
    );
    assert_eq!(
        j.call("pick", &[Ret::Int(1)]),
        Ok(Ret::OptStr(Some("yes".into())))
    );
    assert_eq!(j.call("pick", &[Ret::Int(0)]), Ok(Ret::OptStr(None)));
}

#[test]
fn string_result_param_through_jit() {
    let p = prog("```fn\nfunction shout(r: result): string {\n  return unwrap_or(r, \"quiet\");\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("shout", &[Ret::ResStr(Ok("HEY".into()))]),
        Ok(Ret::Str("HEY".into()))
    );
    assert_eq!(
        j.call("shout", &[Ret::ResStr(Err("bad".into()))]),
        Ok(Ret::Str("quiet".into()))
    );
}


#[test]
fn result_err_list_payloads() {
    let p = prog("```fn\nfunction collect(a: number): result {\n  if (a < 0) {\n    return Err([a, 2]);\n  }\n  return Ok(a);\n}\nfunction use_list(a: number): number {\n  if let Err(e) = collect(a) {\n    return at(e, 0) + at(e, 1) + len(e);\n  }\n  return 0;\n}\nfunction outer(a: number): result {\n  let v = collect(a)?;\n  return Ok(v + 1);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("collect", &[Ret::Int(-3)]),
        Ok(Ret::ResInt(Err(ErrVal::List(vec![-3, 2]))))
    );
    assert_eq!(j.call("collect", &[Ret::Int(4)]), Ok(Ret::ResInt(Ok(4))));
    assert_eq!(j.call("use_list", &[Ret::Int(-3)]), Ok(Ret::Int(1)));
    assert_eq!(j.call("use_list", &[Ret::Int(4)]), Ok(Ret::Int(0)));
    assert_eq!(
        j.call("outer", &[Ret::Int(-3)]),
        Ok(Ret::ResInt(Err(ErrVal::List(vec![-3, 2]))))
    );
    assert_eq!(j.call("outer", &[Ret::Int(4)]), Ok(Ret::ResInt(Ok(5))));
}

#[test]
fn result_err_map_payloads() {
    let p = prog("```fn\nfunction lookup(k: number): result {\n  if (k > 0) {\n    return Err({\"code\": k, \"kind\": 7});\n  }\n  return Ok(0);\n}\nfunction use_map(k: number): number {\n  if let Err(e) = lookup(k) {\n    return get(e, \"code\") + get(e, \"kind\");\n  }\n  return 0;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("lookup", &[Ret::Int(5)]),
        Ok(Ret::ResInt(Err(ErrVal::Map(vec![
            ("code".to_string(), 5),
            ("kind".to_string(), 7)
        ]))))
    );
    assert_eq!(j.call("lookup", &[Ret::Int(0)]), Ok(Ret::ResInt(Ok(0))));
    assert_eq!(j.call("use_map", &[Ret::Int(5)]), Ok(Ret::Int(12)));
    assert_eq!(j.call("use_map", &[Ret::Int(0)]), Ok(Ret::Int(0)));
}

#[test]
fn result_err_option_payloads() {
    let p = prog("```fn\nfunction opt_err(a: number): result {\n  if (a > 0) {\n    return Err(Some(a));\n  }\n  if (a < 0) {\n    return Err(None);\n  }\n  return Ok(0);\n}\nfunction use_opt(a: number): number {\n  if let Err(e) = opt_err(a) {\n    return unwrap_or(e, 99);\n  }\n  return 0;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("opt_err", &[Ret::Int(5)]),
        Ok(Ret::ResInt(Err(ErrVal::OptInt(Some(5)))))
    );
    assert_eq!(
        j.call("opt_err", &[Ret::Int(-5)]),
        Ok(Ret::ResInt(Err(ErrVal::OptInt(None))))
    );
    assert_eq!(j.call("opt_err", &[Ret::Int(0)]), Ok(Ret::ResInt(Ok(0))));
    assert_eq!(j.call("use_opt", &[Ret::Int(5)]), Ok(Ret::Int(5)));
    assert_eq!(j.call("use_opt", &[Ret::Int(-5)]), Ok(Ret::Int(99)));
    assert_eq!(j.call("use_opt", &[Ret::Int(0)]), Ok(Ret::Int(0)));
}

#[test]
fn result_err_option_str_payloads() {
    let p = prog("```fn\nfunction name_of(a: number): result {\n  if (a > 0) {\n    return Err(Some(\"bad\"));\n  }\n  if (a < 0) {\n    return Err(None);\n  }\n  return Ok(\"good\");\n}\nfunction show(a: number): string {\n  if let Err(e) = name_of(a) {\n    return unwrap_or(e, \"none\");\n  }\n  return \"ok\";\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("name_of", &[Ret::Int(1)]),
        Ok(Ret::ResStr(Err(ErrVal::OptStr(Some("bad".to_string())))))
    );
    assert_eq!(
        j.call("name_of", &[Ret::Int(-1)]),
        Ok(Ret::ResStr(Err(ErrVal::OptStr(None))))
    );
    assert_eq!(j.call("show", &[Ret::Int(1)]), Ok(Ret::Str("bad".to_string())));
    assert_eq!(j.call("show", &[Ret::Int(-1)]), Ok(Ret::Str("none".to_string())));
    assert_eq!(j.call("show", &[Ret::Int(0)]), Ok(Ret::Str("ok".to_string())));
}

#[test]
fn result_err_list_through_local_and_shim_arg() {
    let p = prog("```fn\nfunction lerr(a: number): result {\n  if (a > 5) {\n    return Ok(a);\n  }\n  return Err([a, a + 1]);\n}\nfunction pass(a: number): result {\n  let r = lerr(a);\n  return r;\n}\nfunction wrap(r: result): number {\n  if let Err(e) = r {\n    return at(e, 0) + len(e);\n  }\n  if let Ok(v) = r {\n    return v;\n  }\n  return 0;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("pass", &[Ret::Int(3)]),
        Ok(Ret::ResInt(Err(ErrVal::List(vec![3, 4]))))
    );
    assert_eq!(j.call("pass", &[Ret::Int(9)]), Ok(Ret::ResInt(Ok(9))));
    assert_eq!(
        j.call("wrap", &[Ret::ResInt(Err(ErrVal::List(vec![4, 2, 3])))]),
        Ok(Ret::Int(7))
    );
    assert_eq!(j.call("wrap", &[Ret::ResInt(Ok(11))]), Ok(Ret::Int(11)));
    // a mismatched Err payload must be refused, not misread
    assert!(j.call("wrap", &[Ret::ResInt(Err(ErrVal::Str("x".into())))]).is_err());
}

#[test]
fn result_err_payload_mismatch_rejected() {
    // a list-Err result passed where the parameter's Err is a string must not
    // compile natively; it used to be a silent type confusion
    let p = prog("```fn\nfunction lerr(a: number): result {\n  return Err([a]);\n}\nfunction wants_str(r: result): number {\n  if let Err(e) = r {\n    return len(e);\n  }\n  return 0;\n}\nfunction bad(a: number): number {\n  return wants_str(lerr(a));\n}\n```\n");
    assert!(compile(&p).is_err());
}

#[test]
fn str_of_int_and_string_ordering() {
    let p = prog("```fn\nfunction label(n: number): string {\n  return \"item-\" + str(n);\n}\nfunction before(a: string, b: string): boolean {\n  return a < b;\n}\nfunction newest(a: string, b: string): string {\n  if (a > b) {\n    return a;\n  }\n  return b;\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(
        j.call("label", &[Ret::Int(-42)]),
        Ok(Ret::Str("item--42".to_string()))
    );
    assert_eq!(
        j.call("before", &[Ret::Str("2026-11-01".into()), Ret::Str("2026-11-03".into())]),
        Ok(Ret::Bool(true))
    );
    assert_eq!(
        j.call("before", &[Ret::Str("2026-11-03".into()), Ret::Str("2026-11-01".into())]),
        Ok(Ret::Bool(false))
    );
    assert_eq!(
        j.call("newest", &[Ret::Str("2026-10-30".into()), Ret::Str("2026-11-12".into())]),
        Ok(Ret::Str("2026-11-12".to_string()))
    );
}

#[test]
fn wildcard_grants_are_refused_by_native_builds() {
    // the native runtime has no permission table, so a wildcard would compile
    // into unbounded access; the build refuses it instead
    let src = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  fs_read: [\"*\"]\n---\n```fn\nfunction f(): string {\n  return unwrap_or(read_file(\"/etc/hostname\"), \"\");\n}\n```\n```exec\nprint(\"x\");\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    let err = format!("{:?}", compile(&p).err().expect("a wildcard grant must be refused"));
    assert!(err.contains('*'), "{err}");
}

#[test]
fn a_directory_grant_compiles_and_db_still_refuses_one() {
    // A directory grant in fs_read/fs_write is resolved by the runtime now, so
    // it compiles; `db` keeps the old refusal because its runtime opens one
    // path and has no directory rule of its own.
    for list in ["\"data/\"", "\"data/**\""] {
        let src = format!("---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  fs_read: [{list}]\n---\n```fn\nfunction f(): string {{\n  return unwrap_or(read_file(\"data/x.txt\"), \"\");\n}}\n```\n```exec\nprint(\"x\");\n```\n");
        let leaked: &'static str = Box::leak(src.into_boxed_str());
        let (p, d) = midad_core::analyze(leaked);
        assert!(d.is_empty(), "{d:?}");
        let p = p.expect("program");
        assert!(compile(&p).is_ok(), "a directory grant in fs_read must compile: {list}");
    }
    let leaked: &'static str = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  db: [\"data/\"]\n---\n```exec\nprint(\"x\");\n```\n";
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    let err = format!("{:?}", compile(&p).err().expect("a directory grant in db must be refused"));
    assert!(err.contains("directory grant"), "{err}");
}

#[test]
fn whole_program_compiles_and_matches_the_interpreter() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```fn\nfunction fib(n: number): number {\n  if (n < 2) {\n    return n;\n  }\n  return fib(n - 1) + fib(n - 2);\n}\n```\n```exec\nlet i = 0;\nlet sum = 0;\nwhile (i < 50) {\n  sum = sum + i;\n  i = i + 1;\n}\nprint(sum);\nprint(fib(15));\nprint(\"done\");\nprint(true);\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    let out = std::env::temp_dir().join("mdx_whole_program_test");
    let out_s = out.to_string_lossy().to_string();
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let got = std::process::Command::new(&out_s).output().expect("run built program");
    let text = String::from_utf8_lossy(&got.stdout).to_string();
    assert_eq!(text, "1225\n610\ndone\ntrue\n");
}

/// A list literal takes its element kind from the first element: strings stay
/// strings, floats keep their bit pattern in the slot, and both print the way
/// the interpreter prints them.
#[test]
fn whole_program_lists_of_strings_and_floats() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```exec\nlet names = [\"Bolt M8\", \"Nut M8\"];\nlet prices = [12.5, 3.25];\nprint(len(names));\nprint(at(names, 1));\nprint(at(prices, 0));\nprint(prices);\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    let out = std::env::temp_dir().join("mdx_whole_program_lists");
    let out_s = out.to_string_lossy().to_string();
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let got = std::process::Command::new(&out_s).output().expect("run built program");
    let text = String::from_utf8_lossy(&got.stdout).to_string();
    assert_eq!(text, "2\nNut M8\n12.5\n[12.5,3.25]\n");
}


/// A program with `persist:` must not build natively: nothing in the native
/// runtime writes the `state` block back, so a binary built from it would run
/// and silently lose the state. It was accepted by both backends before this.
#[test]
fn a_program_with_persist_is_refused_on_every_native_backend() {
    let body = "```state\ncount: number = 0;\n```\n```exec\ncount = count + 1;\nprint(str(count));\n```\n";
    let src = format!("---\nmidad: \"0.1\"\nmodule: t\npersist: \"/tmp/mdx_persist_refused.json\"\npermissions:\n  fs_read: [\"/tmp/mdx_persist_refused.json\"]\n  fs_write: [\"/tmp/mdx_persist_refused.json\"]\n---\n{body}");
    let leaked: &'static str = Box::leak(src.into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.iter().all(|x| x.is_warning()), "static errors: {d:?}");
    let p = p.expect("program");
    let out = std::env::temp_dir().join("mdx_persist_refused_bin");
    match midad_native::c_backend::build_program_c(&p, out.to_str().expect("utf-8")) {
        Err(midad_native::NativeError::Unsupported(m)) => {
            assert!(m.contains("`persist:` is interpreter-only"), "the C refusal says why: {m}")
        }
        other => panic!("the C backend should refuse `persist:`, got {other:?}"),
    }
    match midad_native::build_program_executable(&p, out.to_str().expect("utf-8")) {
        Err(midad_native::NativeError::Unsupported(m)) => {
            assert!(m.contains("`persist:` is interpreter-only"), "the Cranelift refusal says why: {m}")
        }
        other => panic!("Cranelift should refuse `persist:`, got {other:?}"),
    }
}

/// A native build reads a template's holes from variables of the hole's name, so
/// `html("card", {"name": other})` would read `name`, not `other`. That is a
/// silent wrong answer, so it is refused by name instead.
#[test]
fn a_hole_map_that_names_a_different_variable_is_refused() {
    let p = prog("```html:card\np {{ name }}\n```\n```fn\nfunction render(other: string): string {\n  return html(\"card\", {\"name\": other});\n}\n```\n");
    let out = std::env::temp_dir().join("mdx_hole_map_refused");
    match midad_native::c_backend::build_program_c(&p, out.to_str().expect("utf-8")) {
        Err(midad_native::NativeError::Unsupported(m)) => {
            assert!(m.contains("holes by name"), "the refusal says why: {m}")
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

/// `html("NAME")` renders a template natively: escaped holes, raw holes, and a
/// float hole, all byte-identical to the interpreter.
#[test]
fn whole_program_renders_an_html_template() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```html:card\ndiv.card\n  span.name {{ name }}\n  |  - {{ price }} EGP\n  p.raw {{! note }}\n```\n```exec\nlet name = \"<Nut>\";\nlet price = 3.25;\nlet note = \"<b>x</b>\";\nprint(html(\"card\"));\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    let out = std::env::temp_dir().join("mdx_whole_program_html");
    let out_s = out.to_string_lossy().to_string();
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let got = std::process::Command::new(&out_s).output().expect("run built program");
    let text = String::from_utf8_lossy(&got.stdout).to_string();
    assert_eq!(
        text,
        "<div class=\"card\"><span class=\"name\">&lt;Nut&gt;</span> - 3.25 EGP<p class=\"raw\"><b>x</b></p></div>\n"
    );
}

/// A `state` block compiles to a shared cell: a function and `exec` see the
/// same value, and the binary prints what the interpreter prints.
#[test]
fn whole_program_runs_a_state_block() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```state\nn: number = 0;\nlabel: string = \"n=\";\ntags: list = [\"a\", \"b\"];\n```\n```fn\nfunction bump() {\n  n = n + 2;\n}\n```\n```exec\nbump();\nbump();\nprint(label + str(n) + \" \" + at(tags, 1));\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    let out = std::env::temp_dir().join("mdx_whole_program_state");
    let out_s = out.to_string_lossy().to_string();
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let got = std::process::Command::new(&out_s).output().expect("run built program");
    assert_eq!(String::from_utf8_lossy(&got.stdout), "n=4 b\n");
}

/// Routes are still refused by name: a native binary cannot serve HTTP, and a
/// build that silently ignored them would be worse than one that refuses.
#[test]
fn whole_program_refuses_routes_clearly() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\npermissions:\n  listen: [\"127.0.0.1:8080\"]\n---\n```route:GET /\nreturn respond(200, \"ok\");\n```\n```exec\nprint(\"x\");\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    let err = format!("{:?}", midad_native::build_program_executable(&p, "/tmp/mdx_should_not_build").expect_err("must refuse"));
    assert!(err.contains("route"), "{err}");
}

/// `break` and `continue` in a compiled program mean what they mean in the
/// interpreter: `break` leaves the innermost loop, `continue` re-tests its
/// condition. The same program must print the same thing on both paths.
#[test]
fn whole_program_runs_break_and_continue() {
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```exec\nlet i = 0;\nlet total = 0;\nwhile (i < 10) {\n  i++;\n  if (i % 2 == 0) {\n    continue;\n  }\n  if (i > 7) {\n    break;\n  }\n  total += i;\n}\nprint(total);\nprint(i);\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    let out = std::env::temp_dir().join("mdx_whole_program_break");
    let out_s = out.to_string_lossy().to_string();
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let got = std::process::Command::new(&out_s).output().expect("run built program");
    assert_eq!(String::from_utf8_lossy(&got.stdout).to_string(), "16\n9\n");
}

/// `for x in xs` is spelled out as a `while` over an index at parse time, so
/// a compiled program must print exactly what the interpreter prints.
#[test]
fn whole_program_runs_a_for_loop() {
    let src = "---\nmidad: \"0.1\"\nmodule: t\n---\n```exec\nlet xs = [10, 20, 30];\nlet total = 0;\nfor x in xs {\n  total = total + int(x);\n}\nprint(total);\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    let out = std::env::temp_dir().join("mdx_whole_program_for");
    let out_s = out.to_string_lossy().to_string();
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let got = std::process::Command::new(&out_s).output().expect("run built program");
    assert_eq!(String::from_utf8_lossy(&got.stdout).to_string(), "60\n");
}

/// `idiv` floors on the compiled path too, including the negative cases where
/// truncation and floor disagree.
#[test]
fn whole_program_runs_idiv() {
    let src = "---\nmidad: \"0.1\"\nmodule: t\n---\n```exec\nprint(idiv(7, 2));\nprint(idiv(-7, 2));\nprint(idiv(7, -2));\n```\n";
    let leaked: &'static str = Box::leak(src.to_string().into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.iter().all(|x| x.is_warning()), "{d:?}");
    let p = p.expect("program");
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    let out = std::env::temp_dir().join("mdx_whole_program_idiv");
    let out_s = out.to_string_lossy().to_string();
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let got = std::process::Command::new(&out_s).output().expect("run built program");
    assert_eq!(String::from_utf8_lossy(&got.stdout).to_string(), "3\n-4\n-4\n");
}

#[test]
fn the_runtime_archive_is_found_without_a_relative_path() {
    // A build run from any other directory used to fail with "cc: cannot find
    // target/release/libmidad_rt.a", because the path was relative to the
    // caller's working directory. The resolver must produce a path that exists
    // and does not depend on where the build was started.
    if !runtime_archive_ready() {
        return;
    }
    let found = midad_native::runtime_archive_path().expect("archive path");
    let p = std::path::Path::new(&found);
    assert!(p.exists(), "{found} does not exist");
    assert!(p.is_absolute(), "{found} is relative to the working directory");
}

/// Functions passed by name are specialized before any backend runs, so the
/// Cranelift binary must print what the interpreter prints.
#[test]
fn whole_program_runs_function_references() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/function_refs.md")).expect("example");
    let leaked: &'static str = Box::leak(text.into_boxed_str());
    let (p, d) = midad_core::analyze(leaked);
    assert!(d.is_empty(), "{d:?}");
    let p = p.expect("program");
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    let out = std::env::temp_dir().join("mdx_whole_program_fnref");
    let out_s = out.to_string_lossy().to_string();
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let got = std::process::Command::new(&out_s).output().expect("run built program");
    assert_eq!(String::from_utf8_lossy(&got.stdout).to_string(), "12\n81\nhi!!\n30\n20\n14\n42\n");
}

/// A command runs on its own, with `args` as the words after its name, on the
/// Cranelift backend too: the generated C main dispatches on argv[1] and the
/// command body is a function taking the argument list.
#[test]
fn commands_dispatch_like_the_interpreter_on_cranelift() {
    let body = "```command:greet\nprint(\"greet \" + str(len(args)));\nlet k = 0;\nwhile k < len(args) {\n  print(\"arg \" + str(k) + \": \" + at(args, k));\n  k = k + 1;\n}\n```\n```command:plain\nprint(\"plain\");\n```\n```exec\nprint(\"exec\");\n```\n";
    let p = prog(body);
    if !runtime_archive_ready() {
        eprintln!("skipping: build the runtime archive with cargo build --release first");
        return;
    }
    let dir = std::env::temp_dir().join(format!("mdx_cmd_cl_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let out = dir.join("prog");
    let out_s = out.to_str().expect("utf-8 path").to_string();
    midad_native::build_program_executable(&p, &out_s).expect("whole-program build");
    let run = |args: &[&str]| {
        let r = std::process::Command::new(&out).args(args).output().expect("run built program");
        (
            r.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&r.stdout).to_string(),
            String::from_utf8_lossy(&r.stderr).to_string(),
        )
    };
    let (code, out_text, _) = run(&["greet", "a", "b"]);
    assert_eq!(code, 0);
    assert_eq!(out_text, "greet 2\narg 0: a\narg 1: b\n");
    let (code, out_text, _) = run(&["plain"]);
    assert_eq!(code, 0);
    assert_eq!(out_text, "plain\n");
    // The `prog` helper appends its own `exec` block that prints `x`, so with no
    // command named both `exec` blocks run, in file order.
    let (code, out_text, _) = run(&[]);
    assert_eq!(code, 0);
    assert_eq!(out_text, "exec\nx\n");
    let (code, out_text, err) = run(&["nope"]);
    assert_eq!(code, 2);
    assert_eq!(out_text, "");
    assert!(err.contains("unknown command `nope`"), "stderr was {err:?}");
}

#[test]
fn result_payload_from_a_conversion_expression() {
    // `Ok(variable)` inferred, `Ok(int(text))` did not: the payload's type came
    // from scalar_ty, which knew `str` but not `int`/`float`/`len`, so a helper
    // that builds its answer from a conversion refused to compile.
    let p = prog("```fn\nfunction ok_int(text: string): result {\n  let n = int(text);\n  return Ok(n);\n}\nfunction ok_expr(text: string): result {\n  return Ok(int(text) * 2);\n}\nfunction half(n: number): result {\n  return Ok(float(n) / 2.0);\n}\n```\n");
    let mut j = compile(&p).expect("compile");
    assert_eq!(j.call("ok_int", &[Ret::Str("7".into())]), Ok(Ret::ResInt(Ok(7))));
    assert_eq!(j.call("ok_expr", &[Ret::Str("7".into())]), Ok(Ret::ResInt(Ok(14))));
    assert_eq!(j.call("half", &[Ret::Int(7)]), Ok(Ret::ResFloat(Ok(3.5))));
}
