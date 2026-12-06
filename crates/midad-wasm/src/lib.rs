//! The midad interpreter as a WebAssembly module, for the playground on the
//! documentation site.
//!
//! No bindings generator and no runtime on the page side: the module exports a
//! handful of C functions and imports three, and the glue between them is the
//! JavaScript in `website/playground/worker.js`. A run is one call: the page
//! writes the source into this module's memory, calls `midad_run`, and reads one
//! JSON object back.
//!
//! What a run is allowed to do is decided in `midad-core::sandbox`, not here, so
//! the browser runs the same rules as the server: no permissions, a step budget,
//! a call-depth cap, a wall clock and a cap on captured output. This crate adds
//! nothing to that list and takes nothing away from it.
//!
//! # The ABI
//!
//! - `midad_alloc(len) -> ptr`: a buffer of `len` bytes in linear memory for the
//!   page to write the source into. The buffer is reused, so it is valid until
//!   the next call.
//! - `midad_run(ptr, len, fuel, budget_ms) -> status`: run that source. The
//!   answer is the JSON from `midad_answer`, and `status` is 0 when the program
//!   ran and 1 when it did not.
//! - `midad_answer_ptr()` / `midad_answer_len()`: the answer as UTF-8 JSON.
//! - `midad_version_ptr()` / `midad_version_len()`: the version this module was
//!   built from, so the page states what it is running rather than a copy of it.

use std::cell::RefCell;

use midad_core::{clock, sandbox};

thread_local! {
    /// Where the page writes the source. Reused between runs.
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    /// The JSON answer of the last run.
    static ANSWER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Largest captured output, in bytes. A program that prints more is cut here
/// with a line saying so, which is cheaper than shipping megabytes to the page.
const MAX_OUTPUT: usize = 64 * 1024;

/// The version string, kept alive for the page to read.
static VERSION: &str = env!("CARGO_PKG_VERSION");

#[no_mangle]
pub extern "C" fn midad_alloc(len: usize) -> *mut u8 {
    INPUT.with(|input| {
        let mut input = input.borrow_mut();
        input.clear();
        input.resize(len, 0);
        input.as_mut_ptr()
    })
}

/// Run one program. `fuel` is the step budget, `budget_ms` the wall clock.
///
/// # Safety
///
/// `src_ptr` must point at `src_len` initialised bytes in this module's memory:
/// the buffer `midad_alloc` returned for that same length, filled by the caller.
#[no_mangle]
pub unsafe extern "C" fn midad_run(src_ptr: *const u8, src_len: usize, fuel: f64, budget_ms: f64) -> i32 {
    // SAFETY: `src_ptr` is the pointer `midad_alloc` returned for a buffer of at
    // least `src_len` bytes, and the page wrote exactly that many bytes into it.
    let bytes = unsafe { std::slice::from_raw_parts(src_ptr, src_len) };
    let Ok(source) = std::str::from_utf8(bytes) else {
        answer(&serde_json::json!({
            "ok": false,
            "output": "",
            "error": "the program is not valid UTF-8",
            "ms": 0,
            "diagnostics": [],
        }));
        return 1;
    };
    let started = clock::Instant::now();
    let r = sandbox::run(source, fuel as u64, budget_ms as u64, MAX_OUTPUT);
    let ms = clock::Instant::now().saturating_duration_since(started).as_millis();
    let diagnostics: Vec<serde_json::Value> = r
        .diagnostics
        .iter()
        .map(|d| {
            serde_json::json!({
                "code": d.code,
                "message": d.message,
                "line": d.line,
                "column": d.column,
                "warning": d.warning,
                "help": d.help,
            })
        })
        .collect();
    answer(&serde_json::json!({
        "ok": r.ok,
        "output": r.output,
        "error": r.error,
        "ms": ms,
        "diagnostics": diagnostics,
    }));
    if r.ok {
        0
    } else {
        1
    }
}

#[no_mangle]
pub extern "C" fn midad_answer_ptr() -> *const u8 {
    ANSWER.with(|answer| answer.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn midad_answer_len() -> usize {
    ANSWER.with(|answer| answer.borrow().len())
}

#[no_mangle]
pub extern "C" fn midad_version_ptr() -> *const u8 {
    VERSION.as_ptr()
}

#[no_mangle]
pub extern "C" fn midad_version_len() -> usize {
    VERSION.len()
}

fn answer(value: &serde_json::Value) {
    let text = value.to_string();
    ANSWER.with(|answer| {
        let mut answer = answer.borrow_mut();
        answer.clear();
        answer.extend_from_slice(text.as_bytes());
    });
}
