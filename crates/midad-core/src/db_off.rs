//! The database builtins in a build that has no SQLite.
//!
//! `db.open` and the rest bind the system's SQLite through `libloading`, which a
//! browser has no equivalent of: there is no shared library to load and no file
//! to open. A build without the `sqlite` feature answers every call with one
//! refusal that says so, instead of failing to compile or, worse, reporting an
//! empty result set that reads like a database with no rows in it.
//!
//! The signatures are the ones in `db.rs`, so nothing that calls them changes.

use crate::value::Value;

const REFUSAL: &str =
    "SQLite is not available in this build: it has no shared library to load a database from";

pub fn open(_path: &str) -> Result<i64, String> {
    Err(REFUSAL.to_string())
}

pub fn close(_handle: i64) -> Result<(), String> {
    Err(REFUSAL.to_string())
}

pub fn query(_handle: i64, _sql: &str, _params: &[Value]) -> Result<Value, String> {
    Err(REFUSAL.to_string())
}

pub fn exec(_handle: i64, _sql: &str, _params: &[Value]) -> Result<i64, String> {
    Err(REFUSAL.to_string())
}

pub fn begin(_handle: i64) -> Result<(), String> {
    Err(REFUSAL.to_string())
}

pub fn commit(_handle: i64) -> Result<(), String> {
    Err(REFUSAL.to_string())
}

pub fn rollback(_handle: i64) -> Result<(), String> {
    Err(REFUSAL.to_string())
}
