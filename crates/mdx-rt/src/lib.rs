//! Runtime support for mdx native code, shared by the JIT (linked into the
//! mdx binaries) and AOT executables (linked as libmdx_rt.a).
//!
//! Strings are reference-counted heap blocks `[refcount: i64][len: i64][bytes...]`.
//! - Blocks with refcount -1 are static (string literals in the data section,
//!   the shared empty block) and are never freed.
//! - Everything else starts at refcount 1 and is freed when it reaches 0.
//!
//! Strings are immutable, so reference counting cannot cycle.
//!
//! # Safety
//!
//! Every `unsafe` block in this crate relies on the same invariants, and this
//! module is the only place that may break them:
//!
//! - A block pointer is always one produced by `alloc_block`/`list_alloc`/
//!   `map_alloc`, or one of the static blocks (`EMPTY`, `NONE_SENTINEL`, the
//!   data-section literals) whose first word is `-1`.
//! - The header is `[refcount: i64][bytes_after_header: i64]`, and the second
//!   word is exactly the allocation size minus 16, so `decref` can rebuild the
//!   `Vec` it was freed from.
//! - A pointer passed in by generated code is owned by the caller for the
//!   duration of the call; functions that return a new block hand over one
//!   reference.
//! - `mdx_rt_list_at`/`list_set` check their index and abort through
//!   `mdx_rt_oob` instead of reading out of bounds.
//! - `mdx_rt_box_value` is only called on a block from `mdx_rt_box_i64`; the
//!   callers check `is_some` first.
#![deny(clippy::unwrap_used, clippy::expect_used)]

/// The shared empty string block: static, never freed.
static EMPTY: [i64; 2] = [-1, 0];

/// The None sentinel: a distinct static whose address is the None value.
/// Its first i64 reads as refcount -1, so incref/decref treat it as static.
static NONE_SENTINEL: i64 = -1;

/// The None value (a unique sentinel pointer).
#[no_mangle]
pub extern "C" fn mdx_rt_opt_none() -> i64 {
    &NONE_SENTINEL as *const i64 as i64
}

/// 1 if the option holds a value (pointer is not the None sentinel), else 0.
#[no_mangle]
pub extern "C" fn mdx_rt_opt_is_some(p: i64) -> i64 {
    i64::from(p != mdx_rt_opt_none())
}

/// Return the payload if Some, else `default`.
#[no_mangle]
pub extern "C" fn mdx_rt_opt_unwrap_or(o: i64, default: i64) -> i64 {
    if mdx_rt_opt_is_some(o) == 1 {
        o
    } else {
        default
    }
}

/// Box a scalar as an option payload. The 8 payload bytes are stored as an
/// ordinary block's byte content (`[refcount][len=8][payload]`), so the
/// existing incref/decref helpers manage it without special cases.
#[no_mangle]
pub extern "C" fn mdx_rt_box_i64(v: i64) -> i64 {
    alloc_block(&v.to_le_bytes())
}

/// Read the 8-byte payload of a boxed scalar. Only valid on mdx_rt_box_i64 blocks.
#[no_mangle]
pub extern "C" fn mdx_rt_box_value(p: i64) -> i64 {
    unsafe { std::ptr::read_unaligned((p + 16) as *const i64) }
}

/// unwrap_or for boxed scalars: payload if Some, else `default`.
#[no_mangle]
pub extern "C" fn mdx_rt_opt_unwrap_or_i64(o: i64, default: i64) -> i64 {
    if mdx_rt_opt_is_some(o) == 1 { mdx_rt_box_value(o) } else { default }
}

// ---- Lists (native v1: lists of numbers) ----
//
// Layout: [refcount: i64][bytes_after_header: i64][len: i64][cap: i64][data...]
// The second slot keeps the allocated byte count after the 16-byte header so
// the shared decref (which reads it to free) works unchanged. Copy-on-write:
// push/set mutate in place only when the list has a single reference, and
// always return a block the caller owns one reference to.

const LIST_HDR: usize = 32;

unsafe fn list_parts(p: i64) -> (i64, i64) {
    let len = unsafe { std::ptr::read_unaligned((p + 16) as *const i64) };
    let cap = unsafe { std::ptr::read_unaligned((p + 24) as *const i64) };
    (len, cap)
}

