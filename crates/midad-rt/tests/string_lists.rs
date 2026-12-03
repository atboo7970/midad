#![allow(clippy::expect_used)]

use midad_rt::*;

fn text(p: i64) -> String {
    String::from_utf8(unsafe { block_bytes(p) }.to_vec()).expect("utf8")
}

#[test]
fn split_and_join_round_trip() {
    let doc = str_new(b"a,b,,c");
    let comma = str_new(b",");
    let parts = midad_rt_split(doc, comma);
    assert_eq!(midad_rt_list_len(parts), 4);
    assert_eq!(text(midad_rt_list_at(parts, 0)), "a");
    assert_eq!(text(midad_rt_list_at(parts, 1)), "b");
    assert_eq!(text(midad_rt_list_at(parts, 2)), "");
    assert_eq!(text(midad_rt_list_at(parts, 3)), "c");

    let dash = str_new(b"-");
    let joined = midad_rt_join(parts, dash);
    assert_eq!(text(joined), "a-b--c");

    // the list owns its elements, so releasing it releases them
    midad_rt_str_list_decref(parts);
    midad_rt_str_decref(joined);
    midad_rt_str_decref(dash);
    midad_rt_str_decref(doc);
    midad_rt_str_decref(comma);
}

#[test]
fn split_edge_cases() {
    let empty = midad_rt_empty();
    let comma = str_new(b",");
    // no separator in the input: one part, the whole string
    let one = str_new(b"abc");
    let parts = midad_rt_split(one, comma);
    assert_eq!(midad_rt_list_len(parts), 1);
    assert_eq!(text(midad_rt_list_at(parts, 0)), "abc");
    midad_rt_str_list_decref(parts);
    midad_rt_str_decref(one);

    // empty input: one empty part
    let parts = midad_rt_split(empty, comma);
    assert_eq!(midad_rt_list_len(parts), 1);
    assert_eq!(text(midad_rt_list_at(parts, 0)), "");
    midad_rt_str_list_decref(parts);

    // multi-byte separator
    let hay = str_new("one::two::three".as_bytes());
    let sep = str_new(b"::");
    let parts = midad_rt_split(hay, sep);
    assert_eq!(midad_rt_list_len(parts), 3);
    assert_eq!(text(midad_rt_list_at(parts, 2)), "three");
    midad_rt_str_list_decref(parts);
    midad_rt_str_decref(hay);
    midad_rt_str_decref(sep);
    midad_rt_str_decref(comma);
}

#[test]
fn map_keys_are_owned_by_the_list() {
    let m = midad_rt_map_new();
    let k1 = str_new(b"b");
    let k2 = str_new(b"a");
    let old = m;
    let m = midad_rt_map_put(m, k1, 1);
    midad_rt_map_decref(old);
    let old = m;
    let m = midad_rt_map_put(m, k2, 2);
    midad_rt_map_decref(old);

    let keys = midad_rt_map_keys(m);
    assert_eq!(midad_rt_list_len(keys), 2);
    // keys() is sorted by key bytes, like the interpreter's BTreeMap
    assert_eq!(text(midad_rt_list_at(keys, 0)), "a");
    assert_eq!(text(midad_rt_list_at(keys, 1)), "b");

    // the map goes away first: the key strings must survive on the list's refs
    midad_rt_map_decref(m);
    assert_eq!(text(midad_rt_list_at(keys, 0)), "a");
    midad_rt_str_list_decref(keys);
    midad_rt_str_decref(k1);
    midad_rt_str_decref(k2);
}

#[test]
fn join_of_empty_list_is_empty() {
    let empty_list = midad_rt_list_new();
    let sep = str_new(b",");
    let joined = midad_rt_join(empty_list, sep);
    assert_eq!(text(joined), "");
    midad_rt_str_decref(joined);
    midad_rt_str_decref(sep);
    midad_rt_str_list_decref(empty_list);
}
