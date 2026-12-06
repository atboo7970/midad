#![allow(clippy::expect_used)]
//! SQLite through `db.*`: the capability, the binding, the row cap, and the
//! values that are supposed to be hostile.
//!
//! These run against a real database file in a temporary directory and against
//! the system SQLite library. A machine without `libsqlite3` skips them by
//! name rather than failing, because the layer's whole design is that the
//! library is optional.

use midad_core::runtime::Runtime;

fn run(src: &str) -> Result<String, String> {
    let (p, d) = midad_core::analyze(src);
    let errs: Vec<_> = d.iter().filter(|x| !x.is_warning()).collect();
    if !errs.is_empty() {
        return Err(format!("{:?}", errs.first().map(|e| e.message.clone())));
    }
    let p = p.expect("program");
    let mut rt = Runtime::new(&p).expect("runtime");
    rt.capture = Some(String::new());
    rt.vm_disabled = false;
    match rt.run_main() {
        Ok(()) => Ok(rt.capture.clone().unwrap_or_default()),
        Err(e) => Err(e.message.to_string()),
    }
}

fn dir(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("midad-db-{}-{}", std::process::id(), tag));
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn program(path: &std::path::Path, body: &str) -> String {
    format!(
        "---\nmidad: \"0.1\"\nmodule: dbt\npermissions:\n  db: [\"{}\"]\n---\n```exec\n{body}\n```\n",
        path.display()
    )
}

/// A value that is trying to be SQL stays a value: it is stored, read back
/// byte for byte, and the table it was written into still exists afterwards.
#[test]
fn a_hostile_value_round_trips_and_changes_nothing_else() {
    let p = dir("inject").join("app.db");
    let body = r#"
let conn = db.open(PATH);
db.exec(conn, "create table users (id integer primary key, email text)", []);
let hostile = "a'); drop table users; --";
db.exec(conn, "insert into users (email) values (?)", [hostile]);
db.exec(conn, "insert into users (email) values (?)", ["ada@example.com"]);
let rows = db.query(conn, "select id, email from users order by id", []);
print(str(len(rows)));
print(str(get(at(rows, 0), "email")));
let kept = db.query(conn, "select count(*) as n from users", []);
print(str(get(at(kept, 0), "n")));
db.close(conn);
"#
    .replace("PATH", &format!("\"{}\"", p.display()));
    match run(&program(&p, &body)) {
        Ok(out) => assert_eq!(out, "2\na'); drop table users; --\n2\n"),
        Err(e) if e.contains("cannot load SQLite") => eprintln!("skipped: {e}"),
        Err(e) => panic!("{e}"),
    }
}

/// Every type a parameter can be, and what comes back for each.
#[test]
fn parameters_and_columns_keep_their_types() {
    let p = dir("types").join("app.db");
    let body = r#"
let conn = db.open(PATH);
db.exec(conn, "create table t (i integer, f real, s text, b integer, n text)", []);
db.exec(conn, "insert into t (i, f, s, b, n) values (?, ?, ?, ?, ?)", [42, 1.5, "hi", true, null]);
let rows = db.query(conn, "select i, f, s, b, n from t", []);
let row = at(rows, 0);
print(type_of(get(row, "i")));
print(type_of(get(row, "f")));
print(type_of(get(row, "s")));
print(str(get(row, "i")));
print(str(is_null(get(row, "n"))));
db.close(conn);
"#
    .replace("PATH", &format!("\"{}\"", p.display()));
    match run(&program(&p, &body)) {
        Ok(out) => assert_eq!(out, "int\nfloat\nstring\n42\ntrue\n"),
        Err(e) if e.contains("cannot load SQLite") => eprintln!("skipped: {e}"),
        Err(e) => panic!("{e}"),
    }
}

