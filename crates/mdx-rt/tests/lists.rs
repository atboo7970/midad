#[test]
fn rt_list_basics() {
    let mut l = mdx_rt::mdx_rt_list_new();
    // push borrows its input and returns an owned list, so each step has to
    // release the reference it was given
    let old = l;
    l = mdx_rt::mdx_rt_list_push(l, 10);
    mdx_rt::mdx_rt_str_decref(old);
    let old = l;
    l = mdx_rt::mdx_rt_list_push(l, 20);
    mdx_rt::mdx_rt_str_decref(old);
    assert_eq!(mdx_rt::mdx_rt_list_len(l), 2);
    assert_eq!(mdx_rt::mdx_rt_list_at(l, 0), 10);
    assert_eq!(mdx_rt::mdx_rt_list_at(l, 1), 20);
    let l2 = mdx_rt::mdx_rt_list_set(l, 0, 99);
    mdx_rt::mdx_rt_str_decref(l2);
    mdx_rt::mdx_rt_str_decref(l);
}

#[test]
fn rt_map_basics() {
    let k1 = mdx_rt::str_new(b"a");
    let k2 = mdx_rt::str_new(b"b");
    let mut m = mdx_rt::mdx_rt_map_new();
    let old = m;
    m = mdx_rt::mdx_rt_map_put(m, k1, 7);
    mdx_rt::mdx_rt_map_decref(old);
    let old = m;
    m = mdx_rt::mdx_rt_map_put(m, k2, 8);
    mdx_rt::mdx_rt_map_decref(old);
    let old = m;
    m = mdx_rt::mdx_rt_map_put(m, k1, 9);
    mdx_rt::mdx_rt_map_decref(old);
    assert_eq!(mdx_rt::mdx_rt_map_get(m, k1), 9);
    assert_eq!(mdx_rt::mdx_rt_map_get(m, k2), 8);
    assert_eq!(mdx_rt::mdx_rt_map_has(m, k2), 1);
    mdx_rt::mdx_rt_map_decref(m);
    mdx_rt::mdx_rt_str_decref(k1);
    mdx_rt::mdx_rt_str_decref(k2);
}