fn list_alloc(len: i64, cap: i64) -> i64 {
    let total = LIST_HDR + 8 * cap as usize;
    let mut block: Vec<u8> = Vec::with_capacity(total);
    block.extend_from_slice(&1i64.to_le_bytes());
    block.extend_from_slice(&((total - 16) as i64).to_le_bytes());
    block.extend_from_slice(&len.to_le_bytes());
    block.extend_from_slice(&cap.to_le_bytes());
    block.resize(total, 0);
    debug_assert_eq!(block.len(), block.capacity());
    let ptr = block.as_ptr() as i64;
    std::mem::forget(block);
    ptr
}

/// A new empty list (refcount 1).
#[no_mangle]
pub extern "C" fn mdx_rt_list_new() -> i64 {
    list_alloc(0, 0)
}

fn list_write(p: i64, i: i64, v: i64) {
    unsafe { std::ptr::write_unaligned((p + LIST_HDR as i64 + 8 * i) as *mut i64, v) };
}

fn list_read(p: i64, i: i64) -> i64 {
    unsafe { std::ptr::read_unaligned((p + LIST_HDR as i64 + 8 * i) as *const i64) }
}

/// Borrow `p` and return a list the caller owns, with room for one more item.
/// In place (incref) when uniquely referenced with spare capacity, else a
/// fresh copy; the input reference is never consumed.
fn list_reserve_owned(p: i64) -> i64 {
    let rc = refcount(p);
    let (len, cap) = unsafe { list_parts(p) };
    if rc == 1 && len < cap {
        mdx_rt_str_incref(p);
        return p;
    }
    let new_cap = if rc == 1 { cap.max(4) * 2 } else { cap.max(len + 1) };
    let np = list_alloc(len, new_cap);
    for i in 0..len {
        list_write(np, i, list_read(p, i));
    }
    np
}

/// Append `v`; returns the (possibly moved) list, owned by the caller.
#[no_mangle]
pub extern "C" fn mdx_rt_list_push(p: i64, v: i64) -> i64 {
    let p = list_reserve_owned(p);
    let (len, _) = unsafe { list_parts(p) };
    list_write(p, len, v);
    unsafe { std::ptr::write_unaligned((p + 16) as *mut i64, len + 1) };
    p
}

/// Set index `i` to `v`; traps on out of bounds. Returns the list, owned.
#[no_mangle]
pub extern "C" fn mdx_rt_list_set(p: i64, i: i64, v: i64) -> i64 {
    let (len, _) = unsafe { list_parts(p) };
    if i < 0 || i >= len {
        mdx_rt_oob();
    }
    // borrow in, owned out: incref when mutating in place, else a fresh copy
    let p = if refcount(p) == 1 {
        mdx_rt_str_incref(p);
        p
    } else {
        let np = list_alloc(len, len.max(1));
        for j in 0..len {
            list_write(np, j, list_read(p, j));
        }
        np
    };
    list_write(p, i, v);
    p
}

/// The number of items.
#[no_mangle]
pub extern "C" fn mdx_rt_list_len(p: i64) -> i64 {
    unsafe { list_parts(p) }.0
}

/// Item at index `i`; traps on out of bounds.
#[no_mangle]
pub extern "C" fn mdx_rt_list_at(p: i64, i: i64) -> i64 {
    let (len, _) = unsafe { list_parts(p) };
    if i < 0 || i >= len {
        mdx_rt_oob();
    }
    list_read(p, i)
}

/// Trap: list index out of bounds. Aborts with a message; a panic must not
/// unwind across the C ABI, and native programs have no error channel yet.
#[no_mangle]
pub extern "C" fn mdx_rt_oob() -> ! {
    eprintln!("mdx runtime error: list index out of bounds");
    std::process::abort()
}

// ---- Maps (native v1: string keys, number values) ----
//
// Layout: [refcount: i64][bytes_after_header: i64][len: i64][cap: i64]
//         then `cap` entries of [key_block_ptr: i64][value: i64].
// A map owns one reference to each key it holds. Because of those interior
// pointers, maps are released by mdx_rt_map_decref, not the plain decref.

const MAP_HDR: usize = 32;

unsafe fn map_parts(p: i64) -> (i64, i64) {
    let len = unsafe { std::ptr::read_unaligned((p + 16) as *const i64) };
    let cap = unsafe { std::ptr::read_unaligned((p + 24) as *const i64) };
    (len, cap)
}

