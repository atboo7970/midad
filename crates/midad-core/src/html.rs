//! `html:NAME` templates: Pug-style indentation templating that renders to a
//! string.
//!
//! Everything about the template language lives in this module. The rest of the
//! compiler only registers it: the parser hands the block's raw lines here
//! (`compile`), the checker type-checks the interpolations (`holes`), and the
//! interpreter walks the compiled nodes (`render`). No existing syntax,
//! checking rule or runtime behaviour changes because this module exists.
//!
//! ```html:page
//! doctype html
//! html
//!   body
//!     h1#title.big Hello {{ name }}
//!     a(href="/item/{{ id }}") open
//!     | total: {{ total }}
//! ```
//!
//! Nesting comes from indentation. A line with text after the tag is a leaf.
//! `| text` is literal text at the current level, `// note` is dropped, and
//! `{{ expr }}` inserts an escaped value while `{{! expr }}` inserts it raw.

use crate::ast::Expr;
use crate::expr::parse_expr;
use crate::runtime::Value;

/// Elements that never take a closing tag.
const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr",
];

/// Escape a value for HTML text and attribute positions. Interpolated values
/// and literal template text both go through this; `{{! expr }}` is the only
/// way to insert something unescaped.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq)]
pub enum Piece<'a> {
    Lit(&'a str),
    /// `{{ expr }}` when `raw` is false, `{{! expr }}` when it is true.
    Hole { expr: Expr<'a>, raw: bool },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Attr<'a> {
    pub name: &'a str,
    /// `None` for a bare boolean attribute such as `disabled`.
    pub value: Option<Vec<Piece<'a>>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node<'a> {
    Doctype,
    Text(Vec<Piece<'a>>),
    /// `if <cond>` with its children indented under it, and an optional
    /// sibling `else` at the same indentation.
    If {
        cond: Expr<'a>,
        then: Vec<Node<'a>>,
        els: Vec<Node<'a>>,
    },
    /// `for name in list` with its children indented under it. The expression
    /// must be a list, and `name` is bound to one element per iteration for the
    /// body only, so a hole inside the body reads the element, not a global.
    For {
        var: &'a str,
        iter: Expr<'a>,
        body: Vec<Node<'a>>,
    },
    Element {
        tag: &'a str,
        id: Option<&'a str>,
        classes: Vec<&'a str>,
        attrs: Vec<Attr<'a>>,
        children: Vec<Node<'a>>,
    },
}

/// One source line: text with its indentation removed, its indentation width,
/// and the byte offset of the text in the file (for diagnostics).
pub type Line<'a> = (&'a str, usize, usize);

/// Compile the raw lines of an `html:NAME` block into nodes. Every syntax
/// error is reported here, at parse time, not at render time.
pub fn compile<'a>(lines: &[Line<'a>]) -> Result<Vec<Node<'a>>, String> {
    let mut i = 0;
    let nodes = block(lines, &mut i, 0)?;
    if i < lines.len() {
        let (text, _, _) = lines[i];
        return Err(format!("`{text}` is indented less than the line before it"));
    }
    Ok(nodes)
}

