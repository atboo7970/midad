#![allow(clippy::expect_used)]

use mdx_rt::*;

fn text(p: i64) -> String {
    String::from_utf8(unsafe { block_bytes(p) }.to_vec()).expect("utf8")
}

#[test]
fn split_and_join_round_trip() {
    let doc = str_new(b"a,b,,c");
    let comma = str_new(b",");
    let parts = mdx_rt_split(doc, comma);
    assert_eq!(mdx_rt_list_len(parts), 4);
    assert_eq!(text(mdx_rt_list_at(parts, 0)), "a");
    assert_eq!(text(mdx_rt_list_at(parts, 1)), "b");
    assert_eq!(text(mdx_rt_list_at(parts, 2)), "");
    assert_eq!(text(mdx_rt_list_at(parts, 3)), "c");

    let dash = str_new(b"-");
    let joined = mdx_rt_join(parts, dash);
    assert_eq!(text(joined), "a-b--c");

    // the list owns its elements, so releasing it releases them
    mdx_rt_str_list_decref(parts);
    mdx_rt_str_decref(joined);
    mdx_rt_str_decref(dash);
    mdx_rt_str_decref(doc);
    mdx_rt_str_decref(comma);
}

#[test]
fn split_edge_cases() {
    let empty = mdx_rt_empty();
    let comma = str_new(b",");
    // no separator in the input: one part, the whole string
    let one = str_new(b"abc");
    let parts = mdx_rt_split(one, comma);
    assert_eq!(mdx_rt_list_len(parts), 1);
    assert_eq!(text(mdx_rt_list_at(parts, 0)), "abc");
    mdx_rt_str_list_decref(parts);
    mdx_rt_str_decref(one);

    // empty input: one empty part
    let parts = mdx_rt_split(empty, comma);
    assert_eq!(mdx_rt_list_len(parts), 1);
    assert_eq!(text(mdx_rt_list_at(parts, 0)), "");
    mdx_rt_str_list_decref(parts);

    // multi-byte separator
    let hay = str_new("one::two::three".as_bytes());
    let sep = str_new(b"::");
    let parts = mdx_rt_split(hay, sep);
    assert_eq!(mdx_rt_list_len(parts), 3);
    assert_eq!(text(mdx_rt_list_at(parts, 2)), "three");
    mdx_rt_str_list_decref(parts);
    mdx_rt_str_decref(hay);
    mdx_rt_str_decref(sep);
    mdx_rt_str_decref(comma);
}

#[test]
fn map_keys_are_owned_by_the_list() {
    let m = mdx_rt_map_new();
    let k1 = str_new(b"b");
    let k2 = str_new(b"a");
    let old = m;
    let m = mdx_rt_map_put(m, k1, 1);
    mdx_rt_map_decref(old);
    let old = m;
    let m = mdx_rt_map_put(m, k2, 2);
    mdx_rt_map_decref(old);

    let keys = mdx_rt_map_keys(m);
    assert_eq!(mdx_rt_list_len(keys), 2);
    // keys() is sorted by key bytes, like the interpreter's BTreeMap
    assert_eq!(text(mdx_rt_list_at(keys, 0)), "a");
    assert_eq!(text(mdx_rt_list_at(keys, 1)), "b");

    // the map goes away first: the key strings must survive on the list's refs
    mdx_rt_map_decref(m);
    assert_eq!(text(mdx_rt_list_at(keys, 0)), "a");
    mdx_rt_str_list_decref(keys);
    mdx_rt_str_decref(k1);
    mdx_rt_str_decref(k2);
}

#[test]
fn join_of_empty_list_is_empty() {
    let empty_list = mdx_rt_list_new();
    let sep = str_new(b",");
    let joined = mdx_rt_join(empty_list, sep);
    assert_eq!(text(joined), "");
    mdx_rt_str_decref(joined);
    mdx_rt_str_decref(sep);
    mdx_rt_str_list_decref(empty_list);
}