fn map_alloc(len: i64, cap: i64) -> i64 {
    let total = MAP_HDR + 16 * cap as usize;
    let mut block: Vec<u8> = Vec::with_capacity(total);
    block.extend_from_slice(&1i64.to_le_bytes());
    block.extend_from_slice(&((total - 16) as i64).to_le_bytes());
    block.extend_from_slice(&len.to_le_bytes());
    block.extend_from_slice(&cap.to_le_bytes());
    block.resize(total, 0);
    debug_assert_eq!(block.len(), block.capacity());
    let ptr = block.as_ptr() as i64;
    std::mem::forget(block);
    ptr
}

fn map_entry(p: i64, i: i64) -> (i64, i64) {
    let base = p + MAP_HDR as i64 + 16 * i;
    unsafe { (std::ptr::read_unaligned(base as *const i64), std::ptr::read_unaligned((base + 8) as *const i64)) }
}

fn map_set_entry(p: i64, i: i64, k: i64, v: i64) {
    let base = p + MAP_HDR as i64 + 16 * i;
    unsafe {
        std::ptr::write_unaligned(base as *mut i64, k);
        std::ptr::write_unaligned((base + 8) as *mut i64, v);
    }
}

fn map_find(p: i64, key: i64) -> Option<i64> {
    let (len, _) = unsafe { map_parts(p) };
    for i in 0..len {
        let (k, _) = map_entry(p, i);
        if mdx_rt_streq(k, key) == 1 {
            return Some(i);
        }
    }
    None
}

/// A new empty map (refcount 1).
#[no_mangle]
pub extern "C" fn mdx_rt_map_new() -> i64 {
    map_alloc(0, 0)
}

/// A uniquely owned copy of `m` with capacity for one more entry if needed.
/// The input reference is never consumed.
fn map_reserve_owned(m: i64) -> i64 {
    let rc = refcount(m);
    let (len, cap) = unsafe { map_parts(m) };
    if rc == 1 && len < cap {
        mdx_rt_str_incref(m);
        return m;
    }
    let new_cap = if rc == 1 { cap.max(4) * 2 } else { cap.max(len + 1) };
    let nm = map_alloc(len, new_cap);
    for i in 0..len {
        let (k, v) = map_entry(m, i);
        mdx_rt_str_incref(k);
        map_set_entry(nm, i, k, v);
    }
    nm
}

/// Insert or overwrite `key` -> `v`. Borrows `m` and `key`; returns an owned map.
#[no_mangle]
pub extern "C" fn mdx_rt_map_put(m: i64, key: i64, v: i64) -> i64 {
    let m = map_reserve_owned(m);
    if let Some(i) = map_find(m, key) {
        let (k, _) = map_entry(m, i);
        map_set_entry(m, i, k, v);
        return m;
    }
    let (len, _) = unsafe { map_parts(m) };
    mdx_rt_str_incref(key);
    map_set_entry(m, len, key, v);
    unsafe { std::ptr::write_unaligned((m + 16) as *mut i64, len + 1) };
    m
}

/// The value for `key`; traps when the key is missing.
#[no_mangle]
pub extern "C" fn mdx_rt_map_get(m: i64, key: i64) -> i64 {
    match map_find(m, key) {
        Some(i) => map_entry(m, i).1,
        None => panic!("mdx: map key not found"),
    }
}

/// 1 when `key` is present, else 0.
#[no_mangle]
pub extern "C" fn mdx_rt_map_has(m: i64, key: i64) -> i64 {
    i64::from(map_find(m, key).is_some())
}

/// Decrement the map's refcount; at 0, release every key and free the block.
#[no_mangle]
pub extern "C" fn mdx_rt_map_decref(m: i64) {
    let rc = refcount(m);
    if rc == -1 {
        return;
    }
    if rc > 1 {
        unsafe { std::ptr::write_unaligned(m as *mut i64, rc - 1) };
        return;
    }
    let (len, cap) = unsafe { map_parts(m) };
    for i in 0..len {
        let (k, _) = map_entry(m, i);
        mdx_rt_str_decref(k);
    }
    let total = MAP_HDR + 16 * cap as usize;
    drop(unsafe { Vec::from_raw_parts(m as *mut u8, total, total) });
}