/// A list or a map is refused by name instead of being stringified into SQL.
#[test]
fn a_collection_cannot_be_a_parameter() {
    let p = dir("param").join("app.db");
    let body = r#"
let conn = db.open(PATH);
db.exec(conn, "create table t (s text)", []);
db.exec(conn, "insert into t (s) values (?)", [["a", "b"]]);
db.close(conn);
"#
    .replace("PATH", &format!("\"{}\"", p.display()));
    match run(&program(&p, &body)) {
        Err(e) => assert!(e.contains("parameter 1 is a list"), "{e}"),
        Ok(out) => panic!("a list parameter was accepted: {out:?}"),
    }
}

/// A result set with no ceiling is a way to lose the process, so the ceiling
/// is an error that names itself instead of a silently truncated list.
#[test]
fn a_result_past_the_cap_is_an_error() {
    let p = dir("cap").join("app.db");
    let body = r#"
let conn = db.open(PATH);
let rows = db.query(conn, "with recursive c(x) as (select 1 union all select x + 1 from c where x < 20000) select x from c", []);
print(str(len(rows)));
db.close(conn);
"#
    .replace("PATH", &format!("\"{}\"", p.display()));
    match run(&program(&p, &body)) {
        Err(e) => assert!(e.contains("more than 10000 rows"), "{e}"),
        Ok(out) => panic!("a 20000-row result was accepted: {out:?}"),
    }
}

/// A connection is a capability: the frontmatter has to grant the file, and a
/// handle that was never opened is an error that names it.
#[test]
fn the_grant_and_the_handle_are_both_checked() {
    let p = dir("perm").join("app.db");
    let ungranted = "---\nmidad: \"0.1\"\nmodule: t\n---\n```exec\nlet c = db.open(\"/tmp/never.db\");\n```\n";
    let e = run(ungranted).expect_err("without a grant it must be refused");
    assert!(e.contains("missing `db` permission"), "{e}");

    let body = r#"
let rows = db.query(99, "select 1", []);
print("no error");
"#;
    match run(&program(&p, body)) {
        Err(e) => assert!(e.contains("connection 99 is not open"), "{e}"),
        Ok(out) => panic!("a handle that was never opened answered: {out:?}"),
    }
}

/// Review issue #8: a multi-step change (a task and its audit row) must land
/// together or not at all.
#[test]
fn a_rolled_back_transaction_leaves_nothing_and_a_committed_one_stays() {
    let p = dir("tx").join("app.db");
    let body = r#"
let conn = db.open(PATH);
db.exec(conn, "create table t (id integer primary key, s text)", []);
db.begin(conn);
db.exec(conn, "insert into t (s) values (?)", ["gone"]);
db.exec(conn, "insert into t (s) values (?)", ["gone too"]);
db.rollback(conn);
print(str(get(at(db.query(conn, "select count(*) as n from t", []), 0), "n")));
db.begin(conn);
db.exec(conn, "insert into t (s) values (?)", ["kept"]);
db.commit(conn);
print(str(get(at(db.query(conn, "select count(*) as n from t", []), 0), "n")));
db.close(conn);
"#
    .replace("PATH", &format!("\"{}\"", p.display()));
    match run(&program(&p, &body)) {
        Ok(out) => assert_eq!(out, "0\n1\n"),
        Err(e) if e.contains("cannot load SQLite") => eprintln!("skipped: {e}"),
        Err(e) => panic!("{e}"),
    }
}

#[test]
fn a_second_begin_and_a_commit_with_none_open_are_errors_not_silence() {
    let p = dir("txerr").join("app.db");
    let body = r#"
let conn = db.open(PATH);
db.begin(conn);
db.begin(conn);
"#
    .replace("PATH", &format!("\"{}\"", p.display()));
    match run(&program(&p, &body)) {
        Ok(out) => panic!("a nested begin must fail, got {out:?}"),
        Err(e) if e.contains("cannot load SQLite") => eprintln!("skipped: {e}"),
        Err(e) => assert!(e.contains("db.begin") && e.contains("transaction"), "{e}"),
    }
    let body = r#"
let conn = db.open(PATH);
db.commit(conn);
"#
    .replace("PATH", &format!("\"{}\"", p.display()));
    match run(&program(&p, &body)) {
        Ok(out) => panic!("a commit with no transaction must fail, got {out:?}"),
        Err(e) if e.contains("cannot load SQLite") => eprintln!("skipped: {e}"),
        Err(e) => assert!(e.contains("db.commit") && e.contains("transaction"), "{e}"),
    }
}

