#![allow(clippy::expect_used)]
//! The template plan is one instruction list that the interpreter runs and the
//! native backends will emit, so its shape is a contract: every jump lands on an
//! instruction, a loop's back edge returns inside its own body, and the
//! expressions come out in the order the instructions use them.
use midad_core::analyze;
use midad_core::html::{program, Op};

const HEAD: &str = "---\nmidad: \"0.1\"\nmodule: t\n---\n";

fn ops_of(body: &str) -> (Vec<Op<'static>>, usize) {
    let src: &'static str = Box::leak(format!("{HEAD}{body}").into_boxed_str());
    let (prog, d) = analyze(src);
    assert!(d.is_empty(), "{d:?}");
    let prog = Box::leak(Box::new(prog.expect("program")));
    let (ops, sites) = program(&prog.html[0].nodes);
    let sites = sites.len();
    (ops, sites)
}

/// Every target in the list has to be an index into the list (or one past the
/// end, which is how a body that ends the template is patched).
fn targets_are_in_range(ops: &[Op<'_>]) {
    for op in ops {
        let target = match op {
            Op::Jump(t) => Some(*t),
            Op::JumpIfFalse { target, .. } => Some(*target),
            Op::Iter { end, .. } => Some(*end),
            Op::Next { start, .. } => Some(*start),
            _ => None,
        };
        if let Some(t) = target {
            assert!(t <= ops.len(), "a jump target past the end of the list: {t} > {}", ops.len());
        }
    }
}

#[test]
fn a_branching_template_has_jumps_that_land_in_the_list() {
    let (ops, _) = ops_of("```html:card\nif show\n  p yes\nelse\n  p no\n```\n\n```exec\nprint(\"x\");\n```\n");
    targets_are_in_range(&ops);
    assert!(ops.iter().any(|o| matches!(o, Op::JumpIfFalse { .. })));
    assert!(ops.iter().any(|o| matches!(o, Op::Jump(_))));
}

#[test]
fn a_loop_pairs_its_start_and_its_back_edge() {
    let (ops, _) = ops_of("```html:list\nfor x in items\n  p {{ x }}\n```\n\n```exec\nprint(\"x\");\n```\n");
    targets_are_in_range(&ops);
    let start = ops.iter().position(|o| matches!(o, Op::Iter { .. })).expect("an Iter");
    let next = ops.iter().position(|o| matches!(o, Op::Next { .. })).expect("a Next");
    assert!(start < next, "the back edge follows the body");
    match (&ops[start], &ops[next]) {
        (Op::Iter { end, var, .. }, Op::Next { var: v2, start: back }) => {
            assert_eq!(var, v2, "the loop variable names the same loop");
            assert_eq!(*back, start + 1, "the back edge returns to the first body op");
            assert_eq!(*end, next + 1, "an empty list skips the body and the back edge");
        }
        _ => panic!("unexpected ops"),
    }
}

#[test]
fn nested_control_flow_keeps_every_target_inside_the_list() {
    let (ops, _) = ops_of(
        "```html:page\nul\n  for x in items\n    li\n      if x > 1\n        b {{ x }}\n      else\n        i {{ x }}\n```\n\n```exec\nprint(\"x\");\n```\n",
    );
    targets_are_in_range(&ops);
}

#[test]
fn the_expressions_come_out_in_the_order_the_instructions_use_them() {
    // `items` first (the loop), then the hole inside the body, then `total`.
    let (ops, sites) = ops_of("```html:list\nfor x in items\n  p {{ x }}\np {{ total }}\n```\n\n```exec\nprint(\"x\");\n```\n");
    let used: Vec<usize> = ops
        .iter()
        .filter_map(|o| match o {
            Op::Hole { site } => Some(*site),
            Op::JumpIfFalse { site, .. } => Some(*site),
            Op::Iter { site, .. } => Some(*site),
            _ => None,
        })
        .collect();
    assert_eq!(used, vec![0, 1, 2], "three expressions, in order");
    assert_eq!(sites, 3);
}

#[test]
fn a_template_without_control_flow_still_has_a_flat_plan() {
    let body = "```html:card\ndiv.card\n  p {{ title }}\n```\n\n```exec\nprint(\"x\");\n```\n";
    let src: &'static str = Box::leak(format!("{HEAD}{body}").into_boxed_str());
    let (prog, d) = analyze(src);
    assert!(d.is_empty(), "{d:?}");
    let prog = Box::leak(Box::new(prog.expect("program")));
    assert!(midad_core::html::plan(&prog.html[0].nodes).is_ok(), "no control flow, so a flat plan exists");
}
