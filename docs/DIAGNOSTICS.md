# Diagnostics, and the machine-readable form of them

Every refusal midad makes carries a code, a place in the file, a message, and
where the checker knows it, the two sides of the mismatch and the fix. A person
reads that as the text report `midad check` prints. A program reads it as JSON:

    midad check app.md --json

```json
{
  "ok": false,
  "command": "check",
  "files": 3,
  "diagnostics": [
    {
      "code": "E0230",
      "severity": "error",
      "message": "type mismatch: expected float, found number",
      "file": "app.md",
      "line": 12,
      "column": 18,
      "end_line": 12,
      "end_column": 19,
      "expected": "float",
      "actual": "number",
      "fix": "write the literal with a decimal point, e.g. `1.0`"
    }
  ],
  "summary": { "errors": 1, "warnings": 0 }
}
```

`midad explain E0402` prints one row: the code, its severity, the message
template and the fix. `midad explain` with no code prints the whole table, and
`--json` gives `{code, severity, message, fix}`. The table it reads is this
document, embedded in the binary, so there is one table and it cannot drift from
what a person reads here.

- `ok` is true when there are no errors. Warnings do not change it, and they do
  not change the exit code.
- Every diagnostic has all eleven fields. A field that does not apply is `null`,
  never absent, so a reader can rely on the shape instead of guessing. Field
  order in the printed object is alphabetical and is not part of the contract.
- `file`, `line`, `column`, `end_line` and `end_column` are 1-based and point at
  the `.md` file the user wrote, not at a module name inside the compiler.
- `expected` and `actual` are short names (a type, a target), never a sentence.
  They are filled where the checker knows both sides; today that is `E0230`
  (type mismatch: the wanted type and the found one), `E0121` (unknown type: the
  accepted type names and the one written) and `E0300` (permission: what is
  granted today and the target the call needs). The rest carry `null`, and the
  message says the same thing in prose.
- `fix` is the same line the text report prints after `help:`: the shortest
  change that makes the program correct, or the alternative the checker would
  accept.
- A whole-project warning with no single place in a file (a vendored copy that
  changed, `W003`) carries `null` for the position fields.

Exit codes: `0` when there are no errors, `1` when there is at least one, and
`2` when the command itself was wrong (a path that does not exist, an unknown
flag). `--json` changes what is printed, not the exit code.

## The same object from `build` and `run`

`midad build --json` and `midad run --json` answer in the object above, so a
caller reads one shape from every command:

    midad run app.md --json

```json
{
  "ok": true,
  "command": "run",
  "phase": "execute",
  "files": 1,
  "output": "hello\n",
  "diagnostics": [],
  "summary": { "errors": 0, "warnings": 0 }
}
```

- `phase` says how far the command got: `load` (reading the project), `check`
  (type-check and lint), `backend` (compiling), `execute` (running), `serving`
  (a server started) or `done` (the command finished). A failure leaves `phase`
  at the step that failed.
- `build` adds `out`, the artifact it wrote, and `backend`: `c`, `cranelift` or
  `bundle`. `run` adds `output`, the program's own `print` output, and
  `command_name` when a declared command ran.
- In json mode nothing goes to stderr as free text. A failure with no place in
  a file (an unknown flag, a missing toolchain, a refused `--listen`) becomes a
  diagnostic with `code: null`, a `message`, and a `fix` where there is one.
- A program with routes is not captured: its output belongs to the requests, so
  it keeps streaming. The object is printed when the server starts, with
  `phase: "serving"`, `listen` and `workers`. A later fatal error can only
  reach stderr, because a second object on stdout would break "stdout is one
  object".
- `--json` with `--watch` is refused: watch streams a program, so there is no
  single answer to report.

## The codes

The table below is generated from the strings the compiler actually emits, so a
code that exists in the source and not here fails `tests/codes.rs`. The message
column is the template the checker formats (`{}` marks a value it fills in) and
the fix column is the `help:` line it attaches, or `-` when the message is built
at the call site and carries its own advice.

