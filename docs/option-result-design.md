# Option/Result design proposal (not yet implemented)

Status: implemented, Dec 3 2026. Interpreter and native (JIT + AOT): flat `option` type (matching the existing flat `list`/`map`), `Some`/`None`, `is_some`/`is_none`/`unwrap_or`, `if let Some`, `T?` sugar, stdlib signatures returning options, `?` propagation, flat `result` type with `Ok`/`Err`/`is_ok`/`is_err`/`unwrap_or`/`if let Ok`/`if let Err`, and lists/maps as native locals, parameters and returns. Also landed: `null` removal from json.parse (JSON null and invalid JSON both become `None`), and the `null` literal is a deprecated alias for `None`. Option and result values can be native function parameters (payload inferred from use sites; uninferable payloads keep the function interpreted). AOT prints maps sorted by key, matching the interpreter. Err payloads can be strings, scalars, lists, maps or options in native builds (inferred per function; conflicting payload types keep the function interpreted). A result argument whose Err payload type disagrees with the callee parameter's is refused by the native compiler, and the JIT shim refuses a mismatched `ErrVal` at the call boundary, so a payload can never be misread as another type. Bare `return f(x)` option/result pass-through infers, including the Err payload type. String-payload option/result parameters cross the JIT call boundary (Ret::OptStr / Ret::ResStr); list/map/option Err payloads cross it as `ErrVal::List`/`Map`/`Opt*`. AOT prints `Err([..])`, `Err({..})` sorted, `Err(Some(x))` and `Err(None)` exactly as the interpreter does. Remaining native limits: none in the option/result payload model; benchmark numbers are measured on a 1-vCPU sandbox and stay low-fidelity. Implements the "no null" goal: today the
interpreter has `Value::Null` (it leaks in through `json.parse`), and stdlib
failures return `""`/`false`. This design replaces both.

## Syntax

- `T?` is sugar for `Option<T>`: `string?`, `number?`.
- `Some(x)` and `None` construct Option values.
- `Result<T, E>` with `Ok(v)` / `Err(e)`.
- Unwrap with `if let`:
  ```fn
  function head(path: string): string {
    if let Some(text) = read_file(path) {
      return text;
    }
    return "";
  }
  ```
- `?` propagation in functions that return Option/Result:
  ```fn
  function title(url: string): string? {
    const body = http_get(url)?;      // returns None early on failure
    return json_get(body, "title");   // already string?
  }
  ```

## Stdlib signatures after the change

    read_file(path: string): string?
    write_file(path: string, contents: string): boolean
    http_get(url: string): string?
    json_get(json: string, path: string): string?

## Rules

- No `null` literal. `Value::Null` is removed; `json.parse` of JSON null
  becomes `None`.
- `None` is only usable where the type is `T?`; the checker rejects passing
  `T?` where `T` is expected without an `if let` / `?` unwrap.
- Native compiler: `Option<T>` lowers to a tagged union (i8 tag + payload
  slot); `None` for strings is tag 0 with the shared empty block so
  refcounting stays uniform. Implemented only after the interpreter side
  lands and the semantics are settled.

## Implementation steps (in order)

1. midad-core ast: `Type::Optional(Box<Type>)` (Type stops being Copy) or a
   flat `Type::OptInt/OptFloat/OptStr/OptBool` v1 to avoid the Copy refactor.
   Decision point: flat v1 is 2x faster to build; generic is the right end
   state.
2. Parser: `T?` in type positions, `Some`/`None` expressions, `if let` stmt.
3. Checker: option typing rules above.
4. Runtime: `Value::Option(Option<Box<Value>>)`; remove `Value::Null`.
5. Stdlib signature change + migration of docs/tests.
6. `?` propagation operator.
7. Native lowering.
8. Result<T,E> follows the same pattern once Option is proven.
