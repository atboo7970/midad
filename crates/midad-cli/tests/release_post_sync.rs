//! `bench/release_post.py` turns a changelog section and a release manifest
//! into the release post. This runs the generator's own tests, so `cargo test`
//! covers the Python the same way `scoreboard_sync.rs` does for the scoreboard.

use std::path::PathBuf;
use std::process::Command;

/// The repository root, two levels above this crate.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn release_post_generator_tests_pass() {
    let root = root();
    let script = root.join("bench/test_release_post.py");
    if !script.exists() {
        // A packaged crate carries no `bench/`.
        return;
    }
    let out = match Command::new("python3").arg(&script).current_dir(&root).output() {
        Ok(out) => out,
        Err(err) => panic!("these tests are Python: {err}"),
    };
    assert!(
        out.status.success(),
        "bench/test_release_post.py failed\n---\n{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