fn block<'a>(lines: &[Line<'a>], i: &mut usize, min_indent: usize) -> Result<Vec<Node<'a>>, String> {
    let mut out: Vec<Node<'a>> = Vec::new();
    // Every line in one block sits at the same indentation; anything else is a
    // mistake worth reporting, not something to guess at.
    let mut level: Option<usize> = None;
    while *i < lines.len() {
        let (text, indent, off) = lines[*i];
        if indent < min_indent {
            break;
        }
        match level {
            None => level = Some(indent),
            Some(l) if l != indent => {
                return Err(format!("`{}` is indented {indent}, but the lines around it are indented {l}", text.trim()));
            }
            Some(_) => {}
        }
        *i += 1;
        let line = text.trim();
        if line.starts_with("//") {
            continue;
        }
        if line == "doctype html" || line == "doctype" {
            out.push(Node::Doctype);
            continue;
        }
        if let Some(rest) = line.strip_prefix("| ") {
            out.push(Node::Text(pieces(rest, off)?));
            continue;
        }
        if let Some(rest) = line.strip_prefix("if ") {
            let cond_text = rest.trim();
            if cond_text.is_empty() {
                return Err("`if` in a template needs a condition: `if cond`".to_string());
            }
            let skip = 3 + (rest.len() - rest.trim_start().len());
            let cond = parse_expr(cond_text, off + skip)
                .map_err(|d| format!("in `if {cond_text}`: {}", d.message))?;
            let then = block(lines, i, indent + 1)?;
            let mut els = Vec::new();
            if let Some((t2, ind2, _)) = lines.get(*i) {
                if *ind2 == indent && t2.trim() == "else" {
                    *i += 1;
                    els = block(lines, i, indent + 1)?;
                }
            }
            out.push(Node::If { cond, then, els });
            continue;
        }
        if let Some(after_for) = line.strip_prefix("for ") {
            let Some(p) = after_for.find(" in ") else {
                return Err(format!("`{line}` needs `for name in list`"));
            };
            let var = after_for[..p].trim();
            if var.is_empty()
                || var.as_bytes().iter().any(|&b| !is_name_byte(b))
                || var.as_bytes()[0].is_ascii_digit()
            {
                return Err(format!("`{var}` is not a name a template `for` can bind"));
            }
            let after_in = &after_for[p + 4..];
            let lead = after_in.len() - after_in.trim_start().len();
            let iter_text = after_in.trim();
            if iter_text.is_empty() {
                return Err("`for name in list` needs a list after `in`".to_string());
            }
            let iter_off = off + 4 + p + 4 + lead;
            let iter = parse_expr(iter_text, iter_off)
                .map_err(|d| format!("in `for {var} in {iter_text}`: {}", d.message))?;
            let body = block(lines, i, indent + 1)?;
            if body.is_empty() {
                return Err(format!("`for {var} in {iter_text}` has no body: indent its children under it"));
            }
            out.push(Node::For { var, iter, body });
            continue;
        }
        let el = parse_element(line, off)?;
        let children = block(lines, i, indent + 1)?;
        if !children.is_empty() && VOID.contains(&el.tag) {
            return Err(format!("`{}` cannot have children", el.tag));
        }
        let mut kids = Vec::new();
        if let Some(t) = el.text {
            kids.push(Node::Text(t));
        }
        kids.extend(children);
        out.push(Node::Element { tag: el.tag, id: el.id, classes: el.classes, attrs: el.attrs, children: kids });
    }
    Ok(out)
}

struct El<'a> {
    tag: &'a str,
    id: Option<&'a str>,
    classes: Vec<&'a str>,
    attrs: Vec<Attr<'a>>,
    text: Option<Vec<Piece<'a>>>,
}

fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-' || b == b'_'
}

fn parse_element<'a>(line: &'a str, off: usize) -> Result<El<'a>, String> {
    let b = line.as_bytes();
    if b.is_empty() || !b[0].is_ascii_alphabetic() {
        return Err(format!("`{line}` does not start with an element name (use `| text` for bare text)"));
    }
    let mut i = 0;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-') {
        i += 1;
    }
    let tag = &line[..i];
    let mut id = None;
    let mut classes = Vec::new();
    while matches!(b.get(i).copied(), Some(b'.') | Some(b'#')) {
        let dot = b[i] == b'.';
        let start = i + 1;
        let mut j = start;
        while j < b.len() && is_name_byte(b[j]) {
            j += 1;
        }
        if j == start {
            return Err(format!("empty {} name in `{line}`", if dot { "class" } else { "id" }));
        }
        if dot {
            classes.push(&line[start..j]);
        } else if id.is_some() {
            return Err(format!("two ids on one element in `{line}`"));
        } else {
            id = Some(&line[start..j]);
        }
        i = j;
    }
    let (attrs, rest) = parse_attrs(&line[i..], off + i)?;
    let text = if rest.trim().is_empty() {
        None
    } else {
        let lead = rest.len() - rest.trim_start().len();
        Some(pieces(rest.trim_start(), off + i + lead)?)
    };
    Ok(El { tag, id, classes, attrs, text })
}

