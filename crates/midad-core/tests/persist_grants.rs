#![allow(clippy::expect_used)]
//! `persist:` is a file the program reads at startup and rewrites after a run,
//! and it is covered by `fs_read`/`fs_write` (E0304). Those grants are decided
//! on slots, not on text, so a symlink standing at the persisted path or at the
//! temporary file `persist()` writes next to it must not carry the read or the
//! write anywhere else.
use midad_core::runtime::Runtime;
use std::path::PathBuf;

fn scratch(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("midad-persist-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("outside")).expect("mkdir");
    d
}

fn program(d: &std::path::Path, exec: &str) -> String {
    let base = d.to_str().expect("utf8");
    format!(
        "---\nmidad: \"0.1\"\nmodule: pt\npersist: \"{base}/state.json\"\npermissions:\n  fs_read: [\"{base}/state.json\"]\n  fs_write: [\"{base}/state.json\"]\n---\n```state\ncount: number = 0\n```\n```exec\n{exec}\n```\n"
    )
}

fn run(src: &str) -> Result<String, String> {
    let (p, d) = midad_core::analyze(src);
    let errs: Vec<_> = d.iter().filter(|x| !x.is_warning()).map(|x| x.message.clone()).collect();
    if !errs.is_empty() {
        return Err(format!("check: {errs:?}"));
    }
    let p = p.expect("program");
    let mut rt = match Runtime::new(&p) {
        Ok(rt) => rt,
        Err(e) => return Err(e.message.to_string()),
    };
    rt.capture = Some(String::new());
    match rt.run_main() {
        Ok(()) => Ok(rt.capture.clone().unwrap_or_default()),
        Err(e) => Err(e.message.to_string()),
    }
}

/// A symlink at the persisted path must not be followed on load: the grant names
/// the slot, and the file the link points at is not the file it names.
#[cfg(unix)]
#[test]
fn a_symlink_at_the_persisted_path_is_not_loaded() {
    let d = scratch("load");
    let secret = d.join("outside/secret.json");
    std::fs::write(&secret, "{\"count\": 999}").expect("write");
    std::os::unix::fs::symlink(&secret, d.join("state.json")).expect("symlink");
    let r = run(&program(&d, "print(count);"));
    match r {
        Err(e) => assert!(e.contains("denied"), "a symlinked persist path must be denied: {e}"),
        Ok(out) => assert_eq!(out, "0\n", "state was loaded through a symlink: {out:?}"),
    }
}

/// `persist()` writes `<path>.tmp` and renames it over the target. That
/// temporary name is not the granted one, so a symlink standing at it must not
/// carry the write outside the grant.
#[cfg(unix)]
#[test]
fn persist_does_not_write_through_a_symlink_at_the_temporary_path() {
    let d = scratch("tmp");
    std::fs::write(d.join("state.json"), "{\"count\": 5}").expect("write");
    let planted = d.join("outside/planted.json");
    std::os::unix::fs::symlink(&planted, d.join("state.json.tmp")).expect("symlink");
    let r = run(&program(&d, "count = count + 1;\nprint(count);"));
    assert!(
        !planted.exists(),
        "persist wrote through a symlink at the temporary path: {r:?}"
    );
    let after = std::fs::read_to_string(d.join("state.json")).unwrap_or_default();
    assert!(
        r.is_err() || r.as_deref() == Ok("6\n"),
        "the run should persist normally or refuse, got {r:?}"
    );
    assert!(
        r.is_err() || after.contains("6"),
        "the run neither persisted nor refused: {r:?} {after:?}"
    );
}
