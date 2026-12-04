#![allow(clippy::expect_used)]
//! `for` inside an `html:NAME` template.
//!
//! Indentation is the nesting, so a loop is a line `for name in list` with its
//! children indented under it. The variable is bound for the body only, one
//! element per iteration, and the iterable has to be a list: a template has no
//! silent iteration over a number or a string.
use midad_core::analyze;
use midad_core::runtime::Runtime;

const HEAD: &str = "---\nmidad: \"0.1\"\nmodule: t\n---\n";

fn run(body: &str) -> Result<String, String> {
    let src = format!("{HEAD}{body}");
    let (prog, d) = analyze(&src);
    assert!(d.is_empty(), "static errors: {d:?}");
    let prog = prog.ok_or("no program")?;
    let mut rt = Runtime::new(&prog).map_err(|e| e.message)?;
    rt.capture = Some(String::new());
    rt.fuel = 1_000_000;
    rt.run_main().map_err(|e| e.message)?;
    Ok(rt.capture.unwrap_or_default())
}

#[test]
fn a_loop_renders_one_item_per_element() {
    let body = "```html:list\nul\n  for x in items\n    li {{ x }}\n```\n\n```exec\nprint(html(\"list\", {\"items\": [\"a\", \"b\"]}));\n```\n";
    assert_eq!(run(body).as_deref(), Ok("<ul><li>a</li><li>b</li></ul>\n"));
}

#[test]
fn an_empty_list_renders_nothing_inside_the_parent() {
    let body = "```html:list\nul\n  for x in items\n    li {{ x }}\n```\n\n```exec\nlet none: list = [];\nprint(html(\"list\", {\"items\": none}));\n```\n";
    assert_eq!(run(body).as_deref(), Ok("<ul></ul>\n"));
}

#[test]
fn a_loop_value_is_escaped_like_any_other_hole() {
    let body = "```html:list\nfor x in items\n  p {{ x }}\n```\n\n```exec\nprint(html(\"list\", {\"items\": [\"<b>\"]}));\nprint(html(\"list\", {\"items\": [\"<b>\"]}) == \"<p>&lt;b&gt;</p>\");\n```\n";
    assert_eq!(run(body).as_deref(), Ok("<p>&lt;b&gt;</p>\ntrue\n"));
}

#[test]
fn a_raw_hole_inside_a_loop_stays_raw() {
    let body = "```html:list\nfor x in items\n  | {{! x }}\n```\n\n```exec\nprint(html(\"list\", {\"items\": [\"<i>\"]}));\n```\n";
    assert_eq!(run(body).as_deref(), Ok("<i>\n"));
}

#[test]
fn a_loop_can_iterate_ints_and_use_them_in_an_expression() {
    let body = "```html:rows\nfor n in nums\n  td {{ n * 2 }}\n```\n\n```exec\nprint(html(\"rows\", {\"nums\": [1, 2, 3]}));\n```\n";
    assert_eq!(run(body).as_deref(), Ok("<td>2</td><td>4</td><td>6</td>\n"));
}

#[test]
fn loops_nest_and_the_inner_variable_shadows_the_outer_one() {
    let body = "```html:grid\nfor x in outer\n  for x in inner\n    i {{ x }}\n```\n\n```exec\nprint(html(\"grid\", {\"outer\": [1, 2], \"inner\": [\"a\"]}));\n```\n";
    assert_eq!(run(body).as_deref(), Ok("<i>a</i><i>a</i>\n"));
}

#[test]
fn an_if_inside_a_loop_branches_per_element() {
    let body = "```html:list\nfor n in nums\n  if n > 1\n    b {{ n }}\n  else\n    i {{ n }}\n```\n\n```exec\nprint(html(\"list\", {\"nums\": [1, 2]}));\n```\n";
    assert_eq!(run(body).as_deref(), Ok("<i>1</i><b>2</b>\n"));
}

#[test]
fn a_loop_variable_is_not_in_scope_after_the_loop() {
    let body = "```html:leak\nfor x in items\n  p {{ x }}\np {{ x }}\n```\n\n```exec\nprint(html(\"leak\", {\"items\": [\"a\"]}));\n```\n";
    let src = format!("{HEAD}{body}");
    let (_p, d) = analyze(&src);
    assert!(d.iter().any(|x| x.code == "E0241"), "the loop variable is scoped to the body: {d:?}");
}

#[test]
fn a_hole_inside_the_body_is_checked() {
    // `nope` is bound by nothing: the checker has to see inside the loop body,
    // not just the expressions it happens to render.
    let body = "```html:leak\nfor x in items\n  p {{ nope }}\n```\n\n```exec\nprint(html(\"leak\", {\"items\": [\"a\"]}));\n```\n";
    let src = format!("{HEAD}{body}");
    let (_p, d) = analyze(&src);
    assert!(d.iter().any(|x| x.code == "E0241"), "{d:?}");
}

#[test]
fn a_non_list_iterable_is_refused_and_names_its_type() {
    let body = "```html:list\nfor x in items\n  p {{ x }}\n```\n\n```exec\nprint(html(\"list\", {\"items\": 7}));\n```\n";
    let err = run(body).expect_err("a number is not a list");
    assert!(err.contains("needs a list"), "{err}");
    assert!(err.contains("int"), "the message names what it got: {err}");
}

#[test]
fn a_loop_without_a_body_is_a_parse_error() {
    let body = "```html:list\nfor x in items\np after\n```\n\n```exec\nprint(html(\"list\", {\"items\": [1]}));\n```\n";
    let src = format!("{HEAD}{body}");
    let (_p, d) = analyze(&src);
    assert!(d.iter().any(|x| x.code == "E0253" && x.message.contains("no body")), "{d:?}");
}

#[test]
fn a_loop_needs_the_in_keyword() {
    let body = "```html:list\nfor x items\n  p {{ x }}\n```\n\n```exec\nprint(\"x\");\n```\n";
    let src = format!("{HEAD}{body}");
    let (_p, d) = analyze(&src);
    assert!(d.iter().any(|x| x.code == "E0253" && x.message.contains("for name in list")), "{d:?}");
}

#[test]
fn a_template_that_loops_is_refused_by_the_native_plan() {
    let body = "```html:list\nfor x in items\n  p {{ x }}\n```\n\n```exec\nprint(html(\"list\", {\"items\": [1]}));\n```\n";
    let src = format!("{HEAD}{body}");
    let (prog, d) = analyze(&src);
    assert!(d.is_empty(), "{d:?}");
    let prog = prog.expect("program");
    let plan = midad_core::html::plan(&prog.html[0].nodes);
    assert!(plan.is_err(), "the flat plan cannot express a loop");
}

#[test]
fn sites_reports_the_bindings_each_expression_sees() {
    let body = "```html:list\nfor x in items\n  p {{ x }}\np {{ total }}\n```\n\n```exec\nprint(\"x\");\n```\n";
    let src = format!("{HEAD}{body}");
    let (prog, d) = analyze(&src);
    assert!(d.is_empty(), "{d:?}");
    let prog = prog.expect("program");
    let sites = midad_core::html::sites(&prog.html[0].nodes);
    let names: Vec<(Vec<&str>, bool)> = sites.iter().map(|s| (s.binds.clone(), s.raw)).collect();
    assert_eq!(names.len(), 3, "items, the loop hole, then total: {names:?}");
    assert_eq!(names[0].0, Vec::<&str>::new());
    assert_eq!(names[1].0, vec!["x"]);
    assert_eq!(names[2].0, Vec::<&str>::new());
}