/// Read an optional `(key="value" flag)` list; returns the attributes and what
/// follows the closing paren.
fn parse_attrs<'a>(rest: &'a str, off: usize) -> Result<(Vec<Attr<'a>>, &'a str), String> {
    if !rest.starts_with('(') {
        return Ok((Vec::new(), rest));
    }
    let b = rest.as_bytes();
    let mut quote: Option<u8> = None;
    let mut close = None;
    for (i, &c) in b.iter().enumerate().skip(1) {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == b'"' || c == b'\'' => quote = Some(c),
            None if c == b')' => {
                close = Some(i);
                break;
            }
            None => {}
        }
    }
    let Some(end) = close else {
        return Err("unclosed `(` in an attribute list".to_string());
    };
    let inner = &rest[1..end];
    let mut attrs = Vec::new();
    let ib = inner.as_bytes();
    let mut i = 0;
    while i < ib.len() {
        // commas are optional separators, as in Pug: `a(href="/x", id="y")`
        while i < ib.len() && (ib[i].is_ascii_whitespace() || ib[i] == b',') {
            i += 1;
        }
        if i >= ib.len() {
            break;
        }
        let ks = i;
        while i < ib.len() && ib[i] != b'=' && !ib[i].is_ascii_whitespace() {
            i += 1;
        }
        let name = &inner[ks..i];
        if name.is_empty() {
            return Err("empty attribute name".to_string());
        }
        if i < ib.len() && ib[i] == b'=' {
            i += 1;
            if i < ib.len() && (ib[i] == b'"' || ib[i] == b'\'') {
                let q = ib[i];
                i += 1;
                let vs = i;
                while i < ib.len() && ib[i] != q {
                    i += 1;
                }
                if i >= ib.len() {
                    return Err(format!("unclosed quote in the value of `{name}`"));
                }
                let value = &inner[vs..i];
                i += 1;
                attrs.push(Attr { name, value: Some(pieces(value, off + 1 + vs)?) });
            } else {
                let vs = i;
                while i < ib.len() && !ib[i].is_ascii_whitespace() {
                    i += 1;
                }
                let value = &inner[vs..i];
                attrs.push(Attr { name, value: Some(pieces(value, off + 1 + vs)?) });
            }
        } else {
            attrs.push(Attr { name, value: None });
        }
    }
    Ok((attrs, &rest[end + 1..]))
}

/// Split literal text into pieces at `{{ ... }}` / `{{! ... }}`.
fn pieces<'a>(text: &'a str, off: usize) -> Result<Vec<Piece<'a>>, String> {
    let mut out = Vec::new();
    let mut rest = text;
    let mut base = off;
    while let Some(p) = rest.find("{{") {
        if p > 0 {
            out.push(Piece::Lit(&rest[..p]));
        }
        let after = &rest[p + 2..];
        let Some(q) = after.find("}}") else {
            return Err("unclosed `{{` in a template: write `{{ expr }}` or `{{! expr }}`".to_string());
        };
        let mut inner = &after[..q];
        let mut raw = false;
        if let Some(r) = inner.strip_prefix('!') {
            raw = true;
            inner = r;
        }
        let skipped = after[..q].len() - inner.len() + (inner.len() - inner.trim_start().len());
        let inner = inner.trim();
        if inner.is_empty() {
            return Err("empty `{{ }}` interpolation".to_string());
        }
        let expr = parse_expr(inner, base + p + 2 + skipped)
            .map_err(|d| format!("in `{{{{ {inner} }}}}`: {}", d.message))?;
        out.push(Piece::Hole { expr, raw });
        rest = &after[q + 2..];
        base += p + 2 + q + 2;
    }
    if !rest.is_empty() {
        out.push(Piece::Lit(rest));
    }
    Ok(out)
}

/// One piece of a compiled template, in output order: literal text that is
/// already escaped, or a place where a value goes (`raw` for `{{! expr }}`).
///
/// Backends that do not run the interpreter (the Cranelift and C backends)
/// render a template by concatenating these, so the same template produces the
/// same bytes on every path.
#[derive(Debug, Clone, PartialEq)]
pub enum Seg {
    Lit(String),
    Hole { raw: bool },
}

