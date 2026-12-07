//! The frontmatter reader: the one place in the tree that knows YAML.
//!
//! It walks the parser's events rather than a finished value, because two of
//! the things the frontmatter must say need positions: a duplicate key is an
//! error that names the key and both lines, and an unknown key is an error that
//! names the ones that are accepted. A tree built from a linked map would have
//! already dropped the first copy of a repeated key.
//!
//! The surface is small on purpose. A frontmatter holds strings, booleans, a
//! list of strings, a map of strings and a nested map of permissions; anything
//! else is refused with a message that says what was expected.

use crate::ast::{FrontmatterConfig, Permissions};
use saphyr_parser::{Event, Parser, ScalarStyle};
use std::collections::BTreeMap;

/// The keys a frontmatter may carry, in the order the error lists them.
const KEYS: [&str; 9] = ["midad", "mdx", "module", "entry", "persist", "static", "dependencies", "imports", "permissions"];

/// The permission keys, in the order the error lists them.
const PERMISSIONS: [&str; 10] = ["fs_read", "fs_write", "net", "env", "ffi", "listen", "db", "ai", "eval", "vendor"];

/// What a frontmatter turned out to be.
pub enum Frontmatter {
    /// No `midad:` or `mdx:` key: this file is not a midad program.
    NotAProgram,
    /// Both version keys are there, so the file does not say which it means.
    BothVersionKeys,
    Config(FrontmatterConfig),
}

/// One value, with the line it started on so a message can point at it.
struct Node {
    kind: Kind,
    line: usize,
}

enum Kind {
    Null,
    Bool(bool),
    Int(i64),
    Str(String),
    Seq(Vec<Node>),
    Map(Vec<Entry>),
}

struct Entry {
    key: String,
    line: usize,
    value: Node,
}

/// Read a frontmatter. `Err` carries the message for `E0005`; the caller adds
/// the span, because only the caller knows where the frontmatter starts.
pub fn read(text: &str) -> Result<Frontmatter, String> {
    let events: Vec<(Event, usize)> = {
        let mut out = Vec::new();
        let mut parser = Parser::new_from_str(text);
        for item in parser.by_ref() {
            let (event, span) = item.map_err(|e| format!("{e}"))?;
            out.push((event, span.start.line()));
        }
        out
    };
    let mut walker = Walker { events: &events, at: 0 };
    let root = match walker.document()? {
        Some(n) => n,
        None => return Ok(Frontmatter::NotAProgram),
    };
    let Kind::Map(entries) = root.kind else {
        return Err("the frontmatter must be a map of keys".to_string());
    };
    let has_midad = entries.iter().any(|e| e.key == "midad");
    let has_mdx = entries.iter().any(|e| e.key == "mdx");
    if has_midad && has_mdx {
        return Ok(Frontmatter::BothVersionKeys);
    }
    if !has_midad && !has_mdx {
        return Ok(Frontmatter::NotAProgram);
    }
    config(&entries).map(Frontmatter::Config)
}

/// The event walker. Each call takes the events for one node.
struct Walker<'a> {
    events: &'a [(Event<'a>, usize)],
    at: usize,
}

impl<'a> Walker<'a> {
    fn next(&mut self) -> Option<(Event<'a>, usize)> {
        let item = self.events.get(self.at)?.clone();
        self.at += 1;
        Some(item)
    }

    /// The first document's root value, or `None` when the text holds nothing.
    fn document(&mut self) -> Result<Option<Node>, String> {
        loop {
            match self.next() {
                Some((Event::StreamStart, _)) | Some((Event::DocumentStart(_), _)) => continue,
                Some((Event::StreamEnd, _)) | Some((Event::DocumentEnd, _)) | None => return Ok(None),
                Some((event, line)) => return self.node(event, line).map(Some),
            }
        }
    }