/// Lexicographic byte-order comparison of two string blocks: -1, 0 or 1.
#[no_mangle]
pub extern "C" fn mdx_rt_str_cmp(a: i64, b: i64) -> i64 {
    let x = unsafe { block_bytes(a) };
    let y = unsafe { block_bytes(b) };
    match x.cmp(y) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// Decimal rendering of an integer as a fresh string block.
#[no_mangle]
pub extern "C" fn mdx_rt_int_to_str(v: i64) -> i64 {
    alloc_block(v.to_string().as_bytes())
}

/// "true" / "false" as a fresh string block.
#[no_mangle]
pub extern "C" fn mdx_rt_bool_to_str(b: i64) -> i64 {
    alloc_block(if b != 0 { b"true" } else { b"false" })
}

/// Pointer to the shared empty string block.
#[no_mangle]
pub extern "C" fn mdx_rt_empty() -> i64 {
    &EMPTY as *const i64 as i64
}

fn alloc_block(bytes: &[u8]) -> i64 {
    let total = 16 + bytes.len();
    let mut block: Vec<u8> = Vec::with_capacity(total);
    block.extend_from_slice(&1i64.to_le_bytes()); // refcount
    block.extend_from_slice(&(bytes.len() as i64).to_le_bytes());
    block.extend_from_slice(bytes);
    debug_assert_eq!(block.len(), block.capacity());
    let ptr = block.as_ptr() as i64;
    std::mem::forget(block);
    ptr
}

/// Build the static block layout (refcount -1) for a &str, used for string
/// literals embedded in compiled data sections.
pub fn block_of(s: &str) -> Vec<u8> {
    let mut block = Vec::with_capacity(16 + s.len());
    block.extend_from_slice(&(-1i64).to_le_bytes());
    block.extend_from_slice(&(s.len() as i64).to_le_bytes());
    block.extend_from_slice(s.as_bytes());
    block
}

/// Read the bytes of a block.
///
/// # Safety
/// `p` must point to a `[refcount][len][bytes...]` block produced by this
/// runtime (heap block or compiled data section).
pub unsafe fn block_bytes(p: i64) -> &'static [u8] {
    let len = unsafe { std::ptr::read_unaligned((p + 8) as *const i64) } as usize;
    unsafe { std::slice::from_raw_parts((p + 16) as *const u8, len) }
}

fn refcount(p: i64) -> i64 {
    unsafe { std::ptr::read_unaligned(p as *const i64) }
}

/// Increment the refcount (no-op for static blocks).
#[no_mangle]
pub extern "C" fn mdx_rt_str_incref(p: i64) {
    let rc = refcount(p);
    if rc == -1 {
        return;
    }
    unsafe { std::ptr::write_unaligned(p as *mut i64, rc + 1) };
}

/// Decrement the refcount, freeing the block at 0 (no-op for static blocks).
#[no_mangle]
pub extern "C" fn mdx_rt_str_decref(p: i64) {
    let rc = refcount(p);
    if rc == -1 {
        return;
    }
    if rc <= 1 {
        let len = unsafe { std::ptr::read_unaligned((p + 8) as *const i64) } as usize;
        let total = 16 + len;
        drop(unsafe { Vec::from_raw_parts(p as *mut u8, total, total) });
        return;
    }
    unsafe { std::ptr::write_unaligned(p as *mut i64, rc - 1) };
}

/// Allocate an owned block (refcount 1) from raw parts.
///
/// # Safety
/// `src` must point to at least `len` readable bytes, or be null.
#[no_mangle]
pub unsafe extern "C" fn mdx_rt_str_new(src: *const u8, len: i64) -> i64 {
    if len <= 0 || src.is_null() {
        return alloc_block(&[]);
    }
    let bytes = unsafe { std::slice::from_raw_parts(src, len as usize) };
    alloc_block(bytes)
}

/// Safe wrapper around [`mdx_rt_str_new`] for Rust callers.
pub fn str_new(bytes: &[u8]) -> i64 {
    unsafe { mdx_rt_str_new(bytes.as_ptr(), bytes.len() as i64) }
}

/// Concatenate two blocks; returns a new owned block (refcount 1).
#[no_mangle]
pub extern "C" fn mdx_rt_concat(a: i64, b: i64) -> i64 {
    let (ab, bb) = unsafe { (block_bytes(a), block_bytes(b)) };
    let mut bytes = Vec::with_capacity(ab.len() + bb.len());
    bytes.extend_from_slice(ab);
    bytes.extend_from_slice(bb);
    alloc_block(&bytes)
}

/// Byte length of a block.
#[no_mangle]
pub extern "C" fn mdx_rt_strlen(a: i64) -> i64 {
    unsafe { block_bytes(a) }.len() as i64
}

/// Pointer to the bytes of a block.
#[no_mangle]
pub extern "C" fn mdx_rt_str_data(a: i64) -> *const u8 {
    unsafe { block_bytes(a) }.as_ptr()
}