/// Render a template with a closure that supplies hole values.
///
/// The closure returns the value itself, not its text: a condition needs a value
/// to branch on, and formatting it first would throw the type away. It also gets
/// the hole's `raw` flag and the names an enclosing template `for` binds, which
/// the caller evaluates in its own scope, so the template language never needs a
/// second evaluator.
pub fn render<'a, 'b, F>(nodes: &'b [Node<'a>], eval: &mut F) -> Result<String, String>
where
    F: FnMut(&'b Expr<'a>, bool, &[(&'a str, Value)]) -> Result<Value, String>,
{
    let mut out = String::new();
    for n in nodes {
        render_node(n, eval, &[], &mut out)?;
    }
    Ok(out)
}

/// One expression a template evaluates, with the names an enclosing template
/// `for` binds for it, outermost first.
#[derive(Debug, Clone, PartialEq)]
pub struct Site<'a, 'b> {
    pub expr: &'b Expr<'a>,
    pub raw: bool,
    pub binds: Vec<&'a str>,
}

/// Every expression a template evaluates, in the order `render` reaches them,
/// with whether it inserts its value unescaped and which `for` names are bound
/// for it. The checker type-checks these in the scope where `html("...")` is
/// called; the backends render them.
pub fn sites<'a, 'b>(nodes: &'b [Node<'a>]) -> Vec<Site<'a, 'b>> {
    let mut found = Vec::new();
    walk(nodes, &mut Vec::new(), &mut found);
    found
}

/// The same list without the bindings: what the native backends need, since a
/// template with a `for` is refused there until the plan can loop.
pub fn holes<'a, 'b>(nodes: &'b [Node<'a>]) -> Vec<(&'b Expr<'a>, bool)> {
    sites(nodes).into_iter().map(|s| (s.expr, s.raw)).collect()
}

/// Visit every expression in a template, both sides of every `if` and the body
/// of every `for`. A structural walk rather than a render: rendering takes one
/// branch, and the checker has to see the holes in the branch that was not
/// taken.
fn walk<'a, 'b>(nodes: &'b [Node<'a>], binds: &mut Vec<&'a str>, out: &mut Vec<Site<'a, 'b>>) {
    for n in nodes {
        match n {
            Node::Doctype => {}
            Node::Text(ps) => walk_pieces(ps, binds, out),
            Node::Element { attrs, children, .. } => {
                for a in attrs {
                    if let Some(v) = &a.value {
                        walk_pieces(v, binds, out);
                    }
                }
                walk(children, binds, out);
            }
            Node::If { cond, then, els } => {
                out.push(Site { expr: cond, raw: false, binds: binds.clone() });
                walk(then, binds, out);
                walk(els, binds, out);
            }
            Node::For { var, iter, body } => {
                out.push(Site { expr: iter, raw: false, binds: binds.clone() });
                binds.push(var);
                walk(body, binds, out);
                binds.pop();
            }
        }
    }
}

fn walk_pieces<'a, 'b>(ps: &'b [Piece<'a>], binds: &[&'a str], out: &mut Vec<Site<'a, 'b>>) {
    for p in ps {
        if let Piece::Hole { expr, raw } = p {
            out.push(Site { expr, raw: *raw, binds: binds.to_vec() });
        }
    }
}

/// Compile a template to a flat plan of literal text and hole positions.
///
/// The literal text comes out of `render` itself, so it carries exactly
/// the escaping the interpreter applies. Holes are marked with a control
/// character that `escape` never produces; a template whose own text contains
/// that character is rejected rather than mis-split.
pub fn plan<'a, 'b>(nodes: &'b [Node<'a>]) -> Result<Vec<Seg>, String> {
    const MARK: char = '\u{1}';
    if has_control_flow(nodes) {
        return Err(
            "a template with `if` or `for` is rendered by the interpreter only for now: the native \n         backends cannot emit the branch or the loop yet".to_string(),
        );
    }
    let mut raw_flags = Vec::new();
    let text = render(nodes, &mut |_e, raw, _binds| {
        raw_flags.push(raw);
        Ok(Value::Str(format!("{MARK}{}{MARK}", raw_flags.len() - 1)))
    })?;
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find(MARK) {
        let (lit, after) = rest.split_at(i);
        if !lit.is_empty() {
            out.push(Seg::Lit(lit.to_string()));
        }
        let after = &after[MARK.len_utf8()..];
        let Some(j) = after.find(MARK) else {
            return Err("template contains the reserved control character".into());
        };
        let idx: usize = after[..j]
            .parse()
            .map_err(|_| "template contains the reserved control character".to_string())?;
        let raw = *raw_flags.get(idx).ok_or("template plan: hole index out of range")?;
        out.push(Seg::Hole { raw });
        rest = &after[j + MARK.len_utf8()..];
    }
    if !rest.is_empty() {
        out.push(Seg::Lit(rest.to_string()));
    }
    Ok(out)
}

