#[test]
fn rt_list_basics() {
    let mut l = midad_rt::midad_rt_list_new();
    // push borrows its input and returns an owned list, so each step has to
    // release the reference it was given
    let old = l;
    l = midad_rt::midad_rt_list_push(l, 10);
    midad_rt::midad_rt_str_decref(old);
    let old = l;
    l = midad_rt::midad_rt_list_push(l, 20);
    midad_rt::midad_rt_str_decref(old);
    assert_eq!(midad_rt::midad_rt_list_len(l), 2);
    assert_eq!(midad_rt::midad_rt_list_at(l, 0), 10);
    assert_eq!(midad_rt::midad_rt_list_at(l, 1), 20);
    let l2 = midad_rt::midad_rt_list_set(l, 0, 99);
    midad_rt::midad_rt_str_decref(l2);
    midad_rt::midad_rt_str_decref(l);
}

#[test]
fn rt_map_basics() {
    let k1 = midad_rt::str_new(b"a");
    let k2 = midad_rt::str_new(b"b");
    let mut m = midad_rt::midad_rt_map_new();
    let old = m;
    m = midad_rt::midad_rt_map_put(m, k1, 7);
    midad_rt::midad_rt_map_decref(old);
    let old = m;
    m = midad_rt::midad_rt_map_put(m, k2, 8);
    midad_rt::midad_rt_map_decref(old);
    let old = m;
    m = midad_rt::midad_rt_map_put(m, k1, 9);
    midad_rt::midad_rt_map_decref(old);
    assert_eq!(midad_rt::midad_rt_map_get(m, k1), 9);
    assert_eq!(midad_rt::midad_rt_map_get(m, k2), 8);
    assert_eq!(midad_rt::midad_rt_map_has(m, k2), 1);
    midad_rt::midad_rt_map_decref(m);
    midad_rt::midad_rt_str_decref(k1);
    midad_rt::midad_rt_str_decref(k2);
}