/// Byte equality of two blocks (0/1).
#[no_mangle]
pub extern "C" fn mdx_rt_streq(a: i64, b: i64) -> i64 {
    let eq = unsafe { block_bytes(a) == block_bytes(b) };
    i64::from(eq)
}

// --- stdlib: files, http, json ----------------------------------------------
// v1 error model: failures return the empty string / 0. Result<T,E> error
// handling is a language-level TODO.

fn block_to_string(p: i64) -> String {
    String::from_utf8_lossy(unsafe { block_bytes(p) }).into_owned()
}

/// Read an entire file into a new owned block; empty string on failure.
#[no_mangle]
pub extern "C" fn mdx_rt_read_file(path: i64) -> i64 {
    let p = block_to_string(path);
    match std::fs::read(&p) {
        Ok(bytes) => alloc_block(&bytes),
        Err(_) => mdx_rt_opt_none(),
    }
}

/// Write a string block to a file; 1 on success, 0 on failure.
#[no_mangle]
pub extern "C" fn mdx_rt_write_file(path: i64, contents: i64) -> i64 {
    let p = block_to_string(path);
    let c = unsafe { block_bytes(contents) };
    i64::from(std::fs::write(&p, c).is_ok())
}

/// HTTP GET the URL body into a new owned block; empty string on failure.
/// v1 shells out to curl with a 30s timeout.
#[no_mangle]
pub extern "C" fn mdx_rt_http_get(url: i64) -> i64 {
    let u = block_to_string(url);
    // `--` ends option parsing: a URL that starts with `-` must never reach
    // curl as a flag. No `-L`: a native program has no permission table, so a
    // redirect hop cannot be re-checked and redirects are not followed at all.
    let out = std::process::Command::new("curl")
        .args([
            "-fsS",
            "--proto",
            "=http,https",
            "--max-filesize",
            "16777216",
            "--max-time",
            "30",
            "--",
            &u,
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => alloc_block(&o.stdout),
        _ => mdx_rt_opt_none(),
    }
}

/// Get a value from a JSON document by dotted path ("a.b.0.c": object keys
/// and array indices) as a new owned block. Strings are returned unquoted;
/// numbers/bools/objects/arrays as JSON text. Missing paths and invalid JSON
/// return the empty string.
#[no_mangle]
pub extern "C" fn mdx_rt_json_get(json: i64, key: i64) -> i64 {
    let j = block_to_string(json);
    let k = block_to_string(key);
    let v: serde_json::Value = match serde_json::from_str(&j) {
        Ok(v) => v,
        Err(_) => return mdx_rt_opt_none(),
    };
    match json_path(&v, &k) {
        Some(serde_json::Value::String(s)) => alloc_block(s.as_bytes()),
        Some(other) => alloc_block(other.to_string().as_bytes()),
        None => mdx_rt_opt_none(),
    }
}

fn json_path<'a>(mut v: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    for part in path.split('.') {
        v = match v {
            serde_json::Value::Object(m) => m.get(part)?,
            serde_json::Value::Array(arr) => arr.get(part.parse::<usize>().ok()?)?,
            _ => return None,
        };
    }
    Some(v)
}

/// Report a fatal runtime error and exit (native has no error channel yet;
/// the interpreter reports a proper diagnostic).
#[no_mangle]
pub extern "C" fn mdx_rt_div_zero() -> ! {
    eprintln!("mdx runtime error: integer division by zero");
    std::process::exit(1);
}

// ---- Results (native v1: Ok payload scalar or string, Err string) ----
//
// Layout: an ordinary block whose 16-byte body is [tag: i64][payload: i64].
// tag 0 = Ok scalar (payload is 8 bytes of bits), 1 = Ok string, 2 = Err
// string. String payloads are owned references released by
// mdx_rt_res_decref. The header keeps the generic incref working unchanged;
// only decref needs the tag.

const RES_OK_SCALAR: i64 = 0;
const RES_OK_STR: i64 = 1;
const RES_ERR_STR: i64 = 2;
const RES_ERR_SCALAR: i64 = 3;
const RES_ERR_LIST: i64 = 4;
const RES_ERR_MAP: i64 = 5;
const RES_ERR_OPT: i64 = 6;

fn res_new(tag: i64, payload: i64) -> i64 {
    let mut body = [0u8; 16];
    body[0..8].copy_from_slice(&tag.to_le_bytes());
    body[8..16].copy_from_slice(&payload.to_le_bytes());
    alloc_block(&body)
}