/// Does this template branch or loop? The plan is a flat sequence of text and
/// hole positions, so it cannot express either until it becomes an instruction
/// list; refusing here keeps the native backends honest instead of rendering
/// something the interpreter would not.
fn has_control_flow(nodes: &[Node<'_>]) -> bool {
    nodes.iter().any(|n| match n {
        Node::If { .. } | Node::For { .. } => true,
        Node::Element { children, .. } => has_control_flow(children),
        _ => false,
    })
}

fn render_node<'a, 'b, F>(
    n: &'b Node<'a>,
    eval: &mut F,
    binds: &[(&'a str, Value)],
    out: &mut String,
) -> Result<(), String>
where
    F: FnMut(&'b Expr<'a>, bool, &[(&'a str, Value)]) -> Result<Value, String>,
{
    match n {
        Node::Doctype => out.push_str("<!doctype html>"),
        Node::If { cond, then, els } => {
            let v = eval(cond, false, binds)?;
            let Value::Bool(b) = v else {
                return Err(
                    "a template `if` condition must be a boolean: `if x > 1`, not `if x`".to_string(),
                );
            };
            for c in if b { then } else { els } {
                render_node(c, eval, binds, out)?;
            }
        }
        Node::For { var, iter, body } => {
            let v = eval(iter, false, binds)?;
            let Value::List(items) = v else {
                return Err(format!(
                    "a template `for` needs a list: `for {var} in items`, got {}",
                    v.type_name()
                ));
            };
            // One binding per iteration, in a scope of its own: the body cannot
            // write the loop variable, and a nested `for` shadows cleanly.
            let mut inner: Vec<(&'a str, Value)> = Vec::with_capacity(binds.len() + 1);
            for it in items.iter() {
                inner.clear();
                inner.extend_from_slice(binds);
                inner.push((var, it.clone()));
                for c in body {
                    render_node(c, eval, &inner, out)?;
                }
            }
        }
        Node::Text(ps) => render_pieces(ps, eval, binds, out)?,
        Node::Element { tag, id, classes, attrs, children } => {
            out.push('<');
            out.push_str(tag);
            if let Some(id) = id {
                out.push_str(" id=\"");
                out.push_str(&escape(id));
                out.push('"');
            }
            if !classes.is_empty() {
                out.push_str(" class=\"");
                for (k, c) in classes.iter().enumerate() {
                    if k > 0 {
                        out.push(' ');
                    }
                    out.push_str(&escape(c));
                }
                out.push('"');
            }
            for a in attrs {
                out.push(' ');
                out.push_str(a.name);
                if let Some(v) = &a.value {
                    out.push_str("=\"");
                    render_pieces(v, eval, binds, out)?;
                    out.push('"');
                }
            }
            out.push('>');
            if !VOID.contains(tag) {
                for c in children {
                    render_node(c, eval, binds, out)?;
                }
                out.push_str("</");
                out.push_str(tag);
                out.push('>');
            }
        }
    }
    Ok(())
}

fn render_pieces<'a, 'b, F>(
    ps: &'b [Piece<'a>],
    eval: &mut F,
    binds: &[(&'a str, Value)],
    out: &mut String,
) -> Result<(), String>
where
    F: FnMut(&'b Expr<'a>, bool, &[(&'a str, Value)]) -> Result<Value, String>,
{
    for p in ps {
        match p {
            Piece::Lit(s) => out.push_str(&escape(s)),
            Piece::Hole { expr, raw } => {
                let v = eval(expr, *raw, binds)?.display();
                if *raw {
                    out.push_str(&v);
                } else {
                    out.push_str(&escape(&v));
                }
            }
        }
    }
    Ok(())
}
