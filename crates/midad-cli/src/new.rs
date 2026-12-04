//! `midad new <dir>`: a project that runs on the first command.
//!
//! The first five minutes decide whether anyone sees what midad does, and
//! "write a Markdown file with a YAML header and the right fence names" is
//! enough friction to lose a reader before the first `print`. This writes a
//! project that `midad check` accepts and `midad run .` serves, so the first
//! command produces something visible instead of a diagnostic.
//!
//! It refuses to write into a directory that already has anything in it: a
//! scaffolder that overwrites is a scaffolder people are afraid to run.

use std::fs;
use std::path::Path;

/// The manifest every project needs. `midad run .` reads it to find the entry.
fn manifest(name: &str) -> String {
    format!(
        "# `midad run .` reads this file: the entry point, and nothing else yet.\n\
         [project]\n\
         name = \"{name}\"\n\
         entry = \"main.md\"\n"
    )
}

/// The starter program: prose a reader can keep, one route they can curl, and a
/// function with a test-shaped call so the shape of the language is visible.
fn main_md(name: &str) -> String {
    format!(
        r#"---
midad: "0.1"
module: {name}
permissions:
  listen: ["127.0.0.1:8787"]
---

# {name}

A midad program is a Markdown file. The prose is documentation and the fenced
blocks are the program, so the two cannot drift apart.

`midad run .` serves the routes below on <http://127.0.0.1:8787>. Nothing else
in this file runs unless you run it.

```fn
function greeting(name: string): string {{
  return "hello " + name;
}}
```

```exec
print(greeting("world"));
```

```route:GET /
return respond(200, {{"greeting": greeting("world")}});
```

```route:GET /health
return respond(200, {{"ok": true}});
```
"#
    )
}

fn project_readme(name: &str) -> String {
    format!(
        "# {name}\n\nA midad project.\n\n```console\n$ midad check .    # type-check, lint, audit permissions\n$ midad run .      # serve the routes on 127.0.0.1:8787\n$ midad run main.md   # run the `exec` block and print\n```\n\nThe whole program is `main.md`: prose and code in one file. Edit it and run it\nagain.\n"
    )
}

/// A module name from a directory name: `my-app` becomes `my_app`, because the
/// module name is an identifier and a dash is not one.
fn module_name(dir: &str) -> String {
    let base = Path::new(dir)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "app".to_string());
    let mut out = String::new();
    for c in base.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let out = out.trim_matches('_').to_string();
    if out.is_empty() {
        "app".to_string()
    } else if out.starts_with(|c: char| c.is_ascii_digit()) {
        format!("app_{out}")
    } else {
        out
    }
}

pub fn create(dir: &str) -> Result<String, String> {
    let path = Path::new(dir);
    if path.exists() {
        let empty = fs::read_dir(path).map(|mut d| d.next().is_none()).unwrap_or(false);
        if !empty {
            return Err(format!(
                "{dir} already exists and is not empty: `midad new` does not write into an existing directory. \
                 Pick a name that does not exist yet, or remove {dir} first"
            ));
        }
    }
    let name = module_name(dir);
    fs::create_dir_all(path).map_err(|e| format!("cannot create {dir}: {e}"))?;
    let files = [
        ("midad.toml", manifest(&name)),
        ("main.md", main_md(&name)),
        ("README.md", project_readme(&name)),
    ];
    for (file, body) in files {
        let p = path.join(file);
        fs::write(&p, body).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
    }
    Ok(format!(
        "created {dir}\n\nnext:\n  cd {dir}\n  midad check .     # type-check and audit permissions\n  midad run .       # serve http://127.0.0.1:8787\n  midad run main.md # run the exec block and print\n"
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let p = std::env::temp_dir().join(format!("midad-new-test-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    #[test]
    fn module_names_are_identifiers() {
        assert_eq!(module_name("notes"), "notes");
        assert_eq!(module_name("my-app"), "my_app");
        assert_eq!(module_name("My App"), "my_app");
        assert_eq!(module_name("9lives"), "app_9lives");
        assert_eq!(module_name("..."), "app");
    }

    #[test]
    fn a_new_project_checks_clean() {
        let dir = temp_dir("clean");
        let d = dir.to_str().expect("utf-8 path");
        create(d).expect("create");
        let manifest_text = fs::read_to_string(dir.join("midad.toml")).expect("manifest");
        assert!(manifest_text.contains("entry = \"main.md\""), "{manifest_text}");
        let src = fs::read_to_string(dir.join("main.md")).expect("main.md");
        // The scaffold must be a program the checker accepts: a starter that
        // fails its own check is worse than no starter.
        let (prog, diags) = midad_core::analyze(&src);
        assert!(prog.is_some(), "no program: {diags:?}");
        assert!(diags.is_empty(), "starter does not check: {diags:?}");
        assert!(src.contains("```route:GET /"), "no route in starter");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_refuses_a_directory_that_is_not_empty() {
        let dir = temp_dir("busy");
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("keep.txt"), "mine").expect("write");
        let d = dir.to_str().expect("utf-8 path");
        let err = create(d).expect_err("must refuse");
        assert!(err.contains("not empty"), "message: {err}");
        // And it left the file alone.
        assert_eq!(fs::read_to_string(dir.join("keep.txt")).expect("read"), "mine");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_empty_directory_is_accepted() {
        let dir = temp_dir("empty");
        fs::create_dir_all(&dir).expect("mkdir");
        let d = dir.to_str().expect("utf-8 path");
        create(d).expect("create into an empty directory");
        assert!(dir.join("main.md").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