/// Ok(scalar bits).
#[no_mangle]
pub extern "C" fn mdx_rt_res_ok_i64(bits: i64) -> i64 {
    res_new(RES_OK_SCALAR, bits)
}

/// Ok(string). Takes ownership of one reference to `s`.
#[no_mangle]
pub extern "C" fn mdx_rt_res_ok_str(s: i64) -> i64 {
    res_new(RES_OK_STR, s)
}

/// Err(string). Takes ownership of one reference to `s`.
#[no_mangle]
pub extern "C" fn mdx_rt_res_err(s: i64) -> i64 {
    res_new(RES_ERR_STR, s)
}

/// Err(scalar bits).
#[no_mangle]
pub extern "C" fn mdx_rt_res_err_scalar(bits: i64) -> i64 {
    res_new(RES_ERR_SCALAR, bits)
}

/// Err(list). Takes ownership of one reference to the list block.
#[no_mangle]
pub extern "C" fn mdx_rt_res_err_list(l: i64) -> i64 {
    res_new(RES_ERR_LIST, l)
}

/// Err(map). Takes ownership of one reference to the map block.
#[no_mangle]
pub extern "C" fn mdx_rt_res_err_map(m: i64) -> i64 {
    res_new(RES_ERR_MAP, m)
}

/// Err(option). The payload is the option representation itself (the None
/// sentinel or a string/boxed-scalar block).
#[no_mangle]
pub extern "C" fn mdx_rt_res_err_opt(o: i64) -> i64 {
    res_new(RES_ERR_OPT, o)
}

/// The tag of a result block (0 = Ok scalar, 1 = Ok string, 2 = Err string,
/// 3 = Err scalar, 4 = Err list, 5 = Err map, 6 = Err option).
#[no_mangle]
pub extern "C" fn mdx_rt_res_tag(p: i64) -> i64 {
    unsafe { std::ptr::read_unaligned((p + 16) as *const i64) }
}

/// 1 when the result is Err, else 0.
#[no_mangle]
pub extern "C" fn mdx_rt_res_is_err(p: i64) -> i64 {
    i64::from(mdx_rt_res_tag(p) >= RES_ERR_STR)
}

/// The 8-byte payload slot (scalar bits or a string block pointer).
#[no_mangle]
pub extern "C" fn mdx_rt_res_payload(p: i64) -> i64 {
    unsafe { std::ptr::read_unaligned((p + 24) as *const i64) }
}

/// unwrap_or for scalar results: payload if Ok, else `default`.
/// Does not touch the result's refcount; the caller releases it.
#[no_mangle]
pub extern "C" fn mdx_rt_res_unwrap_or_i64(r: i64, default: i64) -> i64 {
    if mdx_rt_res_tag(r) == RES_OK_SCALAR {
        mdx_rt_res_payload(r)
    } else {
        default
    }
}

/// unwrap_or for string results. Consumes the caller's reference to `r`;
/// `default` must already be owned by the caller. Returns an owned string:
/// the payload with a fresh reference, or `default`.
#[no_mangle]
pub extern "C" fn mdx_rt_res_unwrap_or_str(r: i64, default: i64) -> i64 {
    if mdx_rt_res_tag(r) == RES_OK_STR {
        let payload = mdx_rt_res_payload(r);
        mdx_rt_str_incref(payload);
        mdx_rt_res_decref(r);
        payload
    } else {
        mdx_rt_res_decref(r);
        default
    }
}

/// Decrement a result's refcount; at 0, release any string payload and free.
#[no_mangle]
pub extern "C" fn mdx_rt_res_decref(p: i64) {
    let rc = refcount(p);
    if rc == -1 {
        return;
    }
    if rc <= 1 {
        let tag = mdx_rt_res_tag(p);
        let payload = mdx_rt_res_payload(p);
        match tag {
            // strings, lists and boxed scalars share the block header
            RES_OK_STR | RES_ERR_STR | RES_ERR_LIST => mdx_rt_str_decref(payload),
            RES_ERR_MAP => mdx_rt_map_decref(payload),
            RES_ERR_OPT
                if payload != mdx_rt_opt_none() => {
                    mdx_rt_str_decref(payload);
                }
            _ => {}
        }
        let len = unsafe { std::ptr::read_unaligned((p + 8) as *const i64) } as usize;
        let total = 16 + len;
        drop(unsafe { Vec::from_raw_parts(p as *mut u8, total, total) });
        return;
    }
    unsafe { std::ptr::write_unaligned(p as *mut i64, rc - 1) };
}

