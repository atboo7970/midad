# mdx language specification, version 0.1 (draft)

Status: parser, static checker, tree-walking interpreter, HTTP server, formatter
and bundler are implemented. No bytecode VM or native compiler exists.

## 1. Principles

1. A `.md` file is a program only if it opens with YAML frontmatter that has an
   `mdx:` key. Any other Markdown file is rejected (`E0001`), never executed.
2. Prose and ordinary code fences (` ```rust `, etc.) are documentation. The
   runtime ignores them.
3. Only fences whose info string is `state`, `exec`, `fn:NAME`, `native:NAME`
   or `ai:intent` are code.
4. Everything is deny-by-default. Capabilities must be declared in the
   frontmatter and are checked statically.
5. Every diagnostic carries a byte span into the original `.md` file, so
   line and column refer to the Markdown source.

## 2. Grammar (EBNF)

```ebnf
file        = frontmatter , { block | prose } ;
frontmatter = "---" NL , yaml , "---" NL ;           (* must contain key `mdx` *)
prose       = (* any Markdown; ignored *) ;
block       = state | exec | fn | native | intent | route | command ;

state   = "```state" NL , { ident ":" type "=" const NL } , "```" ;
exec    = "```exec"  NL , { stmt } , "```" ;
fn      = "```fn:" ident NL , [ "params:" param {"," param} NL ] ,
          [ "returns:" type NL ] , { stmt } , "```" ;
native  = "```native:" ident NL , "lib:" text NL , "symbol:" text NL ,
          "sig:" "(" [type {"," type}] ")" "->" type NL , "```" ;
intent  = "```ai:intent" NL , "name:" ident NL , [ "input:" param {"," param} NL ] ,
          "output:" scalar NL , "prompt:" text NL , [ "fallback:" expr NL ] , "```" ;

route   = "```route:" METHOD path NL , { stmt } , "```" ;   (* `req: map` in scope; must return respond(...) *)
command = "```command:" ident NL , { stmt } , "```" ;      (* `args: list` in scope *)
METHOD  = "GET" | "POST" | "PUT" | "PATCH" | "DELETE" ;
path    = "/" { segment "/" } ;                          (* `:name` segments are captured in req.params *)

param   = ident ":" type ;
type    = "int" | "float" | "string" | "bool" | "list" | "map" | "any" | "void" ;
scalar  = "int" | "float" | "string" | "bool" ;

stmt    = "let" ident "=" expr
        | "set" ident "=" expr
        | "return" [ expr ]
        | "if" expr "then" NL , { stmt } , [ "else" NL , { stmt } ] , "end"
        | "while" expr "do" NL , { stmt } , "end"
        | call ;
(* one statement per line; blank lines and lines starting with # are skipped *)

expr    = or ;
or      = and { "or" and } ;
and     = cmp { "and" cmp } ;
cmp     = add [ ("=="|"!="|"<"|"<="|">"|">=") add ] ;     (* left-assoc in the parser *)
add     = mul { ("+"|"-") mul } ;
mul     = unary { ("*"|"/"|"%") unary } ;
unary   = ( "-" | "not" ) unary | primary ;
primary = INT | FLOAT | STRING | "true" | "false" | "null" | ident | "{" [ expr ":" expr {"," expr ":" expr} ] "}"
        | call | "[" [ expr {"," expr} ] "]" | "(" expr ")" ;
call    = name "(" [ expr {"," expr} ] ")" ;               (* name may contain dots: fs.read *)
```

## 3. AST node types

| Node | Source | Notes |
| --- | --- | --- |
| `FrontmatterConfig` | YAML header | `mdx`, `module`, `entry`, `dependencies`, `permissions`. Unknown keys are errors. |
| `StateDeclaration` | `state` block | typed, constant initializer |
| `FunctionBlock` | `fn:` block | params, return type, statements |
| `ControlFlow` | `if` / `while` inside bodies | `Stmt::If`, `Stmt::While` |
| `NativeBridge` | `native:` block | foreign symbol and signature |
| `AiIntent` | `ai:intent` block | schema-constrained LLM call with optional deterministic fallback |

Types: `int` (i64), `float`, `string`, `bool`, `list`, `map` (string keys), `any`, `void`.
No implicit conversions (`1` is not a `float`; write `1.0`). `any` is gradual
typing: it is accepted anywhere and checked at run time. `null` has type `any`.

## 4. Security model

Frontmatter `permissions:` (all default to empty/false):

```yaml
permissions:
  fs_read:  ["config.txt"]     # literal paths, or "*"
  fs_write: []
  net:      []                    # reserved; no network builtins exist yet
  env:      ["HOME"]
  ffi:      ["libm.so"]
  ai:       true
  listen:   ["127.0.0.1:8787"]   # required if the file has route blocks
```

Frontmatter `persist: "state.json"` saves/loads `state` blocks (needs fs_read and fs_write for that path).

Static rules, enforced by `mdx check`:

- `fs.read`, `fs.write`, `http.get`, `env.get` with a literal target must match
  an entry (or `"*"`) of the matching permission list. (`E0300`)
- A computed (non-literal) target requires an explicit `"*"`. (`E0300`)
- Route blocks need `listen`; `persist` needs matching fs permissions. (`E0303`, `E0304`)
- A `native:` block needs its `lib` in `ffi`. (`E0301`)
- An `ai:intent` block needs `ai: true`. (`E0302`)

The runtime enforces fs/env/ffi/ai/listen dynamically as well; the static check
alone is not a sandbox. Not a security boundary against hostile native libs:
once `ffi` is granted, the callee runs with the process's full rights.

## 5. Diagnostic codes

E0001 not an mdx file, E0002-E0005 frontmatter, E0100 expression syntax,
E0110 names, E0120-E0164 block syntax, E0200-E0203 duplicates,
E0210 missing return, E0220-E0222 entry point, E0230-E0233 types,
E0240-E0243 names/calls, E0300-E0302 permissions.

## 6. Runtime semantics (implemented)

- Tree-walking interpreter; values are immutable copies (`set xs = push(xs, 1)`).
- Integer overflow, division by zero, bad index, wrong dynamic type: runtime
  error with a span, never a panic. Each statement/call spends step budget; HTTP
  requests get 50M steps.
- HTTP: one lock around the interpreter, so route bodies run one at a time.
- `ai:intent` runs only `fallback:` (no LLM provider exists in this build).
- `mdx build` bundles the interpreter with the source; it is not a compiler.

## 7. Design goals vs current state (honest)

| Goal | State |
| --- | --- |
| Static typing | Partial. Typed code is checked; `any` and `null` weaken it. |
| No null | Not met. `null` exists. Plan: remove it, add option/result values. |
| Explicit errors | Not met. Runtime errors abort. Plan: `result` type and `try`. |
| Capability model | Met statically and at runtime (fs, env, ffi, ai, listen). |
| Faster than Go / safer than Rust | Not met and not claimed. See BENCHMARKS.md. |
| Small static binary | 3.5 MB static musl x86_64 builds. Other targets untested. |

## 8. Roadmap (not built)

1. Performance: typed fast paths, resolved variable slots, bytecode VM.
2. Evaluate Cranelift JIT/AOT or transpiling a typed subset to Rust/C.
3. Result/option types, remove `null`, module imports and dependencies.
4. Web target and mobile via code generation (Flutter/React Native) from the
   same Markdown definition. Not started.
5. Lightweight VM for small boards (Raspberry Pi class is plausible with the
   current binary; microcontrollers are not, they need a separate small
   bytecode VM without tokio or std).
6. Wasm modules, real `ai:intent` providers, `http.get`, Markdown tables as
   state, route headings.
