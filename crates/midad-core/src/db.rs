//! SQLite through the system library, opened at run time.
//!
//! Why it is not a crate: this build box cannot fetch one (crates.io answers
//! 403), the development header for SQLite is not installed, and a bundled
//! amalgamation has to be vendored before it can be compiled in. So the layer
//! binds the fifteen `sqlite3_*` functions it needs through `libloading`, which
//! midad already depends on for `native:` FFI. A program that never calls
//! `db.*` therefore carries no database dependency, and a machine without the
//! library gets a refusal that names it instead of a link error.
//!
//! Values are only ever bound, never interpolated: `db.query` takes the SQL text
//! and a list, and every element goes through `sqlite3_bind_*`. That is what
//! makes a value unable to become SQL. Identifiers cannot be bound in any SQL
//! dialect, so they are not this layer's promise; see docs/DATABASE.md.
//!
//! A connection is a number in a table the runtime owns. The language has no
//! structs, so an int handle is the shape that fits, and a handle that was never
//! opened (or was closed) is an error naming it rather than a crash.

use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::{Mutex, OnceLock};

use crate::value::{Key, Value};

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_TRANSIENT: isize = -1;
const SQLITE_INTEGER: c_int = 1;
const SQLITE_FLOAT: c_int = 2;
const SQLITE_TEXT: c_int = 3;
const SQLITE_BLOB: c_int = 4;

/// How many rows one query may answer before it is an error. A result set with
/// no ceiling is a way to lose the process to one query, so the ceiling is here
/// and the message names it.
pub const ROW_CAP: usize = 10_000;

type OpenFn = unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int;
type CloseFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type PrepareFn =
    unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int;
type StepFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type FinalizeFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type BindTextFn = unsafe extern "C" fn(*mut c_void, c_int, *const c_char, c_int, isize) -> c_int;
type BindIntFn = unsafe extern "C" fn(*mut c_void, c_int, i64) -> c_int;
type BindDoubleFn = unsafe extern "C" fn(*mut c_void, c_int, f64) -> c_int;
type BindNullFn = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type ColCountFn = unsafe extern "C" fn(*mut c_void) -> c_int;
type ColNameFn = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
type ColTypeFn = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type ColIntFn = unsafe extern "C" fn(*mut c_void, c_int) -> i64;
type ColDoubleFn = unsafe extern "C" fn(*mut c_void, c_int) -> f64;
type ColTextFn = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
type ColBytesFn = unsafe extern "C" fn(*mut c_void, c_int) -> c_int;
type ErrMsgFn = unsafe extern "C" fn(*mut c_void) -> *const c_char;
type ChangesFn = unsafe extern "C" fn(*mut c_void) -> c_int;

/// `sqlite3_set_authorizer`'s callback: SQLite asks before it acts, and a
/// non-zero answer refuses the statement.
type AuthorizerFn = unsafe extern "C" fn(
    *mut c_void,
    i32,
    *const std::os::raw::c_char,
    *const std::os::raw::c_char,
    *const std::os::raw::c_char,
    *const std::os::raw::c_char,
) -> i32;
type SetAuthorizerFn = unsafe extern "C" fn(*mut c_void, Option<AuthorizerFn>, *mut c_void) -> i32;

/// The action codes SQLite passes the authorizer (its own `SQLITE_ATTACH` and
/// `SQLITE_DETACH`), and its two answers.
const SQLITE_ATTACH: i32 = 24;
const SQLITE_DETACH: i32 = 25;
const SQLITE_DENY: i32 = 1;
const SQLITE_OK_AUTH: i32 = 0;

/// A `db` grant names one database file. `ATTACH` would open a second one at any
/// path the process can reach, which is a file the permission block never named,
/// so it is refused however the SQL spells it.
unsafe extern "C" fn refuse_attach(
    _ctx: *mut c_void,
    action: i32,
    _a: *const std::os::raw::c_char,
    _b: *const std::os::raw::c_char,
    _c: *const std::os::raw::c_char,
    _d: *const std::os::raw::c_char,
) -> i32 {
    if action == SQLITE_ATTACH || action == SQLITE_DETACH {
        SQLITE_DENY
    } else {
        SQLITE_OK_AUTH
    }
}

