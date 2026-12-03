use midad_rt::*;

#[test]
fn result_blocks_roundtrip_and_free() {
    let ok = midad_rt_res_ok_i64(42);
    assert_eq!(midad_rt_res_is_err(ok), 0);
    assert_eq!(midad_rt_res_payload(ok), 42);
    assert_eq!(midad_rt_res_unwrap_or_i64(ok, -1), 42);
    midad_rt_res_decref(ok);

    let err = midad_rt_res_err(midad_rt::str_new(b"bad"));
    assert_eq!(midad_rt_res_is_err(err), 1);
    assert_eq!(midad_rt_res_unwrap_or_i64(err, -1), -1);
    midad_rt_res_decref(err); // releases the payload string too

    let ok_s = midad_rt_res_ok_str(midad_rt::str_new(b"hello"));
    // unwrap_or_str consumes the Result: it hands out the payload on Ok and
    // releases the block either way
    let out = midad_rt_res_unwrap_or_str(ok_s, midad_rt_empty());
    unsafe { assert_eq!(block_bytes(out), b"hello") };
    midad_rt_str_decref(out);

    let err2 = midad_rt_res_err(midad_rt::str_new(b"x"));
    let out2 = midad_rt_res_unwrap_or_str(err2, midad_rt::str_new(b"def"));
    unsafe { assert_eq!(block_bytes(out2), b"def") };
    midad_rt_str_decref(out2);
}

#[test]
fn result_scalar_err_roundtrip() {
    let r = midad_rt_res_err_scalar(-42);
    assert_eq!(midad_rt_res_tag(r), 3);
    assert_eq!(midad_rt_res_is_err(r), 1);
    assert_eq!(midad_rt_res_payload(r), -42);
    // unwrap_or falls back to the default on a scalar Err
    assert_eq!(midad_rt_res_unwrap_or_i64(r, 7), 7);
    midad_rt_res_decref(r);
}

#[test]
fn result_block_err_payloads_roundtrip() {
    // list
    let mut l = midad_rt_list_new();
    let old = l;
    l = midad_rt_list_push(l, 10);
    midad_rt_str_decref(old);
    // the constructor takes ownership of this one reference
    let r = midad_rt_res_err_list(l);
    assert_eq!(midad_rt_res_tag(r), 4);
    assert_eq!(midad_rt_res_is_err(r), 1);
    assert_eq!(midad_rt_res_payload(r), l);
    midad_rt_res_decref(r);

    // map
    let m = midad_rt_map_new();
    let r = midad_rt_res_err_map(m);
    assert_eq!(midad_rt_res_tag(r), 5);
    midad_rt_res_decref(r);

    // option: None sentinel and a boxed scalar
    let r = midad_rt_res_err_opt(midad_rt_opt_none());
    assert_eq!(midad_rt_res_tag(r), 6);
    assert_eq!(midad_rt_res_payload(r), midad_rt_opt_none());
    midad_rt_res_decref(r);
    let r = midad_rt_res_err_opt(midad_rt_box_i64(9));
    assert_eq!(midad_rt_res_tag(r), 6);
    midad_rt_res_decref(r);
}

#[test]
fn str_cmp_and_int_to_str() {
    let a = midad_rt::str_new(b"2026-11-01");
    let b = midad_rt::str_new(b"2026-11-03");
    assert_eq!(midad_rt::midad_rt_str_cmp(a, b), -1);
    assert_eq!(midad_rt::midad_rt_str_cmp(b, a), 1);
    assert_eq!(midad_rt::midad_rt_str_cmp(a, a), 0);
    midad_rt::midad_rt_str_decref(a);
    midad_rt::midad_rt_str_decref(b);

    let n = midad_rt::midad_rt_int_to_str(-42);
    assert_eq!(unsafe { midad_rt::block_bytes(n) }, b"-42");
    midad_rt::midad_rt_str_decref(n);
    let t = midad_rt::midad_rt_bool_to_str(1);
    assert_eq!(unsafe { midad_rt::block_bytes(t) }, b"true");
    midad_rt::midad_rt_str_decref(t);
}
