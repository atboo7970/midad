#![allow(clippy::expect_used)]
//! Directory grants: `fs_read: ["data/"]` allows everything under `data/` and
//! nothing outside it, decided on canonical paths at run time so `..` and
//! symlinks cannot widen it. An exact grant names one file and is decided the
//! same way: a symlink standing at the granted path is refused rather than
//! followed, and `*` still covers everything.
use midad_core::runtime::Runtime;
use std::path::PathBuf;

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("midad-fsgrants-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("data/sub")).expect("mkdir");
    std::fs::write(d.join("data/in.txt"), "inside").expect("w");
    std::fs::write(d.join("data/sub/deep.txt"), "deep").expect("w");
    std::fs::write(d.join("secret.txt"), "secret").expect("w");
    d
}

fn program(read: &str, write: &str, exec: &str) -> String {
    format!("---\nmidad: \"0.1\"\nmodule: t\npermissions:\n  fs_read: [{read}]\n  fs_write: [{write}]\n---\n```exec\n{exec}\n```\n")
}

fn run(src: &str) -> Result<String, String> {
    let (p, d) = midad_core::analyze(src);
    let errs: Vec<_> = d.iter().filter(|x| !x.is_warning()).map(|x| x.message.clone()).collect();
    if !errs.is_empty() {
        return Err(format!("check: {errs:?}"));
    }
    let p = p.expect("program");
    let mut rt = Runtime::new(&p).expect("runtime");
    rt.capture = Some(String::new());
    match rt.run_main() {
        Ok(()) => Ok(rt.capture.clone().unwrap_or_default()),
        Err(e) => Err(e.message.to_string()),
    }
}

/// A read through a computed path, so the checker cannot decide it and the
/// runtime has to.
fn read_at(d: &std::path::Path, grant: &str, rel: &str) -> Result<String, String> {
    let base = d.to_str().expect("utf8");
    let g = format!("\"{base}/{grant}\"");
    run(&program(&g, "", &format!("let p = \"{base}/\" + \"{rel}\";\nprint(unwrap_or(read_file(p), \"NONE\"));")))
}

#[test]
fn a_directory_grant_allows_files_under_it() {
    let d = scratch("under");
    assert_eq!(read_at(&d, "data/", "data/in.txt").as_deref(), Ok("inside\n"));
    assert_eq!(read_at(&d, "data/", "data/sub/deep.txt").as_deref(), Ok("deep\n"));
    assert_eq!(read_at(&d, "data/**", "data/in.txt").as_deref(), Ok("inside\n"));
}

#[test]
fn dot_dot_cannot_leave_the_directory() {
    let d = scratch("dots");
    let e = read_at(&d, "data/", "data/../secret.txt").expect_err("must be denied");
    assert!(e.contains("denied"), "{e}");
    let e = read_at(&d, "data/", "data/sub/../../secret.txt").expect_err("must be denied");
    assert!(e.contains("denied"), "{e}");
}

#[test]
fn a_sibling_with_the_same_prefix_is_not_inside() {
    let d = scratch("prefix");
    std::fs::create_dir_all(d.join("data2")).expect("mkdir");
    std::fs::write(d.join("data2/x.txt"), "x").expect("w");
    let e = read_at(&d, "data/", "data2/x.txt").expect_err("must be denied");
    assert!(e.contains("denied"), "{e}");
}

#[cfg(unix)]
#[test]
fn a_symlink_out_of_the_directory_is_refused() {
    let d = scratch("link");
    std::os::unix::fs::symlink(d.join("secret.txt"), d.join("data/link.txt")).expect("symlink");
    let e = read_at(&d, "data/", "data/link.txt").expect_err("must be denied");
    assert!(e.contains("denied"), "{e}");
    std::os::unix::fs::symlink(&d, d.join("data/up")).expect("symlink");
    let e = read_at(&d, "data/", "data/up/secret.txt").expect_err("must be denied");
    assert!(e.contains("denied"), "{e}");
}

#[test]
fn a_missing_file_inside_the_directory_is_none_not_a_denial() {
    let d = scratch("missing");
    // the parent resolves inside the grant, so this is the ordinary "no such file"
    assert_eq!(read_at(&d, "data/", "data/nope.txt").as_deref(), Ok("NONE\n"));
}

#[test]
fn writes_work_inside_and_never_outside() {
    let d = scratch("write");
    let base = d.to_str().expect("utf8");
    let g = format!("\"{base}/data/\"");
    let ok = run(&program("", &g, &format!("let p = \"{base}/\" + \"data/new.txt\";\nprint(write_file(p, \"hi\"));")));
    assert_eq!(ok.as_deref(), Ok("true\n"));
    assert_eq!(std::fs::read_to_string(d.join("data/new.txt")).expect("read"), "hi");
    for rel in ["data/../evil.txt", "evil.txt", "data/nodir/evil.txt"] {
        let r = run(&program("", &g, &format!("let p = \"{base}/\" + \"{rel}\";\nprint(write_file(p, \"x\"));")));
        match r {
            Err(e) => assert!(e.contains("denied"), "{rel}: {e}"),
            Ok(o) => assert_eq!(o, "false\n", "{rel}"),
        }
        assert!(!d.join("evil.txt").exists(), "{rel}");
    }
}