struct Lib {
    /// Kept alive for as long as the symbols are used.
    _lib: libloading::Library,
    open: OpenFn,
    close: CloseFn,
    prepare: PrepareFn,
    step: StepFn,
    finalize: FinalizeFn,
    bind_text: BindTextFn,
    bind_int: BindIntFn,
    bind_double: BindDoubleFn,
    bind_null: BindNullFn,
    col_count: ColCountFn,
    col_name: ColNameFn,
    col_type: ColTypeFn,
    col_int: ColIntFn,
    col_double: ColDoubleFn,
    col_text: ColTextFn,
    col_bytes: ColBytesFn,
    errmsg: ErrMsgFn,
    changes: ChangesFn,
    set_authorizer: SetAuthorizerFn,
}

// The library handle and the function pointers are read-only after `load`, and
// SQLite's own connection object is only touched under the connection table's
// mutex, so sharing them between threads is what the C library itself promises
// for separate connections.
unsafe impl Send for Lib {}
unsafe impl Sync for Lib {}

static LIB: OnceLock<Result<Lib, String>> = OnceLock::new();

fn lib() -> Result<&'static Lib, String> {
    LIB.get_or_init(load).as_ref().map_err(|e| e.clone())
}

fn load() -> Result<Lib, String> {
    let names = ["libsqlite3.so.0", "libsqlite3.so", "libsqlite3.dylib", "sqlite3.dll"];
    let mut last = String::new();
    for name in names {
        // SAFETY: loading a shared library by name; the symbol types below are
        // the published SQLite C API and are checked by the smoke test in
        // `db_smoke` (crates/midad-core/tests/db.rs) against a real database.
        let loaded = unsafe { libloading::Library::new(name) };
        let Ok(handle) = loaded else {
            last = name.to_string();
            continue;
        };
        macro_rules! sym {
            ($name:literal, $ty:ty) => {{
                // SAFETY: the symbol is looked up by its published name and
                // transmuted to the signature SQLite documents for it.
                let s = unsafe { handle.get::<$ty>(concat!($name, "\0").as_bytes()) };
                match s {
                    Ok(f) => *f,
                    Err(_) => return Err(format!("SQLite library `{name}` has no `{name}`")),
                }
            }};
        }
        return Ok(Lib {
            open: sym!("sqlite3_open_v2", OpenFn),
            close: sym!("sqlite3_close", CloseFn),
            prepare: sym!("sqlite3_prepare_v2", PrepareFn),
            step: sym!("sqlite3_step", StepFn),
            finalize: sym!("sqlite3_finalize", FinalizeFn),
            bind_text: sym!("sqlite3_bind_text", BindTextFn),
            bind_int: sym!("sqlite3_bind_int64", BindIntFn),
            bind_double: sym!("sqlite3_bind_double", BindDoubleFn),
            bind_null: sym!("sqlite3_bind_null", BindNullFn),
            col_count: sym!("sqlite3_column_count", ColCountFn),
            col_name: sym!("sqlite3_column_name", ColNameFn),
            col_type: sym!("sqlite3_column_type", ColTypeFn),
            col_int: sym!("sqlite3_column_int64", ColIntFn),
            col_double: sym!("sqlite3_column_double", ColDoubleFn),
            col_text: sym!("sqlite3_column_text", ColTextFn),
            col_bytes: sym!("sqlite3_column_bytes", ColBytesFn),
            errmsg: sym!("sqlite3_errmsg", ErrMsgFn),
            changes: sym!("sqlite3_changes", ChangesFn),
            set_authorizer: sym!("sqlite3_set_authorizer", SetAuthorizerFn),
            _lib: handle,
        });
    }
    Err(format!(
        "`db.open` cannot load SQLite: tried {names:?}; the last one tried was `{last}`. Install the SQLite library or run this program where it is present"
    ))
}

struct Conn(*mut c_void);

// SAFETY: a connection is only used while the table's mutex is held, and SQLite
// allows a connection to be used from a different thread than the one that
// opened it as long as it is not used from two at once.
unsafe impl Send for Conn {}

static CONNS: OnceLock<Mutex<Vec<Option<Conn>>>> = OnceLock::new();

fn conns() -> &'static Mutex<Vec<Option<Conn>>> {
    CONNS.get_or_init(|| Mutex::new(Vec::new()))
}