/// A `db` grant names one database file. `ATTACH` opens a second one at any path
/// the process can reach, which is a file the permission block never named, so
/// the connection refuses it however the SQL spells it.
#[test]
fn attach_and_detach_are_refused() {
    let d = dir("attach");
    let p = d.join("app.db");
    let other = d.join("elsewhere.db");
    let body = format!(
        r#"
let conn = db.open("{}");
db.exec(conn, "ATTACH DATABASE '{}' AS e", []);
"#,
        p.display(),
        other.display()
    );
    match run(&program(&p, &body)) {
        Ok(out) => panic!("attach must be refused, got {out:?}"),
        Err(e) if e.contains("cannot load SQLite") => eprintln!("skipped: {e}"),
        Err(e) => assert!(e.to_lowercase().contains("not authorized"), "{e}"),
    }
    assert!(!other.exists(), "the refused ATTACH must not have created a database");
}

/// The granted path is a slot, not a string: a symlink planted at it is refused
/// instead of opening whatever it points at.
#[test]
fn a_symlink_at_a_granted_database_is_refused() {
    let d = dir("dblink");
    let real = d.join("real.db");
    std::fs::write(&real, b"").expect("write");
    let granted = d.join("app.db");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&real, &granted).expect("symlink");
    let body = format!("let conn = db.open(\"{}\");\nprint(\"opened\");\n", granted.display());
    match run(&program(&granted, &body)) {
        Ok(out) => panic!("a symlinked grant must be refused, got {out:?}"),
        Err(e) if e.contains("cannot load SQLite") => eprintln!("skipped: {e}"),
        Err(e) => assert!(e.contains("missing `db` permission"), "{e}"),
    }
}

/// A dangling symlink inside a granted database directory is the same hole one
/// level down: the link has no target to resolve, so the path stays inside the
/// grant as text and SQLite creates the database wherever the link points.
#[cfg(unix)]
#[test]
fn a_dangling_symlink_inside_a_db_directory_cannot_carry_a_database_out() {
    let d = dir("dbdangling");
    let granted = d.join("granted");
    std::fs::create_dir_all(&granted).expect("mkdir");
    let outside = d.join("outside");
    std::fs::create_dir_all(&outside).expect("mkdir");
    let planted = outside.join("secret.db");
    let link = granted.join("app.db");
    std::os::unix::fs::symlink(&planted, &link).expect("symlink");
    let body = format!("let conn = db.open(\"{}\");\nprint(\"opened\");\n", link.display());
    let src = format!(
        "---\nmidad: \"0.1\"\nmodule: dbt\npermissions:\n  db: [\"{}/\"]\n---\n```exec\n{body}\n```\n",
        granted.display()
    );
    let r = run(&src);
    assert!(
        !planted.exists(),
        "a dangling symlink created a database outside the grant: {r:?}"
    );
    match r {
        Ok(out) => panic!("a dangling symlink must be refused, got {out:?}"),
        Err(e) if e.contains("cannot load SQLite") => eprintln!("skipped: {e}"),
        Err(e) => assert!(e.contains("missing `db` permission"), "{e}"),
    }
}

/// The other direction of the same rule: `./data/app.db` and `data/app.db` are
/// one file, so a grant written one way covers a call written the other.
#[test]
fn a_dot_slash_path_is_the_granted_file() {
    let grant = vec!["data/app.db".to_string()];
    // No program directory: both sides anchor to the working directory, which is
    // what a string source in a test has always used.
    let cwd = std::path::Path::new("");
    assert!(midad_core::check::perm_ok("db", &grant, "./data/app.db", cwd));
    assert!(midad_core::check::perm_ok("db", &grant, "data/app.db", cwd));
    assert!(!midad_core::check::perm_ok("db", &grant, "data/other.db", cwd));
}
