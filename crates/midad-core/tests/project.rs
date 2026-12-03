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
print(str(twice(21)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    assert_eq!(sources.files.len(), 2, "entry plus one import");
    let (prog, diags) = project::analyze(&sources);
    assert!(diags.is_empty(), "static errors: {diags:?}");
    let prog = prog.expect("program");
    assert!(prog.functions.iter().any(|f| f.name == "twice"), "the imported function is not in the merged program");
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
print(str(twice(2)));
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
fn a_duplicate_declaration_is_reported() {
    let t = temp("dup");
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

```fn
function twice(n: number): number {
  return n;
}
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let (_prog, diags) = project::analyze(&sources);
    assert!(codes(&diags).contains(&"E0312"), "diags: {diags:?}");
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
let got = peek();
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
print(str(twice(2)));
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
print(str(twice(2)));
```
"#,
    );
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let warnings = project::lint(&sources, &t.0);
    assert_eq!(codes(&warnings), vec!["W004"], "warnings: {warnings:?}");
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
print(str(twice(2)));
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
    let (sources, import_diags) = project::load(&t.0.join("main.md"));
    assert!(import_diags.is_empty(), "import errors: {import_diags:?}");
    let warnings = project::lint(&sources, &t.0);
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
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
