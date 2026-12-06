//! Multi-file programs: `imports:` in the frontmatter.
//!
//! Each test writes a small project to a temp directory and loads it the way
//! the CLI does, so what is tested is the path a user's `midad run` takes.
#![allow(clippy::expect_used)]

use midad_core::project;
use std::path::{Path, PathBuf};

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn temp(tag: &str) -> TempDir {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("midad-project-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    TempDir(dir)
}

fn write(dir: &Path, name: &str, body: &str) {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("mkdir");
    }
    std::fs::write(p, body).expect("write");
}

fn codes(diags: &[midad_core::Diagnostic]) -> Vec<&'static str> {
    diags.iter().map(|d| d.code).collect()
}

const LIB: &str = r#"---
midad: "0.1"
module: lib
---

```fn
function twice(n: number): number {
  return n * 2;
}
```
"#;

#[test]
fn an_import_adds_its_functions() {
    let t = temp("adds");
    write(&t.0, "lib.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
---

```exec
print(str(lib.twice(21)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    assert_eq!(sources.files.len(), 2, "entry plus one import");
    let (prog, diags) = project::analyze(&sources);
    assert!(diags.is_empty(), "static errors: {diags:?}");
    let prog = prog.expect("program");
    assert!(prog.functions.iter().any(|f| f.name == "lib__twice"), "the imported function is not in the merged program");
}

#[test]
fn a_missing_import_is_reported() {
    let t = temp("missing");
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./nope.md
---
"#,
    );
    let (_sources, diags) = project::load(&t.0.join("main.md"));
    assert_eq!(codes(&diags), vec!["E0311"], "diags: {diags:?}");
    assert!(diags[0].message.contains("nope.md"), "message: {}", diags[0].message);
}

#[test]
fn an_import_cycle_names_the_chain() {
    let t = temp("cycle");
    write(
        &t.0,
        "a.md",
        r#"---
midad: "0.1"
module: a
imports:
  - ./b.md
---
"#,
    );
    write(
        &t.0,
        "b.md",
        r#"---
midad: "0.1"
module: b
imports:
  - ./a.md
---
"#,
    );
    let (_sources, diags) = project::load(&t.0.join("a.md"));
    assert_eq!(codes(&diags), vec!["E0310"], "diags: {diags:?}");
    assert!(diags[0].message.contains("a.md -> b.md -> a.md"), "chain: {}", diags[0].message);
}

#[test]
fn a_diamond_loads_each_file_once() {
    let t = temp("diamond");
    write(&t.0, "shared.md", LIB);
    write(
        &t.0,
        "left.md",
        r#"---
midad: "0.1"
module: left
imports:
  - ./shared.md
---
"#,
    );
    write(
        &t.0,
        "right.md",
        r#"---
midad: "0.1"
module: right
imports:
  - ./shared.md
---
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./left.md
  - ./right.md
---

```exec
print(str(lib.twice(2)));
```
"#,
    );
    let (sources, diags) = project::load(&t.0.join("main.md"));
    assert!(diags.is_empty(), "import errors: {diags:?}");
    assert_eq!(sources.files.len(), 4, "main, left, right and shared once");
    let (prog, diags) = project::analyze(&sources);
    assert!(diags.is_empty(), "static errors: {diags:?}");
    assert_eq!(prog.expect("program").functions.len(), 1, "`twice` must not be merged twice");
}

#[test]
fn two_files_may_declare_the_same_name() {
    let t = temp("samename");
    write(&t.0, "lib.md", LIB);
    write(
        &t.0,
        "other.md",
        r#"---
midad: "0.1"
module: other
---

```fn
function twice(n: number): number {
  return n + 1;
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
  - ./other.md
---

```exec
print(str(lib.twice(2)) + " " + str(other.twice(2)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (_prog, diags) = project::analyze(&sources);
    assert!(diags.is_empty(), "two modules may both declare `twice`: {diags:?}");
}

#[test]
fn two_files_cannot_take_the_same_alias() {
    let t = temp("alias");
    write(&t.0, "lib.md", LIB);
    write(
        &t.0,
        "other.md",
        r#"---
midad: "0.1"
module: lib
---

```fn
function other(n: number): number {
  return n;
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
  - ./other.md
---
"#,
    );
    let (_sources, diags) = project::load(&t.0.join("main.md"));
    assert_eq!(codes(&diags), vec!["E0312"], "diags: {diags:?}");
    assert!(diags[0].help.as_deref().unwrap_or("").contains("as another_name"), "help: {:?}", diags[0].help);
}

#[test]
fn an_imported_file_does_not_run_and_serves_no_route() {
    let t = temp("norun");
    write(
        &t.0,
        "lib.md",
        r#"---
midad: "0.1"
module: lib
---

```exec
print("from the library");
```

```route:GET /from-lib
print("route");
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
---

```exec
print("from the entry");
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (prog, diags) = project::analyze(&sources);
    // The imported `exec` and route are dropped, and saying so is the point: a
    // file that looks like it runs and silently does not is the worst outcome.
    let got = codes(&diags);
    assert!(got.contains(&"E0315"), "no warning about the dropped exec: {diags:?}");
    assert!(got.contains(&"E0316"), "no warning about the dropped route: {diags:?}");
    let prog = prog.expect("program");
    assert_eq!(prog.exec.len(), 1, "only the entry file's exec belongs to the program");
    assert!(prog.routes.is_empty(), "an imported file must not add a route");
}

#[test]
fn permissions_do_not_flow_from_the_importing_file() {
    let t = temp("perms");
    write(
        &t.0,
        "lib.md",
        r#"---
midad: "0.1"
module: lib
---

```fn
function peek(): option {
  return read_file("/etc/hostname");
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
---
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (_prog, diags) = project::analyze(&sources);
    assert!(codes(&diags).contains(&"E0300"), "a library must not widen the grant: {diags:?}");
}

#[test]
fn a_granted_path_still_covers_imported_code() {
    let t = temp("granted");
    write(
        &t.0,
        "lib.md",
        r#"---
midad: "0.1"
module: lib
permissions:
  fs_read: []
---

```fn
function peek(): option {
  return read_file("/etc/hostname");
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
permissions:
  fs_read:
    - /etc/hostname
---

```exec
let got = lib.peek();
print("ok");
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (_prog, diags) = project::analyze(&sources);
    assert!(diags.is_empty(), "the entry's grant covers the imported function: {diags:?}");
}

#[test]
fn an_import_that_is_not_a_program_is_reported() {
    let t = temp("notprog");
    write(&t.0, "notes.md", "# just notes\n\nno frontmatter here\n");
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./notes.md
---
"#,
    );
    let (_sources, diags) = project::load(&t.0.join("main.md"));
    assert_eq!(codes(&diags), vec!["E0314"], "diags: {diags:?}");
}

#[test]
fn an_import_must_name_a_markdown_file() {
    let t = temp("ext");
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.txt
---
"#,
    );
    let (_sources, diags) = project::load(&t.0.join("main.md"));
    assert_eq!(codes(&diags), vec!["E0313"], "diags: {diags:?}");
}

#[test]
fn a_diagnostic_points_at_the_file_it_came_from() {
    let t = temp("locate");
    write(
        &t.0,
        "lib.md",
        r#"---
midad: "0.1"
module: lib
---

```fn
function twice(n: number): number {
  return missing_function(n);
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
---

```exec
print(str(lib.twice(2)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (_prog, diags) = project::analyze(&sources);
    let d = diags.iter().find(|d| d.code == "E0242").unwrap_or_else(|| panic!("no unknown-function error: {diags:?}"));
    let (file, local) = sources.localize(d);
    assert!(sources.files[file].path.ends_with("lib.md"), "reported against {:?}", sources.files[file].path);
    let (line, _col) = local.line_col(sources.text(file));
    assert!(line > 1, "line {line} is not inside the imported file");
}

#[test]
fn a_library_module_name_should_match_its_file() {
    let t = temp("modname");
    write(
        &t.0,
        "money.md",
        r#"---
midad: "0.1"
module: cash
---

```fn
function twice(n: number): number {
  return n * 2;
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./money.md
---

```exec
print(str(cash.twice(2)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let warnings = project::lint(&sources, &t.0);
    let got = codes(&warnings);
    assert!(got.contains(&"W004"), "no module-name warning: {warnings:?}");
    assert!(warnings.iter().all(|d| d.is_warning()), "must not be fatal: {warnings:?}");
    assert!(warnings[0].is_warning(), "a naming rule must not be fatal");
}

#[test]
fn an_import_that_climbs_out_of_the_project_is_a_warning() {
    let outer = temp("escape");
    std::fs::create_dir_all(outer.0.join("proj")).expect("mkdir");
    write(
        &outer.0,
        "shared.md",
        r#"---
midad: "0.1"
module: shared
---

```fn
function twice(n: number): number {
  return n * 2;
}
```
"#,
    );
    write(
        &outer.0,
        "proj/main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ../shared.md
---

```exec
print(str(lib.twice(2)));
```
"#,
    );
    let (sources, import_diags) = project::load(&outer.0.join("proj/main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let warnings = project::lint(&sources, &outer.0.join("proj"));
    assert_eq!(codes(&warnings), vec!["W002"], "warnings: {warnings:?}");
}

#[test]
fn a_clean_project_produces_no_warnings() {
    let t = temp("clean");
    write(&t.0, "lib/lib.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib/lib.md
---

```exec
print(str(lib.twice(2)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let warnings = project::lint(&sources, &t.0);
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
}

/// The conventional layout is advice, not a rule: a module outside `lib/`,
/// `routes/` or `vendor/` still checks and still runs, and says where it would
/// rather live.
#[test]
fn a_module_outside_the_conventional_layout_is_a_warning() {
    let t = temp("layout");
    write(&t.0, "store.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./store.md
---

```exec
print(str(store.twice(2)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let warnings = project::lint(&sources, &t.0);
    let got = codes(&warnings);
    assert!(got.contains(&"W007"), "no layout warning: {warnings:?}");
    assert!(warnings.iter().all(|d| d.is_warning()), "layout must not be fatal: {warnings:?}");
}

#[test]
fn a_camel_case_function_is_a_warning_not_an_error() {
    let src = "---\nmidad: \"0.1\"\nmodule: t\n---\n\n```fn\nfunction myFunc(n: number): number {\n  return n;\n}\n```\n\n```exec\nprint(str(myFunc(1)));\n```\n";
    let (_prog, diags) = midad_core::analyze(src);
    let got = codes(&diags);
    assert!(got.contains(&"W005"), "no naming warning: {diags:?}");
    assert!(diags.iter().all(|d| d.is_warning()), "naming must not be fatal: {diags:?}");
}

#[test]
fn snake_case_names_are_quiet() {
    let src = "---\nmidad: \"0.1\"\nmodule: t\n---\n\n```fn\nfunction add_note(title: string): string {\n  return trim(title);\n}\n```\n\n```exec\nprint(add_note(\" x \"));\n```\n";
    let (_prog, diags) = midad_core::analyze(src);
    assert!(diags.is_empty(), "unexpected diagnostics: {diags:?}");
}

/// Load, analyze and run a project the way `midad run` does.
fn run_project(entry: &Path) -> (Result<String, String>, Vec<midad_core::Diagnostic>) {
    use midad_core::runtime::Runtime;
    let (sources, import_diags) = project::load(entry);
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (prog, diags) = project::analyze(&sources);
    let Some(prog) = prog else {
        return (Err("no program".to_string()), diags);
    };
    let mut rt = match Runtime::new(&prog) {
        Ok(rt) => rt,
        Err(e) => return (Err(e.message), diags),
    };
    rt.capture = Some(String::new());
    rt.fuel = 1_000_000;
    let ran = rt.run_main().map_err(|e| e.message);
    match ran {
        Ok(()) => (Ok(rt.capture.take().unwrap_or_default()), diags),
        Err(e) => (Err(e), diags),
    }
}

/// The name a user writes is `module.name`; the name inside the compiler is
/// `module__name`. Every message goes through the display map, so an error
/// never quotes the second one.
#[test]
fn a_mangled_name_is_shown_as_the_user_wrote_it() {
    let t = temp("display");
    write(&t.0, "lib.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
---

```exec
print(str(lib.twice(2)));
```
"#,
    );
    let (sources, _diags) = project::load(&t.0.join("main.md"));
    assert_eq!(sources.display("lib__twice"), "lib.twice");
    assert_eq!(sources.display("`lib__twice` is not snake_case"), "`lib.twice` is not snake_case");
    assert_eq!(sources.display("no module here"), "no module here");
}

#[test]
fn an_import_can_be_renamed_with_as() {
    let t = temp("as");
    write(&t.0, "lib.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md as cash
---

```exec
print(str(cash.twice(21)));
```
"#,
    );
    let (out, diags) = run_project(&t.0.join("main.md"));
    assert!(diags.is_empty(), "static errors: {diags:?}");
    assert_eq!(out, Ok("42\n".to_string()));
}

/// A module's own functions call each other unqualified, and still do after
/// the rename: renaming declarations without rewriting the references inside
/// the file would break the module that uses them most.
#[test]
fn a_module_function_calls_its_own_module() {
    let t = temp("internal");
    write(
        &t.0,
        "money.md",
        r#"---
midad: "0.1"
module: money
---

```fn
function cents(n: number): number {
  return n * 100;
}

function total(a: number, b: number): number {
  return cents(a) + cents(b);
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./money.md
---

```exec
print(str(money.total(3, 4)));
```
"#,
    );
    let (out, diags) = run_project(&t.0.join("main.md"));
    assert!(diags.is_empty(), "static errors: {diags:?}");
    assert_eq!(out, Ok("700\n".to_string()));
}

/// State belongs to its module. The module writes it unqualified; the entry
/// file reads it through the module name.
#[test]
fn module_state_is_owned_by_its_module() {
    let t = temp("state");
    write(
        &t.0,
        "store.md",
        r#"---
midad: "0.1"
module: store
---

```state
count: number = 0;
```

```fn
function bump(): number {
  count = count + 1;
  return count;
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./store.md
---

```exec
print(str(store.bump()));
print(str(store.count));
```
"#,
    );
    let (out, diags) = run_project(&t.0.join("main.md"));
    assert!(diags.is_empty(), "static errors: {diags:?}");
    assert_eq!(out, Ok("1\n1\n".to_string()));
}

/// A local of the same name as a module-level declaration is still a local:
/// renaming must not reach through a shadow.
#[test]
fn a_local_may_shadow_a_module_state() {
    let t = temp("shadow");
    write(
        &t.0,
        "store.md",
        r#"---
midad: "0.1"
module: store
---

```state
count: number = 7;
```

```fn
function peek(): number {
  let count = 5;
  return count;
}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./store.md
---

```exec
print(str(store.peek()));
print(str(store.count));
```
"#,
    );
    let (out, diags) = run_project(&t.0.join("main.md"));
    assert!(diags.is_empty(), "static errors: {diags:?}");
    assert_eq!(out, Ok("5\n7\n".to_string()));
}

/// Templates are named in a string, so the string is renamed too.
#[test]
fn an_imported_template_is_rendered_through_its_module() {
    let t = temp("template");
    write(
        &t.0,
        "view.md",
        r#"---
midad: "0.1"
module: view
---

```html:page
p: count is {{ total }}
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./view.md
---

```state
total: number = 0;
```

```exec
print(html("view.page"));
```
"#,
    );
    let (out, diags) = run_project(&t.0.join("main.md"));
    assert!(diags.is_empty(), "static errors: {diags:?}");
    assert_eq!(out, Ok("<p>: count is 0</p>\n".to_string()));
}

/// The mistake namespacing makes likely: calling a function by its short name.
/// The error has to say where it lives, not just that it is unknown.
#[test]
fn an_unqualified_imported_call_says_which_module() {
    let t = temp("hint");
    write(&t.0, "lib.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
---

```exec
print(str(twice(2)));
```
"#,
    );
    let (_out, diags) = run_project(&t.0.join("main.md"));
    let d = diags.iter().find(|d| d.code == "E0242").unwrap_or_else(|| panic!("no unknown-function error: {diags:?}"));
    let help = d.help.as_deref().unwrap_or("");
    assert!(help.contains("lib.twice"), "help: {help}");
}

/// `int.parse` is a builtin, so `int` cannot also be a module.
#[test]
fn an_alias_cannot_be_a_builtin_module() {
    let t = temp("reserved");
    write(&t.0, "lib.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md as int
---
"#,
    );
    let (_sources, diags) = project::load(&t.0.join("main.md"));
    assert_eq!(codes(&diags), vec!["E0318"], "diags: {diags:?}");
}

#[test]
fn an_alias_must_be_a_name() {
    let t = temp("badalias");
    write(&t.0, "lib.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md as "not a name"
---
"#,
    );
    let (_sources, diags) = project::load(&t.0.join("main.md"));
    assert_eq!(codes(&diags), vec!["E0318"], "diags: {diags:?}");
}

/// A command in an imported file is dropped like its routes, and said so:
/// `E0317`. Silent dropping is the failure this project refuses.
#[test]
fn an_imported_file_serves_no_command() {
    let t = temp("nocommand");
    write(
        &t.0,
        "lib.md",
        r#"---
midad: "0.1"
module: lib
---

```command:report
print("from the library");
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
---
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (prog, diags) = project::analyze(&sources);
    assert!(codes(&diags).contains(&"E0317"), "no warning about the dropped command: {diags:?}");
    assert!(prog.expect("program").commands.is_empty(), "an imported file must not add a command");
}

/// A `before` block in an imported file is dropped like its routes, and said
/// so: `E0319`. Middleware that silently did not run would be a hole in an
/// authentication check, which is the worst kind of silent failure.
#[test]
fn an_imported_file_runs_no_middleware() {
    let t = temp("nomiddleware");
    write(
        &t.0,
        "lib.md",
        r#"---
midad: "0.1"
module: lib
---

```before
let who = "library";
```
"#,
    );
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib.md
permissions:
  listen: ["127.0.0.1:1"]
---

```before
let who = "entry";
```

```route:GET /me
return respond(200, {"who": who});
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (prog, diags) = project::analyze(&sources);
    assert!(codes(&diags).contains(&"E0319"), "no warning about the dropped middleware: {diags:?}");
    let prog = prog.expect("program");
    assert_eq!(prog.before.len(), 1, "only the entry file's middleware belongs to the program");
}

#[test]
fn an_aliased_import_inside_the_project_does_not_trigger_w002() {
    let t = temp("alias_w002");
    write(&t.0, "lib/math.md", LIB);
    write(
        &t.0,
        "main.md",
        r#"---
midad: "0.1"
module: main
imports:
  - ./lib/math.md as m
---

```exec
print(str(m.twice(4)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (_prog, diags) = project::analyze(&sources);
    assert!(!codes(&diags).contains(&"W002"), "unexpected W002 warning: {diags:?}");
}

/// A handler that mounts a route from `lib/` is a route nobody can find: the
/// entry says what the program answers, and a file under `lib/` is code the
/// handlers call. Refused, with the file to write named in the fix.
#[test]
fn a_handler_outside_routes_is_refused_with_the_move() {
    let t = temp("e0402");
    write(
        &t.0,
        "lib/handler.md",
        "---\nmidad: \"0.1\"\nmodule: handler\n---\n\n```fn\nfunction home(req: any): any {\n  return respond(200, \"ok\", []);\n}\n```\n\n```route:GET / handler.home\n```\n",
    );
    write(
        &t.0,
        "main.md",
        "---\nmidad: \"0.1\"\nmodule: main\nimports:\n  - ./lib/handler.md\n---\n\n```exec\nprint(\"x\");\n```\n",
    );
    let (sources, _) = project::load(&t.0.join("main.md"));
    let diags = project::lint(&sources, &t.0);
    let d = diags.iter().find(|d| d.code == "E0402").unwrap_or_else(|| panic!("no E0402: {diags:?}"));
    assert!(!d.is_warning(), "a misplaced handler is refused, not advised");
    let help = d.help.clone().unwrap_or_default();
    assert!(help.contains("routes/handler.md"), "the fix must name the file: {help}");
}

/// A file under `routes/` that answers nothing sends a reader looking for a
/// handler that is not there.
#[test]
fn a_file_under_routes_that_mounts_nothing_is_refused() {
    let t = temp("e0403");
    write(
        &t.0,
        "routes/util.md",
        "---\nmidad: \"0.1\"\nmodule: util\n---\n\n```fn\nfunction twice(n: number): number {\n  return n * 2;\n}\n```\n",
    );
    write(
        &t.0,
        "main.md",
        "---\nmidad: \"0.1\"\nmodule: main\nimports:\n  - ./routes/util.md\n---\n\n```exec\nprint(str(util.twice(2)));\n```\n",
    );
    let (sources, _) = project::load(&t.0.join("main.md"));
    let diags = project::lint(&sources, &t.0);
    let d = diags.iter().find(|d| d.code == "E0403").unwrap_or_else(|| panic!("no E0403: {diags:?}"));
    assert!(!d.is_warning());
    let help = d.help.clone().unwrap_or_default();
    assert!(help.contains("lib/"), "the fix must say where the file belongs: {help}");
}

/// Two files claiming one module name: every import of it is a guess, and the
/// guess is invisible until the wrong one runs.
#[test]
fn two_files_with_one_module_name_are_refused() {
    let t = temp("e0404");
    write(&t.0, "lib/a.md", "---\nmidad: \"0.1\"\nmodule: store\n---\n\n```fn\nfunction twice(n: number): number {\n  return n * 2;\n}\n```\n");
    write(&t.0, "lib/b.md", "---\nmidad: \"0.1\"\nmodule: store\n---\n\n```fn\nfunction thrice(n: number): number {\n  return n * 3;\n}\n```\n");
    write(
        &t.0,
        "main.md",
        "---\nmidad: \"0.1\"\nmodule: main\nimports:\n  - ./lib/a.md\n  - ./lib/b.md\n---\n\n```exec\nprint(str(store.twice(2)));\n```\n",
    );
    let (sources, _) = project::load(&t.0.join("main.md"));
    let diags = project::lint(&sources, &t.0);
    let d = diags.iter().find(|d| d.code == "E0404").unwrap_or_else(|| panic!("no E0404: {diags:?}"));
    assert!(!d.is_warning());
    let help = d.help.clone().unwrap_or_default();
    assert!(help.contains("lib/a.md"), "the fix must name the file that already uses the name: {help}");
}

/// The shape `midad new` writes has to pass the layout rules, or the scaffolder
/// hands people a project their own tool refuses.
#[test]
fn the_canonical_project_passes_the_layout_rules() {
    // The shape `midad new` writes and the docs describe: handlers live in
    // `routes/`, and the entry mounts them. A route block in an imported file is
    // E0316 (it would not be served), so mounting from the entry is the only
    // canonical form. `crates/midad-cli/tests/new_project.rs` runs the same
    // check through the real binary.
    let t = temp("layout-canonical");
    write(
        &t.0,
        "routes/health.md",
        "---\nmidad: \"0.1\"\nmodule: health\n---\n\n```fn\nfunction check(req: any): any {\n  return respond(200, \"ok\", []);\n}\n```\n",
    );
    write(
        &t.0,
        "lib/greeting.md",
        "---\nmidad: \"0.1\"\nmodule: greeting\n---\n\n```fn\nfunction hello(name: string): string {\n  return \"hello \" + name;\n}\n```\n",
    );
    write(
        &t.0,
        "main.md",
        "---\nmidad: \"0.1\"\nmodule: app\nimports:\n  - ./routes/health.md\n  - ./lib/greeting.md\n---\n\n```exec\nprint(greeting.hello(\"world\"));\n```\n\n```route:GET / health.check\n```\n",
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let diags = project::lint(&sources, &t.0);
    let layout: Vec<&str> = diags.iter().map(|d| d.code).filter(|c| c.starts_with("E04")).collect();
    assert!(layout.is_empty(), "the canonical layout must be clean: {diags:?}");
}
