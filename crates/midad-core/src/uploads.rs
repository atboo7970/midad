//! Uploaded bytes waiting for the program to write them.
//!
//! A multipart file part arrives as bytes, and the language's only byte carrier
//! is a string that must be valid UTF-8, so the part cannot travel as a value.
//! The server puts the bytes here and hands the program a handle; `upload` is
//! the only way back to them, and it is the only thing that can name a path.
//!
//! A handle is `epoch << 32 | index`, where the epoch belongs to one request.
//! The server drops the epoch when the response is sent, so a handle that a
//! client keeps and sends again names nothing: `take` answers `None` for it
//! rather than the next request's bytes. Taking also removes the entry, so a
//! handle works once even inside its own request.
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

fn table() -> &'static Mutex<HashMap<u64, Vec<u8>>> {
    static TABLE: OnceLock<Mutex<HashMap<u64, Vec<u8>>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn epoch_counter() -> &'static AtomicU64 {
    static EPOCH: OnceLock<AtomicU64> = OnceLock::new();
    // Start at 1 so a handle is never 0, which a program that lost the value
    // and defaulted it would send.
    EPOCH.get_or_init(|| AtomicU64::new(1))
}

/// The epoch for one request. Every part that request carries is stored under
/// it, and `drop_epoch` clears them when the response is sent.
pub fn new_epoch() -> u64 {
    epoch_counter().fetch_add(1, Ordering::Relaxed)
}

/// Store one part's bytes and answer the handle the program will see.
pub fn put(epoch: u64, index: u64, bytes: Vec<u8>) -> i64 {
    let handle = (epoch << 32) | index;
    if let Ok(mut t) = table().lock() {
        t.insert(handle, bytes);
    }
    handle as i64
}

/// Take the bytes a handle names, removing them. `None` means the handle is not
/// live: another request's, already used, or never issued.
pub fn take(handle: i64) -> Option<Vec<u8>> {
    if handle <= 0 {
        return None;
    }
    let key = handle as u64;
    table().lock().ok()?.remove(&key)
}

/// Forget every part of one request. Called once the response is sent, so a
/// handle from that request can never name bytes again.
pub fn drop_epoch(epoch: u64) {
    let base = epoch << 32;
    if let Ok(mut t) = table().lock() {
        t.retain(|k, _| k < &base || k >= &(base + (1 << 32)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_is_taken_once() {
        let epoch = new_epoch();
        let handle = put(epoch, 0, b"one".to_vec());
        assert_eq!(take(handle).as_deref(), Some(&b"one"[..]));
        assert_eq!(take(handle), None, "a handle must not be usable twice");
        drop_epoch(epoch);
    }

    #[test]
    fn a_handle_from_another_request_is_not_live() {
        let first = new_epoch();
        let second = new_epoch();
        let handle = put(first, 0, b"first".to_vec());
        drop_epoch(first);
        // The second request's table is separate even at the same index.
        let other = put(second, 0, b"second".to_vec());
        assert_ne!(handle, other, "two requests must not issue the same handle");
        assert_eq!(take(handle), None, "a dropped request's handle must name nothing");
        assert_eq!(take(other).as_deref(), Some(&b"second"[..]));
        drop_epoch(second);
    }

    #[test]
    fn a_handle_that_was_never_issued_names_nothing() {
        assert_eq!(take(0), None);
        assert_eq!(take(-1), None);
        assert_eq!(take(1 << 40), None);
    }
}