#[test]
fn the_checker_decides_literal_paths_by_text() {
    let d = scratch("check");
    let base = d.to_str().expect("utf8");
    let g = format!("\"{base}/data/\"");
    let inside = run(&program(&g, "", &format!("print(unwrap_or(read_file(\"{base}/data/in.txt\"), \"NONE\"));")));
    assert_eq!(inside.as_deref(), Ok("inside\n"));
    for lit in [format!("{base}/secret.txt"), format!("{base}/data/../secret.txt")] {
        let e = run(&program(&g, "", &format!("print(unwrap_or(read_file(\"{lit}\"), \"NONE\"));"))).expect_err("checker must refuse");
        assert!(e.contains("E0300") || e.contains("not permitted"), "{lit}: {e}");
    }
}

#[test]
fn exact_and_wildcard_grants_keep_their_meaning() {
    let d = scratch("old");
    let base = d.to_str().expect("utf8");
    let exact = format!("\"{base}/secret.txt\"");
    // an exact grant covers the literal path it names, and a computed path still
    // needs `*` or a directory grant, as before
    let r = run(&program(&exact, "", &format!("print(unwrap_or(read_file(\"{base}/secret.txt\"), \"NONE\"));")));
    assert_eq!(r.as_deref(), Ok("secret\n"));
    let e = run(&program(&exact, "", &format!("let p = \"{base}/\" + \"secret.txt\";\nprint(unwrap_or(read_file(p), \"NONE\"));"))).expect_err("computed needs more");
    assert!(e.contains("computed target"), "{e}");
    let r = run(&program("\"*\"", "", &format!("let p = \"{base}/\" + \"secret.txt\";\nprint(unwrap_or(read_file(p), \"NONE\"));")));
    assert_eq!(r.as_deref(), Ok("secret\n"));
}

/// A symlink at the granted path must not read or write what it points at. The
/// grant names a slot, not whatever a link later puts there. The target is a
/// literal, which is the case the checker passes on text and the runtime has to
/// decide again.
#[cfg(unix)]
#[test]
fn a_symlink_at_the_granted_path_is_refused() {
    let d = scratch("symlink");
    let link = d.join("link.txt");
    std::os::unix::fs::symlink(d.join("secret.txt"), &link).expect("symlink");
    let base = d.to_str().expect("utf8");
    let grant = format!("\"{base}/link.txt\"");
    let read = format!("print(unwrap_or(read_file(\"{base}/link.txt\"), \"NONE\"));");
    let e = run(&program(&grant, &grant, &read)).expect_err("a symlinked grant must be denied");
    assert!(e.contains("denied"), "{e}");
    let write = format!("print(str(write_file(\"{base}/link.txt\", \"x\")));");
    let e = run(&program(&grant, &grant, &write)).expect_err("a symlinked grant must be denied");
    assert!(e.contains("denied"), "{e}");
    let real = format!("\"{base}/secret.txt\"");
    let ok = format!("print(unwrap_or(read_file(\"{base}/secret.txt\"), \"NONE\"));");
    assert_eq!(run(&program(&real, "", &ok)).as_deref(), Ok("secret\n"));
}

/// An exact grant still covers a file that does not exist yet, which is the
/// ordinary "write this output file" case.
#[test]
fn an_exact_grant_writes_a_file_that_does_not_exist_yet() {
    let d = scratch("newwrite");
    let base = d.to_str().expect("utf8");
    let grant = format!("\"{base}/new.txt\"");
    let exec = format!("print(str(write_file(\"{base}/new.txt\", \"hi\")));");
    assert_eq!(run(&program("", &grant, &exec)).as_deref(), Ok("true\n"));
    assert_eq!(std::fs::read_to_string(d.join("new.txt")).expect("read back"), "hi");
}

/// A grant names a directory. A symlink standing at that name would rewrite the
/// grant to cover whatever tree it points at, so it is refused: the grant only
/// ever covers a real subdirectory. A grant under a symlinked *parent* still
/// works, which is what resolving both sides buys.
#[test]
fn a_directory_grant_that_is_a_symlink_covers_nothing() {
    let d = scratch("dirlink");
    let outside = d.join("outside");
    std::fs::create_dir_all(&outside).expect("mkdir");
    std::fs::write(outside.join("secret.txt"), "OUTSIDE").expect("w");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, d.join("linked")).expect("symlink");
    let err = read_at(&d, "linked/", "linked/secret.txt")
        .expect_err("a directory grant that is a symlink must be refused");
    assert!(err.contains("denied"), "{err}");
    assert_eq!(read_at(&d, "data/", "data/in.txt").as_deref(), Ok("inside\n"));
}