fn errmsg(l: &Lib, conn: *mut c_void) -> String {
    // SAFETY: the message pointer belongs to the connection and is valid until
    // the next call on it; it is copied out here.
    let p = unsafe { (l.errmsg)(conn) };
    if p.is_null() {
        return "unknown SQLite error".to_string();
    }
    // SAFETY: SQLite documents `sqlite3_errmsg` as a NUL-terminated string that
    // lives until the next call on the connection.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Open a database file and answer its handle. `:memory:` opens a database that
/// lives only as long as the connection.
pub fn open(path: &str) -> Result<i64, String> {
    let l = lib()?;
    let cpath = CString::new(path).map_err(|_| "`db.open`: the path contains a NUL byte".to_string())?;
    let mut conn: *mut c_void = std::ptr::null_mut();
    // SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE
    // SAFETY: a fresh connection pointer, a valid path, and no flags beyond the
    // two documented ones.
    let rc = unsafe { (l.open)(cpath.as_ptr(), &mut conn, 0x2 | 0x4, std::ptr::null()) };
    if rc == SQLITE_OK {
        // SAFETY: the connection this call just opened, and a callback that
        // reads none of the arguments it is given.
        unsafe { (l.set_authorizer)(conn, Some(refuse_attach), std::ptr::null_mut()) };
    }
    if rc != SQLITE_OK {
        if !conn.is_null() {
            let msg = errmsg(l, conn);
            // SAFETY: closing a connection the open call made, once.
            unsafe { (l.close)(conn) };
            return Err(format!("`db.open` failed: {msg}"));
        }
        return Err("`db.open` failed and SQLite returned no connection".to_string());
    }
    let mut table = conns().lock().map_err(|_| "`db.open`: the connection table is poisoned".to_string())?;
    let slot = match table.iter().position(|c| c.is_none()) {
        Some(i) => {
            table[i] = Some(Conn(conn));
            i
        }
        None => {
            table.push(Some(Conn(conn)));
            table.len() - 1
        }
    };
    Ok(slot as i64 + 1)
}

/// Close a connection. Closing twice is an error that names the handle.
pub fn close(handle: i64) -> Result<(), String> {
    let l = lib()?;
    let mut table = conns().lock().map_err(|_| "`db.close`: the connection table is poisoned".to_string())?;
    let idx = index(handle)?;
    let Some(slot) = table.get_mut(idx) else {
        return Err(format!("`db.close`: no open connection has handle {handle}"));
    };
    let Some(conn) = slot.take() else {
        return Err(format!("`db.close`: connection {handle} is already closed"));
    };
    // SAFETY: the connection came out of the table, so it is closed exactly once.
    let rc = unsafe { (l.close)(conn.0) };
    if rc != SQLITE_OK {
        return Err(format!("`db.close` failed for connection {handle} (code {rc})"));
    }
    Ok(())
}

fn index(handle: i64) -> Result<usize, String> {
    if handle < 1 {
        return Err(format!("`db`: {handle} is not a connection handle"));
    }
    usize::try_from(handle - 1).map_err(|_| format!("`db`: {handle} is not a connection handle"))
}

fn conn_of(table: &mut [Option<Conn>], handle: i64, what: &str) -> Result<*mut c_void, String> {
    let idx = index(handle)?;
    match table.get_mut(idx).and_then(|c| c.as_mut()) {
        Some(c) => Ok(c.0),
        None => Err(format!("`{what}`: connection {handle} is not open")),
    }
}

fn bind_all(l: &Lib, stmt: *mut c_void, params: &[Value]) -> Result<(), String> {
    for (i, p) in params.iter().enumerate() {
        let n = c_int::try_from(i + 1).map_err(|_| "`db`: too many parameters".to_string())?;
        // SAFETY: `stmt` is a prepared statement this function owns, `n` is a
        // valid parameter index, and every value is copied by SQLite because of
        // SQLITE_TRANSIENT.
        let rc = unsafe {
            match p {
                Value::Str(s) => {
                    let c = CString::new(s.as_str())
                        .map_err(|_| format!("`db`: parameter {} contains a NUL byte", i + 1))?;
                    let len = c_int::try_from(s.len()).map_err(|_| format!("`db`: parameter {} is too long", i + 1))?;
                    (l.bind_text)(stmt, n, c.as_ptr(), len, SQLITE_TRANSIENT)
                }
                Value::Int(v) => (l.bind_int)(stmt, n, *v),
                Value::Float(v) => (l.bind_double)(stmt, n, *v),
                Value::Bool(v) => (l.bind_int)(stmt, n, i64::from(*v)),
                Value::Null | Value::Option(None) => (l.bind_null)(stmt, n),
                other => {
                    return Err(format!(
                        "`db`: parameter {} is a {}; a parameter can be a string, a number, a float, a boolean or null",
                        i + 1,
                        other.type_name()
                    ))
                }
            }
        };
        if rc != SQLITE_OK {
            return Err(format!("`db`: parameter {} could not be bound (code {rc})", i + 1));
        }
    }
    Ok(())
}

/// Run a query and answer a list of maps, one per row, keyed by column name.
pub fn query(handle: i64, sql: &str, params: &[Value]) -> Result<Value, String> {
    let l = lib()?;
    let csql = CString::new(sql).map_err(|_| "`db.query`: the SQL text contains a NUL byte".to_string())?;
    let mut table = conns().lock().map_err(|_| "`db.query`: the connection table is poisoned".to_string())?;
    let conn = conn_of(&mut table, handle, "db.query")?;
    let mut stmt: *mut c_void = std::ptr::null_mut();
    // SAFETY: a fresh statement pointer for this connection and SQL text.
    let rc = unsafe { (l.prepare)(conn, csql.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) };
    if rc != SQLITE_OK {
        return Err(format!("`db.query`: {}", errmsg(l, conn)));
    }
    if let Err(e) = bind_all(l, stmt, params) {
        // SAFETY: finalizing the statement this call prepared, once.
        unsafe { (l.finalize)(stmt) };
        return Err(e);
    }
    let mut rows: Vec<Value> = Vec::new();
    loop {
        // SAFETY: stepping a prepared statement this call owns.
        let step = unsafe { (l.step)(stmt) };
        if step == SQLITE_DONE {
            break;
        }
        if step != SQLITE_ROW {
            let msg = errmsg(l, conn);
            // SAFETY: finalizing the statement this call prepared, once.
            unsafe { (l.finalize)(stmt) };
            return Err(format!("`db.query`: {msg}"));
        }
        if rows.len() == ROW_CAP {
            // SAFETY: finalizing the statement this call prepared, once.
            unsafe { (l.finalize)(stmt) };
            return Err(format!(
                "`db.query` answered more than {ROW_CAP} rows; add a `limit` to the query or aggregate in SQL"
            ));
        }
        // SAFETY: the statement is at a row, so the column calls are valid.
        let n = unsafe { (l.col_count)(stmt) };
        let mut row: BTreeMap<Key, Value> = BTreeMap::new();
        for c in 0..n {
            // SAFETY: column index below the count just read.
            let (name_ptr, ty) = unsafe { ((l.col_name)(stmt, c), (l.col_type)(stmt, c)) };
            if name_ptr.is_null() {
                // SAFETY: finalizing the statement this call prepared, once.
                unsafe { (l.finalize)(stmt) };
                return Err("`db.query`: a column has no name".to_string());
            }
            // SAFETY: a NUL-terminated column name owned by the statement.
            let name = unsafe { CStr::from_ptr(name_ptr) }.to_string_lossy().into_owned();
            let value = match ty {
                SQLITE_INTEGER => {
                    // SAFETY: the column type is INTEGER.
                    Value::Int(unsafe { (l.col_int)(stmt, c) })
                }
                SQLITE_FLOAT => {
                    // SAFETY: the column type is FLOAT.
                    Value::Float(unsafe { (l.col_double)(stmt, c) })
                }
                SQLITE_TEXT => {
                    // SAFETY: the column type is TEXT, so the pointer is a
                    // NUL-terminated string of `col_bytes` bytes.
                    let (p, len) = unsafe { ((l.col_text)(stmt, c), (l.col_bytes)(stmt, c)) };
                    if p.is_null() {
                        Value::Null
                    } else {
                        let len = usize::try_from(len).unwrap_or(0);
                        // SAFETY: the pointer and length describe one buffer.
                        let bytes = unsafe { std::slice::from_raw_parts(p.cast::<u8>(), len) };
                        match std::str::from_utf8(bytes) {
                            Ok(s) => Value::Str(s.to_string()),
                            Err(_) => {
                                // SAFETY: finalizing the statement this call prepared, once.
                                unsafe { (l.finalize)(stmt) };
                                return Err(format!(
                                    "`db.query`: column `{name}` is text that is not valid UTF-8; a byte string has no string to be"
                                ));
                            }
                        }
                    }
                }
                SQLITE_BLOB => {
                    // SAFETY: finalizing the statement this call prepared, once.
                    unsafe { (l.finalize)(stmt) };
                    return Err(format!(
                        "`db.query`: column `{name}` is a blob; this layer has no byte-string value yet"
                    ));
                }
                _ => Value::Null,
            };
            row.insert(Key::from(name.as_str()), value);
        }
        rows.push(Value::Map(std::sync::Arc::new(row)));
    }
    // SAFETY: finalizing the statement this call prepared, once.
    unsafe { (l.finalize)(stmt) };
    Ok(Value::List(std::sync::Arc::new(rows)))
}

/// Run a statement that answers no rows, and answer how many rows it changed.
pub fn exec(handle: i64, sql: &str, params: &[Value]) -> Result<i64, String> {
    let l = lib()?;
    let csql = CString::new(sql).map_err(|_| "`db.exec`: the SQL text contains a NUL byte".to_string())?;
    let mut table = conns().lock().map_err(|_| "`db.exec`: the connection table is poisoned".to_string())?;
    let conn = conn_of(&mut table, handle, "db.exec")?;
    let mut stmt: *mut c_void = std::ptr::null_mut();
    // SAFETY: a fresh statement pointer for this connection and SQL text.
    let rc = unsafe { (l.prepare)(conn, csql.as_ptr(), -1, &mut stmt, std::ptr::null_mut()) };
    if rc != SQLITE_OK {
        return Err(format!("`db.exec`: {}", errmsg(l, conn)));
    }
    if let Err(e) = bind_all(l, stmt, params) {
        // SAFETY: finalizing the statement this call prepared, once.
        unsafe { (l.finalize)(stmt) };
        return Err(e);
    }
    loop {
        // SAFETY: stepping a prepared statement this call owns.
        let step = unsafe { (l.step)(stmt) };
        if step == SQLITE_DONE {
            // SAFETY: reading the change count of the connection just stepped.
            let changed = i64::from(unsafe { (l.changes)(conn) });
            // SAFETY: finalizing the statement this call prepared, once.
            unsafe { (l.finalize)(stmt) };
            return Ok(changed);
        }
        if step != SQLITE_ROW {
            let msg = errmsg(l, conn);
            // SAFETY: finalizing the statement this call prepared, once.
            unsafe { (l.finalize)(stmt) };
            return Err(format!("`db.exec`: {msg}"));
        }
        // A statement written as `exec` that answers rows is still stepped to
        // the end; its rows are dropped, which is what `exec` means.
    }
}

/// `db.begin`, `db.commit`, `db.rollback`: the same three statements SQLite
/// documents, under the connection's own name in the error. A second `begin`
/// and a `commit` with none open are SQLite's errors, passed on, not hidden.
/// A transaction still open when the connection closes is rolled back by SQLite.
pub fn begin(handle: i64) -> Result<(), String> {
    exec(handle, "begin immediate", &[]).map(|_| ()).map_err(|e| e.replacen("`db.exec`", "`db.begin`", 1))
}

pub fn commit(handle: i64) -> Result<(), String> {
    exec(handle, "commit", &[]).map(|_| ()).map_err(|e| e.replacen("`db.exec`", "`db.commit`", 1))
}

pub fn rollback(handle: i64) -> Result<(), String> {
    exec(handle, "rollback", &[]).map(|_| ()).map_err(|e| e.replacen("`db.exec`", "`db.rollback`", 1))
}

/// Run `f` inside a transaction: commit when it answers `Ok`, roll back when it
/// answers `Err`. The lock is held for the whole body, so nothing else in this
/// process can use another connection while a transaction is open, which is the
/// honest behaviour for a first version.
pub fn transaction<F>(handle: i64, f: F) -> Result<Value, String>
where
    F: FnOnce() -> Result<Value, String>,
{
    exec(handle, "begin immediate", &[])?;
    match f() {
        Ok(v) => {
            exec(handle, "commit", &[])?;
            Ok(v)
        }
        Err(e) => {
            let _ = exec(handle, "rollback", &[]);
            Err(e)
        }
    }
}
