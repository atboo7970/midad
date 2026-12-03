//! Runtime support for mdx native code, shared by the JIT (linked into the
//! mdx binaries) and AOT executables (linked as libmdx_rt.a).
//!
//! Strings are reference-counted heap blocks `[refcount: i64][len: i64][bytes...]`.
//! - Blocks with refcount -1 are static (string literals in the data section,
//!   the shared empty block) and are never freed.
//! - Everything else starts at refcount 1 and is freed when it reaches 0.
//! Strings are immutable, so reference counting cannot cycle.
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
#[no_mangle]
pub extern "C" fn mdx_rt_str_new(src: *const u8, len: i64) -> i64 {
    if len <= 0 || src.is_null() {
        return alloc_block(&[]);
    }
    let bytes = unsafe { std::slice::from_raw_parts(src, len as usize) };
    alloc_block(bytes)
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
    let out = std::process::Command::new("curl")
        .args(["-fsSL", "--max-time", "30", &u])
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