/// Number of entries in a map.
#[no_mangle]
pub extern "C" fn mdx_rt_map_len(m: i64) -> i64 {
    unsafe { map_parts(m) }.0
}

/// The key (a string block pointer) of map entry `i`.
#[no_mangle]
pub extern "C" fn mdx_rt_map_key_at(m: i64, i: i64) -> i64 {
    map_entry(m, i).0
}

/// The value of map entry `i`.
#[no_mangle]
pub extern "C" fn mdx_rt_map_val_at(m: i64, i: i64) -> i64 {
    map_entry(m, i).1
}

// ---- Printing ----
// `print` inside compiled code. The text must match the interpreter's
// `Value::display`: ints as-is, floats via Rust's `{f}`, booleans as
// true/false, strings raw, lists and maps as compact JSON.

fn out(bytes: &[u8]) {
    use std::io::Write as _;
    let mut o = std::io::stdout();
    let _ = o.write_all(bytes);
    let _ = o.write_all(b"\n");
}

fn str_of(p: i64) -> Vec<u8> {
    let n = mdx_rt_strlen(p);
    if n <= 0 {
        return Vec::new();
    }
    let d = mdx_rt_str_data(p);
    if d.is_null() {
        return Vec::new();
    }
    unsafe { std::slice::from_raw_parts(d, n as usize) }.to_vec()
}

/// Parse an integer from a string block, aborting on text that is not one.
/// This matches the interpreter's `int()`: `int.parse()` is the option-returning
/// form and never aborts.
#[no_mangle]
pub extern "C" fn mdx_rt_parse_int(p: i64) -> i64 {
    let bytes = str_of(p);
    match std::str::from_utf8(&bytes).ok().and_then(|t| t.trim().parse::<i64>().ok()) {
        Some(v) => v,
        None => mdx_rt_bad_number(),
    }
}

/// Trap: `int()` on a string that is not a number.
#[no_mangle]
pub extern "C" fn mdx_rt_bad_number() -> ! {
    eprintln!("mdx runtime error: not a number");
    std::process::abort()
}

/// Print an integer and a newline.
#[no_mangle]
pub extern "C" fn mdx_rt_print_i64(v: i64) {
    out(v.to_string().as_bytes());
}

/// Print a float and a newline.
#[no_mangle]
pub extern "C" fn mdx_rt_print_f64(v: f64) {
    out(format!("{v}").as_bytes());
}

/// Print true/false and a newline.
#[no_mangle]
pub extern "C" fn mdx_rt_print_bool(b: i64) {
    out(if b != 0 { b"true" } else { b"false" });
}

/// Print a string block and a newline.
#[no_mangle]
pub extern "C" fn mdx_rt_print_str(p: i64) {
    out(&str_of(p));
}

/// Print a list of numbers as `[1,2,3]`.
#[no_mangle]
pub extern "C" fn mdx_rt_print_list(p: i64) {
    let n = mdx_rt_list_len(p);
    let mut s = String::from("[");
    for i in 0..n {
        if i > 0 {
            s.push(',');
        }
        s.push_str(&mdx_rt_list_at(p, i).to_string());
    }
    s.push(']');
    out(s.as_bytes());
}