    fn node(&mut self, event: Event<'a>, line: usize) -> Result<Node, String> {
        match event {
            Event::Scalar(text, style, _, _) => Ok(Node { kind: scalar(&text, style), line }),
            Event::SequenceStart(_, _) => {
                let mut items = Vec::new();
                loop {
                    match self.next() {
                        Some((Event::SequenceEnd, _)) => break,
                        Some((event, line)) => items.push(self.node(event, line)?),
                        None => return Err("a list is never closed".to_string()),
                    }
                }
                Ok(Node { kind: Kind::Seq(items), line })
            }
            Event::MappingStart(_, _) => {
                let mut entries: Vec<Entry> = Vec::new();
                loop {
                    let (key_event, key_line) = match self.next() {
                        Some((Event::MappingEnd, _)) => break,
                        Some((event, line)) => (event, line),
                        None => return Err("a map is never closed".to_string()),
                    };
                    let key = match key_event {
                        Event::Scalar(text, _, _, _) => text.to_string(),
                        _ => return Err("a map key must be a plain name".to_string()),
                    };
                    if let Some(first) = entries.iter().find(|e| e.key == key) {
                        return Err(format!(
                            "duplicate key `{key}`: it is set on line {} and again on line {key_line}",
                            first.line
                        ));
                    }
                    let (value_event, value_line) = match self.next() {
                        Some((event, line)) => (event, line),
                        None => return Err(format!("key `{key}` has no value")),
                    };
                    let value = self.node(value_event, value_line)?;
                    entries.push(Entry { key, line: key_line, value });
                }
                Ok(Node { kind: Kind::Map(entries), line })
            }
            Event::Alias(_) => Err("an alias is not supported in a frontmatter".to_string()),
            _ => Err("the frontmatter holds a YAML form this reader does not accept".to_string()),
        }
    }
}

/// A scalar's value from its text and its style. A quoted scalar is a string
/// whatever it looks like, which is what makes `"true"` a string and `true` a
/// bool.
fn scalar(text: &str, style: ScalarStyle) -> Kind {
    if !matches!(style, ScalarStyle::Plain) {
        return Kind::Str(text.to_string());
    }
    match text {
        "" | "~" | "null" | "Null" | "NULL" => Kind::Null,
        "true" | "True" | "TRUE" => Kind::Bool(true),
        "false" | "False" | "FALSE" => Kind::Bool(false),
        _ => match text.parse::<i64>() {
            Ok(n) => Kind::Int(n),
            Err(_) => Kind::Str(text.to_string()),
        },
    }
}

fn config(entries: &[Entry]) -> Result<FrontmatterConfig, String> {
    for e in entries {
        if !KEYS.contains(&e.key.as_str()) {
            return Err(unknown_key(&e.key, &KEYS, "key"));
        }
    }
    let version = string_of(entries, &["midad", "mdx"])?;
    let module = string_of(entries, &["module"])?;
    let entry = optional_string(entries, "entry")?;
    let persist = optional_string(entries, "persist")?;
    let static_dir = optional_string(entries, "static")?;
    let dependencies = match find(entries, "dependencies") {
        None => BTreeMap::new(),
        Some(n) => {
            let Kind::Map(items) = &n.kind else {
                return Err("`dependencies` must be a map of names to versions".to_string());
            };
            let mut out = BTreeMap::new();
            for item in items {
                let Kind::Str(v) = &item.value.kind else {
                    return Err(format!("`dependencies.{}` must be a string", item.key));
                };
                out.insert(item.key.clone(), v.clone());
            }
            out
        }
    };
    let imports = string_list(entries, "imports")?;
    let permissions = match find(entries, "permissions") {
        None => Permissions::default(),
        Some(n) => permissions(n)?,
    };
    Ok(FrontmatterConfig { version, module, entry, persist, static_dir, dependencies, imports, permissions })
}

