#[test]
fn rt_list_basics() {
    let l = mdx_rt::mdx_rt_list_new();
    let l = mdx_rt::mdx_rt_list_push(l, 10);
    let l = mdx_rt::mdx_rt_list_push(l, 20);
    assert_eq!(mdx_rt::mdx_rt_list_len(l), 2);
    assert_eq!(mdx_rt::mdx_rt_list_at(l, 0), 10);
    assert_eq!(mdx_rt::mdx_rt_list_at(l, 1), 20);
    let l2 = mdx_rt::mdx_rt_list_set(l, 0, 99);
    mdx_rt::mdx_rt_str_decref(l2);
    mdx_rt::mdx_rt_str_decref(l);
}
