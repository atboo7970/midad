//! The `html:NAME` block: Pug-style templating that renders to a string.
//! Everything here is additive - these tests only describe the new block, and
//! the rest of the suite must keep passing untouched.
#![allow(clippy::expect_used)]
use midad_core::analyze;
use midad_core::runtime::Runtime;

fn run(body: &str) -> Result<String, String> {
    let src = format!("---\nmdx: \"0.1\"\nmodule: t\n---\n{body}");
    let (prog, d) = analyze(&src);
    assert!(d.is_empty(), "static errors: {d:?}");
    let prog = prog.ok_or("no program")?;
    let mut rt = Runtime::new(&prog).map_err(|e| e.message)?;
    rt.capture = Some(String::new());
    rt.fuel = 1_000_000;
    rt.run_main().map_err(|e| e.message)?;
    Ok(rt.capture.unwrap_or_default())
}

fn codes(body: &str) -> Vec<&'static str> {
    let src = format!("---\nmdx: \"0.1\"\nmodule: t\n---\n{body}");
    let (_, d) = analyze(&src);
    d.iter().map(|d| d.code).collect()
}

#[test]
fn renders_nesting_ids_classes_attributes() {
    let out = run(
        r#"```html:t
doctype html
div#a.b.c
  p Hello {{ who }}
  br
  input(type="text", value="{{ who }}", disabled)
  | plain & <text>
```

```exec
let who = "wor<d>";
print(html("t"));
```
"#,
    );
    assert_eq!(
        out,
        Ok(concat!(
            "<!doctype html><div id=\"a\" class=\"b c\"><p>Hello wor&lt;d&gt;</p><br>",
            "<input type=\"text\" value=\"wor&lt;d&gt;\" disabled>plain &amp; &lt;text&gt;</div>\n"
        )
        .to_string())
    );
}

#[test]
fn escapes_values_and_literal_text_by_default() {
    let out = run(
        r#"```html:t
p {{ v }}
```

```exec
let v = "<em>x</em>";
print(html("t"));
```
"#,
    );
    assert_eq!(out, Ok("<p>&lt;em&gt;x&lt;/em&gt;</p>\n".to_string()));
}

#[test]
fn raw_interpolation_inserts_markup() {
    let out = run(
        r#"```html:t
ul
  | {{! rows }}
```

```exec
let rows = "<li>a</li><li>b</li>";
print(html("t"));
```
"#,
    );
    assert_eq!(out, Ok("<ul><li>a</li><li>b</li></ul>\n".to_string()));
}

#[test]
fn a_template_can_be_rendered_in_a_loop() {
    let out = run(
        r#"```html:row
li.item {{ n }}
```

```exec
let rows = "";
let i = 0;
while (i < 2) {
  let n = str(i);
  rows = rows + html("row");
  i = i + 1;
}
print(rows);
```
"#,
    );
    assert_eq!(out, Ok("<li class=\"item\">0</li><li class=\"item\">1</li>\n".to_string()));
}

#[test]
fn template_expressions_are_checked_in_the_calling_scope() {
    // `missing` is never defined, and the diagnostic points inside the block.
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```html:t\np {{ missing }}\n```\n```exec\nprint(html(\"t\"));\n```\n";
    let (_, d) = analyze(src);
    assert_eq!(d.first().map(|d| d.code), Some("E0241"));
    assert!(d[0].message.contains("missing"), "{}", d[0].message);
}

#[test]
fn unknown_template_name_is_an_error() {
    let c = codes("```exec\nprint(html(\"nope\"));\n```\n");
    assert_eq!(c, vec!["E0254"]);
}

#[test]
fn template_syntax_errors_are_reported_at_parse_time() {
    // The first diagnostic is the template error; a file with nothing to run
    // also reports E0222 (no entry point), which is not what this test is about.
    for (body, want) in [
        // unclosed interpolation
        ("```html:t\np {{ v\n```\n", "E0253"),
        // unclosed attribute list
        ("```html:t\na(href=\"/x\"\n```\n", "E0253"),
        // empty interpolation
        ("```html:t\np {{ }}\n```\n", "E0253"),
        // a void element cannot have children
        ("```html:t\nbr\n  span x\n```\n", "E0253"),
        // a line indented less than the one before it
        ("```html:t\n  div\np\n```\n", "E0253"),
        // duplicate template name
        ("```html:t\np a\n```\n```html:t\np b\n```\n", "E0252"),
    ] {
        assert_eq!(codes(body).first().copied(), Some(want), "for {body:?}");
    }
}

#[test]
fn an_unnamed_html_fence_stays_documentation() {
    // ````html` without a name is an ordinary code block, as before: a
    // markdown file that documents HTML must not become a program.
    let src = "---\nmdx: \"0.1\"\nmodule: t\n---\n```html\n<p>example</p>\n```\n```exec\nprint(\"ok\");\n```\n";
    let (prog, d) = analyze(src);
    assert!(d.is_empty(), "{d:?}");
    let prog = prog.expect("program");
    assert!(prog.html.is_empty());
}