fn permissions(node: &Node) -> Result<Permissions, String> {
    let Kind::Map(entries) = &node.kind else {
        return Err("`permissions` must be a map".to_string());
    };
    for e in entries {
        if !PERMISSIONS.contains(&e.key.as_str()) {
            return Err(unknown_key(&e.key, &PERMISSIONS, "permission"));
        }
    }
    let mut out = Permissions::default();
    for e in entries {
        match e.key.as_str() {
            "fs_read" => out.fs_read = list_of(&e.value, &e.key)?,
            "fs_write" => out.fs_write = list_of(&e.value, &e.key)?,
            "net" => out.net = list_of(&e.value, &e.key)?,
            "env" => out.env = list_of(&e.value, &e.key)?,
            "ffi" => out.ffi = list_of(&e.value, &e.key)?,
            "listen" => out.listen = list_of(&e.value, &e.key)?,
            "db" => out.db = list_of(&e.value, &e.key)?,
            "ai" => out.ai = bool_of(&e.value, &e.key)?,
            "eval" => out.eval = bool_of(&e.value, &e.key)?,
            // `vendor` is accepted by the schema and read by the vendor tool,
            // which does not go through this reader's config.
            _ => {}
        }
    }
    Ok(out)
}

fn find<'a>(entries: &'a [Entry], key: &str) -> Option<&'a Node> {
    entries.iter().find(|e| e.key == key).map(|e| &e.value)
}

fn string_of(entries: &[Entry], keys: &[&str]) -> Result<String, String> {
    for key in keys {
        if let Some(n) = find(entries, key) {
            return match &n.kind {
                Kind::Str(s) => Ok(s.clone()),
                Kind::Int(i) => Ok(i.to_string()),
                _ => Err(format!("`{key}` must be a string")),
            };
        }
    }
    Err(format!("`{}` is required", keys[0]))
}

fn optional_string(entries: &[Entry], key: &str) -> Result<Option<String>, String> {
    match find(entries, key) {
        None => Ok(None),
        Some(n) => match &n.kind {
            Kind::Str(s) => Ok(Some(s.clone())),
            Kind::Null => Ok(None),
            _ => Err(format!("`{key}` must be a string")),
        },
    }
}

fn string_list(entries: &[Entry], key: &str) -> Result<Vec<String>, String> {
    match find(entries, key) {
        None => Ok(Vec::new()),
        Some(n) => list_of(n, key),
    }
}

fn list_of(node: &Node, key: &str) -> Result<Vec<String>, String> {
    match &node.kind {
        Kind::Null => Ok(Vec::new()),
        Kind::Seq(items) => items
            .iter()
            .map(|i| match &i.kind {
                Kind::Str(s) => Ok(s.clone()),
                Kind::Int(n) => Ok(n.to_string()),
                _ => Err(format!("`{key}` must be a list of strings")),
            })
            .collect(),
        _ => Err(format!("`{key}` must be a list of strings")),
    }
}

fn bool_of(node: &Node, key: &str) -> Result<bool, String> {
    match &node.kind {
        Kind::Bool(b) => Ok(*b),
        Kind::Null => Ok(false),
        _ => Err(format!("`{key}` must be `true` or `false`")),
    }
}