| code | severity | message | fix |
| --- | --- | --- | --- |
| `E0001` | error | not an executable midad file: missing YAML frontmatter with a `midad:` version key | plain Markdown is never executed; start the file with `---`, `midad: "0.1"`, `module: name`, `---`. A file written before the rename may say `mdx: "0.1"` instead; that still works |
| `E0002` | error | frontmatter is never closed with `---` | - |
| `E0003` | error | unsupported language version `{}` (this parser supports "0.1") | - |
| `E0004` | error | invalid module name `{}` | use letters, digits and underscores, starting with a letter |
| `E0005` | error | invalid frontmatter: {e} | - |
| `E0006` | error | frontmatter has both `midad:` and `mdx:` version keys | keep one: `midad: "0.1"`. `mdx:` is only for files written before the rename |
| `E0100` | error | - | - |
| `E0101` | error | `{open}` is never closed | add `{close}` where this `{open}` ends |
| `E0102` | error | blocks are nested too deeply | move the inner part into its own function |
| `E0110` | error | invalid command name `{name}` | - |
| `E0111` | error | a ```fn block holds `function name(param: type): return {` declarations | - |
| `E0120` | error | expected `name: type = value;` | - |
| `E0121` | error | unknown type `{t}` | types: number, float, string, boolean, list, map, any |
| `E0130` | error | parameter must look like `name: type` | - |
| `E0140` | error | signature must look like `(number, float) -> float` | - |
| `E0141` | error | unknown native field; expected lib, symbol or sig | - |
| `E0142` | error | native block needs both `lib:` and `symbol:` | - |
| `E0150` | error | unknown ai:intent field; expected name, input, output, prompt or fallback | - |
| `E0151` | error | ai:intent needs `name:`, `output:` and `prompt:` | - |
| `E0160` | error | invalid variable name `{name}` | - |
| `E0161` | error | `{kw}` wants the `{{` at the end of the line, with the body on the lines below | put the opening brace last on its line, the statements under it, and `}` on its own line; a body on the same line as the `{` is not supported |
| `E0162` | error | `{kw}` block is missing a closing `}}` | - |
| `E0163` | error | unexpected text after `}}`: `{rest}` | - |
| `E0164` | error | `if let` supports the `Some(name)`, `Ok(name)` and `Err(name)` patterns | - |
| `E0165` | error | expected `;` at the end of the statement | terminate let/const/assignment/return/call statements with `;` |
| `E0166` | error | `for` needs an opening brace at the end of the line: `for x in xs {` | - |
| `E0170` | error | unknown HTTP method `{method}` | - |
| `E0171` | error | route path must start with `/`, e.g. ```route:GET /items/:id | - |
| `E0172` | error | invalid route handler `{h}` | - |
| `E0173` | error | route {} {} names handler `{}` and also has statements | keep one: either the handler name in the fence, or the statements in the body |
| `E0180` | error | invalid type name `{n}` | - |
| `E0181` | error | invalid interface name `{name}` | - |
| `E0182` | error | a ```types block holds `type Name = <type>;` and `interface Name {` declarations | - |
| `E0200` | error | `{name}` is already defined | - |
| `E0201` | error | state `{}` is declared twice | - |
| `E0202` | error | state initializers must be constant literals | - |
| `E0203` | error | `{name}` is already declared in this scope | - |
| `E0204` | error | route {} {} is defined twice | - |
| `E0210` | error | function `{}` returns {} but not every path returns a value | - |
| `E0220` | error | entry point `{e}` is not defined by any fn block | - |
| `E0221` | error | entry point `{e}` must take no parameters | - |
| `E0222` | error | no entry point: set `entry:` in the frontmatter, define fn:main, a route, a command, or an exec block | - |
| `E0230` | error | type mismatch: expected {}, found {} | write the literal with a decimal point, e.g. `1.0` |
| `E0231` | error | cannot bind a void value | - |
| `E0232` | error | `return` needs a {} value | - |
| `E0233` | error | this block returns no value | - |
| `E0234` | error | cannot assign to `{name}`: it is a `const` | declare it with `let {name} = ...` to make it mutable |
| `E0235` | error | `{word}` outside a loop | `break` and `continue` only work inside a `while` loop |
| `E0240` | error | assignment to undeclared variable `{name}` | declare it first with `let {name} = ...` |
| `E0241` | error | unknown variable `{n}` | state `{n}` is declared in module `{module}`: write `{module}.{n}` |
| `E0242` | error | unknown function `{name}` | `{name}` is declared in module `{module}`: call it as `{module}.{name}` |
| `E0243` | error | `if let {}` needs {}, found {} | - |
| `E0260` | error | `{name}(...)` changes its first argument in place and answers nothing, so it has no value to use here | write `{name}(...)` as a statement of its own instead of `x = {name}(...)` |
| `E0245` | error | `?` needs an option or result value, found {} | - |
| `E0246` | error | `?` can only be used in a function that returns an option or result (this one returns {}) | - |
| `E0247` | error | the `par` accumulator `{acc}` is {}; only a number can be summed across threads | declare it as a number first: `let total = 0;` |
| `E0248` | error | in a `par` body `{acc}` can only be updated as `{acc} = {acc} + value` | each thread keeps its own copy and the copies are added together at the end |
| `E0249` | error | `return` is not allowed inside a `par` body | - |
| `E0250` | error | a `par` body cannot contain another `par` | - |
| `E0251` | error | `html:{name}` block is empty | - |
| `E0252` | error | `html:{name}` is defined twice | - |
| `E0253` | error | `html:{name}`: {m} | - |
| `E0254` | error | no `html:{t}` block in this program | add a ```html:NAME block with that name |
| `E0255` | error | a `before` block runs before a route, and this program has no routes | add a `route:` block, or move this code into `exec` |
| `E0256` | error | route handler `{}` is not a function in this program | a handler must be declared in a `fn` block and imported if it lives in a library |
| `E0257` | error | route handler `{}` must take one map and return a map | write `function it(req: map): map { ... return respond(status, body); }` |
| `E0300` | error | `{name}` is not permitted: missing `{cap}` permission (E0300 has one message per refusal: this one, a computed target that needs a grant, and `eval_source` without `eval: true`) | add the missing grant under `permissions:` in the frontmatter, or use a literal target |
| `E0301` | error | native library `{}` requires the `ffi` permission | add `ffi: ["{}"]` under `permissions:` in the frontmatter |
| `E0302` | error | ai:intent `{}` requires `ai: true` in permissions | add `ai: true` under `permissions:` in the frontmatter |
| `E0303` | error | routes require the `listen` permission | add `listen: ["127.0.0.1:8080"]` under `permissions:` in the frontmatter |
| `E0304` | error | `persist: {p}` needs both `fs_read` and `fs_write` permission for that path | add "{p}" to `fs_read` and `fs_write` |
| `E0305` | error | `static: "{dir}"` serves a directory, so it needs an `fs_read` grant that covers it | add `fs_read: ["{dir}/"]` under `permissions:` in the frontmatter |
| `E0310` | error | import cycle: {} | a file cannot import itself, directly or through another file |
| `E0311` | error | - | - |
| `E0312` | error | two imported files are both module `{alias}` | `{other_path}` and `{}`; import one of them `as another_name` |
| `E0313` | error | import `{imp}` must name a `.md` file | - |
| `E0314` | error | `{}` is imported but is not a midad program | an imported file needs the same YAML frontmatter as any other program: `---`, `midad: "0.1"`, `module: name`, `---` |
| `E0315` | error | this file is imported, so its `exec` block will not run | an import adds declarations only: move the `exec` block to the program that runs, or make this file the entry point |
| `E0316` | error | this file is imported, so its routes will not be served | an import adds declarations only: move the route to the program that serves it |
| `E0317` | error | this file is imported, so its commands will not exist | an import adds declarations only: move the command to the program that runs |
| `E0318` | error | `{alias}` cannot be a module alias | an alias is letters, digits and `_`, and cannot start with a digit |
| `E0319` | error | this file is imported, so its `before` block will not run | middleware belongs to the program that serves the routes: move the `before` block into the entry file |
| `E0341` | error | `{n}` is a function, and a function name is not a value here | a function name can only be an argument for a `fn` parameter; to call it, write `{n}(...)` |
| `E0342` | error | `{n}` has a `fn` parameter itself, so it cannot be passed as one | wrap it in a plain function that calls it with the function you mean |
| `E0343` | error | `fn` is only a parameter type, not {what} | a function name can be passed as an argument to a `fn` parameter, and nowhere else |
| `E0344` | error | `{}` takes {} arguments, this passes {} | the parameters are ({}) |
| `E0345` | error | `{n}` is a `fn` parameter, so it cannot be assigned or reused as a variable name | pick another name for the variable |
| `E0346` | error | `{n}` is both a variable here and the name of a function | a variable cannot be passed as a function; rename the variable so the name means the function |
| `E0402` | error | `{}` mounts a route but is not under `routes/` | move it to `routes/{}.md`, or move its `route:` blocks into the entry file if it is meant to be the entry's own handler |
| `E0403` | error | `{}` is under `routes/` but mounts no route and no route names one of its handlers | move it to `lib/` if it is code the handlers call, or add a `route:METHOD /path name` block in the entry file if it is a handler |
| `E0404` | error | two files declare the module `{}` | rename this one's `module:` to something else and update the imports that name it; `{}` already uses that name |
| `W001` | warning | `{}` has no `midad.toml`; using `{}` as the entry | add a `midad.toml` with `[project]` and `entry = "main.md"`, or pass the entry file explicitly |
| `W002` | warning | import `{imp}` reaches outside the project directory | keep a project's files inside its own directory; an import that climbs out is a dependency that will not travel with the project |
| `W003` | warning | {} has changed since it was vendored from {}: run `midad vendor {}` to refresh it, or delete {}/.vendor if you meant to fork it | run `midad vendor` to copy the current files, or change the program to match the vendored ones |
| `W004` | warning | module `{}` does not match the file name `{stem}` | name the module `{want}` so a reader can find a file by its module name |
| `W005` | warning | function `{shown}` is not snake_case | write `{}` |
| `W006` | warning | state `{shown}` is not snake_case | write `{}` |
| `W007` | warning | imported module `{shown}` is outside the conventional layout | put your own modules in `lib/`, handlers in `routes/`, and copies of other people's libraries in `vendor/` |
| `W008` | warning | `/` now yields a float, so this is not integer division | write `idiv(a, b)` for integer division; it floors, so `idiv(-7, 2)` is -4 |
| `W009` | warning | `{}` takes a `fn` parameter and is never called, so its body is not checked | a function with a `fn` parameter is checked once per function it is called with |
