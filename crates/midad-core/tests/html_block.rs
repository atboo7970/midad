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

#[test]
fn a_template_takes_arguments_as_a_map_of_holes() {
    // `html("page", {"notes": xs})` binds `notes` for the holes, so a template
    // can be a reusable view instead of reading whatever the caller happens to
    // have in scope.
    let out = run(
        r#"```html:page
p {{ greet(name) }} - {{ n }}
```

```fn
function greet(n: string): string {
  return "hi " + n;
}
```

```exec
let xs = [1, 2, 3];
print(html("page", {"name": "world", "n": len(xs)}));
print("|");
print(html("page", {"name": "again", "n": 0}));
```
"#,
    )
    .expect("runs");
    assert_eq!(out, "<p>hi world - 3</p>\n|\n<p>hi again - 0</p>\n");
}

#[test]
fn a_bound_hole_shadows_the_callers_variable_and_does_not_leak_out() {
    let out = run(
        r#"```html:t
p {{ x }}
```

```exec
let x = "outer";
print(html("t", {"x": "inner"}));
print(x);
```
"#,
    )
    .expect("runs");
    assert_eq!(out, "<p>inner</p>\nouter\n");
}

#[test]
fn a_hole_outside_the_map_is_a_static_error() {
    // The map is checked, so a misspelled hole is caught before the program
    // runs instead of rendering "undefined" at request time.
    let c = codes(
        "```exec\nprint(html(\"page\", {\"name\": \"x\"}));\n```\n```html:page\np {{ other }}\n```\n",
    );
    assert_eq!(c, vec!["E0241"]);
}

#[test]
fn the_second_argument_to_html_must_be_a_map() {
    let c = codes("```exec\nprint(html(\"page\", 5));\n```\n```html:page\np hi\n```\n");
    assert_eq!(c, vec!["E0230"]);
}

#[test]
fn html_takes_at_most_a_name_and_a_map() {
    let c = codes("```exec\nprint(html(\"page\", {}, 1));\n```\n```html:page\np hi\n```\n");
    assert_eq!(c, vec!["E0243"]);
}

#[test]
fn a_map_held_in_a_variable_is_accepted_even_though_its_names_are_unknown() {
    // The names are only known when the map is a literal. Refusing a variable
    // would punish the ordinary case of building the map first.
    let out = run(
        r#"```html:t
p {{ who }}
```

```exec
let m = {"who": "you"};
print(html("t", m));
```
"#,
    )
    .expect("runs");
    assert_eq!(out, "<p>you</p>\n");
}