fn unknown_key(key: &str, known: &[&str], what: &str) -> String {
    let list = known.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ");
    format!("unknown {what} `{key}`: the ones accepted are {list}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_of(text: &str) -> Result<FrontmatterConfig, String> {
        match read(text)? {
            Frontmatter::Config(c) => Ok(c),
            Frontmatter::NotAProgram => Err("not a program".to_string()),
            Frontmatter::BothVersionKeys => Err("both keys".to_string()),
        }
    }

    #[test]
    fn the_accepted_surface_reads_as_it_did() {
        let c = config_of(
            "midad: \"0.1\"\nmodule: shop\nentry: main.md\npersist: state.json\nstatic: ./public\nimports:\n  - lib/a.md\n  - lib/b.md\ndependencies:\n  acme: \"1.2\"\npermissions:\n  listen: [\"127.0.0.1:8080\"]\n  fs_read: [\"./public/\"]\n  ai: true\n",
        )
        .expect("a full frontmatter reads");
        assert_eq!(c.version, "0.1");
        assert_eq!(c.module, "shop");
        assert_eq!(c.entry.as_deref(), Some("main.md"));
        assert_eq!(c.persist.as_deref(), Some("state.json"));
        assert_eq!(c.static_dir.as_deref(), Some("./public"));
        assert_eq!(c.imports, vec!["lib/a.md".to_string(), "lib/b.md".to_string()]);
        assert_eq!(c.dependencies.get("acme").map(String::as_str), Some("1.2"));
        assert_eq!(c.permissions.listen, vec!["127.0.0.1:8080".to_string()]);
        assert_eq!(c.permissions.fs_read, vec!["./public/".to_string()]);
        assert!(c.permissions.ai);
        assert!(!c.permissions.eval);
    }

    #[test]
    fn mdx_is_still_accepted_and_both_keys_is_its_own_answer() {
        assert_eq!(config_of("mdx: \"0.1\"\nmodule: a\n").expect("mdx").version, "0.1");
        assert!(matches!(read("midad: \"0.1\"\nmdx: \"0.1\"\nmodule: a\n"), Ok(Frontmatter::BothVersionKeys)));
        assert!(matches!(read("title: a\n"), Ok(Frontmatter::NotAProgram)));
    }

    #[test]
    fn a_duplicate_key_names_the_key_and_both_lines() {
        let e = config_of("midad: \"0.1\"\nmodule: a\nmodule: a\n").expect_err("duplicate");
        assert!(e.contains("duplicate key `module`"), "{e}");
        assert!(e.contains("line 2") && e.contains("line 3"), "{e}");
        // Identical values are still a duplicate: the file says the key twice.
        let e = config_of("midad: \"0.1\"\nmodule: a\nmodule: a\n").expect_err("duplicate");
        assert!(e.contains("duplicate key"), "{e}");
        // A repeated key inside a nested map is caught too.
        let e = config_of("midad: \"0.1\"\nmodule: a\npermissions:\n  ai: true\n  ai: true\n").expect_err("nested duplicate");
        assert!(e.contains("duplicate key `ai`"), "{e}");
    }

    #[test]
    fn an_unknown_key_lists_the_ones_accepted() {
        let e = config_of("midad: \"0.1\"\nmodule: a\nmodul: b\n").expect_err("unknown");
        assert!(e.contains("unknown key `modul`"), "{e}");
        assert!(e.contains("`permissions`"), "{e}");
        let e = config_of("midad: \"0.1\"\nmodule: a\npermissions:\n  fs_readd: [\"./\"]\n").expect_err("unknown permission");
        assert!(e.contains("unknown permission `fs_readd`"), "{e}");
        assert!(e.contains("`fs_read`"), "{e}");
    }

    #[test]
    fn a_quoted_scalar_stays_a_string_and_a_plain_one_does_not() {
        let c = config_of("midad: \"0.1\"\nmodule: \"12\"\nentry: \"true\"\n").expect("quoted");
        assert_eq!(c.module, "12");
        assert_eq!(c.entry.as_deref(), Some("true"));
        let e = config_of("midad: \"0.1\"\nmodule: a\npermissions:\n  ai: \"true\"\n").expect_err("a quoted bool is a string");
        assert!(e.contains("must be `true` or `false`"), "{e}");
        let c = config_of("midad: \"0.1\"\nmodule: a\npermissions:\n  ai: true\n").expect("plain bool");
        assert!(c.permissions.ai);
    }

    #[test]
    fn block_scalars_comments_and_lists_of_maps_read() {
        let c = config_of("midad: \"0.1\"\nmodule: a\n# a comment\npersist: |\n  state.json\n").expect("block scalar");
        assert_eq!(c.persist.as_deref(), Some("state.json\n"));
        let e = config_of("midad: \"0.1\"\nmodule: a\nimports:\n  - {a: b}\n").expect_err("a list of maps is not a list of strings");
        assert!(e.contains("must be a list of strings"), "{e}");
    }
}