/// Print a string-keyed map of numbers as `{"a":1}`.
#[no_mangle]
pub extern "C" fn mdx_rt_print_map(p: i64) {
    let n = mdx_rt_map_len(p);
    let mut s = String::from("{");
    for i in 0..n {
        if i > 0 {
            s.push(',');
        }
        let key = String::from_utf8_lossy(&str_of(mdx_rt_map_key_at(p, i))).replace('\\', "\\\\").replace('"', "\\\"");
        s.push('"');
        s.push_str(&key);
        s.push_str("\":");
        s.push_str(&mdx_rt_map_val_at(p, i).to_string());
    }
    s.push('}');
    out(s.as_bytes());
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    //! Exercises the unsafe block layouts: every test either checks a value or
    //! leaves a block to be freed, so running these under Miri (or a sanitizer)
    //! checks the header arithmetic, the copy-on-write paths and the refcounts.
    use super::*;

    fn text(p: i64) -> String {
        String::from_utf8(str_of(p)).expect("utf8")
    }

    #[test]
    fn strings_round_trip_and_free() {
        let a = mdx_rt_int_to_str(42);
        assert_eq!(text(a), "42");
        let b = mdx_rt_bool_to_str(1);
        assert_eq!(text(b), "true");
        let c = mdx_rt_concat(a, b);
        assert_eq!(text(c), "42true");
        mdx_rt_str_decref(a);
        mdx_rt_str_decref(b);
        mdx_rt_str_decref(c);
        let e = mdx_rt_empty();
        assert_eq!(text(e), "");
    }

    #[test]
    fn list_grows_in_place_when_unique_and_copies_when_shared() {
        let mut l = mdx_rt_list_new();
        for i in 0..5 {
            // push borrows its input and returns an owned list, so the old
            // reference has to be released here
            let old = l;
            l = mdx_rt_list_push(l, i);
            mdx_rt_str_decref(old);
        }
        assert_eq!(mdx_rt_list_len(l), 5);
        assert_eq!(mdx_rt_list_at(l, 4), 4);
        // shared: the push must not touch the original
        mdx_rt_str_incref(l);
        let copy = mdx_rt_list_push(l, 99);
        assert_eq!(mdx_rt_list_len(l), 5);
        assert_eq!(mdx_rt_list_len(copy), 6);
        let old_copy = copy;
        let set = mdx_rt_list_set(copy, 0, 7);
        mdx_rt_str_decref(old_copy);
        assert_eq!(mdx_rt_list_at(set, 0), 7);
        // l still holds the extra reference taken for the sharing check
        mdx_rt_str_decref(l);
        mdx_rt_str_decref(l);
        mdx_rt_str_decref(set);
    }

    #[test]
    fn map_put_get_has_and_keys() {
        let mut m = mdx_rt_map_new();
        let k = mdx_rt_int_to_str(1);
        let old = m;
        m = mdx_rt_map_put(m, k, 10);
        mdx_rt_map_decref(old);
        assert_eq!(mdx_rt_map_len(m), 1);
        assert_eq!(mdx_rt_map_has(m, k), 1);
        assert_eq!(mdx_rt_map_get(m, k), 10);
        assert_eq!(text(mdx_rt_map_key_at(m, 0)), "1");
        assert_eq!(mdx_rt_map_val_at(m, 0), 10);
        let missing = mdx_rt_int_to_str(2);
        assert_eq!(mdx_rt_map_has(m, missing), 0);
        mdx_rt_str_decref(missing);
        mdx_rt_str_decref(k);
        mdx_rt_map_decref(m);
    }

    #[test]
    fn options_and_results_round_trip() {
        let some = mdx_rt_box_i64(7);
        assert_eq!(mdx_rt_opt_is_some(some), 1);
        assert_eq!(mdx_rt_box_value(some), 7);
        assert_eq!(mdx_rt_opt_unwrap_or_i64(some, 0), 7);
        let none = mdx_rt_opt_none();
        assert_eq!(mdx_rt_opt_is_some(none), 0);
        assert_eq!(mdx_rt_opt_unwrap_or_i64(none, 3), 3);
        mdx_rt_str_decref(some);

        let ok = mdx_rt_res_ok_i64(11);
        assert_eq!(mdx_rt_res_is_err(ok), 0);
        assert_eq!(mdx_rt_res_payload(ok), 11);
        mdx_rt_res_decref(ok);
        let msg = mdx_rt_int_to_str(5);
        let err = mdx_rt_res_err(msg);
        assert_eq!(mdx_rt_res_is_err(err), 1);
        assert_eq!(text(mdx_rt_res_payload(err)), "5");
        mdx_rt_res_decref(err);
    }

    #[test]
    fn printing_reads_only_its_own_block() {
        let s = mdx_rt_int_to_str(123);
        mdx_rt_print_i64(1);
        mdx_rt_print_f64(1.5);
        mdx_rt_print_bool(1);
        mdx_rt_print_bool(0);
        mdx_rt_print_str(s);
        let mut l = mdx_rt_list_new();
        let old = l;
        l = mdx_rt_list_push(l, 1);
        mdx_rt_str_decref(old);
        let old = l;
        l = mdx_rt_list_push(l, 2);
        mdx_rt_str_decref(old);
        mdx_rt_print_list(l);
        let mut m = mdx_rt_map_new();
        let k = mdx_rt_int_to_str(9);
        let old = m;
        m = mdx_rt_map_put(m, k, 3);
        mdx_rt_map_decref(old);
        mdx_rt_print_map(m);
        mdx_rt_str_decref(k);
        mdx_rt_str_decref(s);
        mdx_rt_str_decref(l);
        mdx_rt_map_decref(m);
    }
}
