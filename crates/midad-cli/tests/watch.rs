#![allow(clippy::expect_used)]
//! `midad run --watch` re-runs the program when a file next to it changes.
//!
//! The watcher is a supervisor: it spawns `midad run` as a child, so a program
//! that exits or serves HTTP does not take it down. That is what this checks:
//! the first run happens, an edit produces a second run, and the watcher is
//! still alive in between.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_midad")
}

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("midad-watch-{}-{}", std::process::id(), tag));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn program(word: &str) -> String {
    format!("---\nmidad: \"0.1\"\nmodule: t\n---\n\n```exec\nprint(\"{word}\");\n```\n")
}

fn wait_for(path: &Path, needle: &str, within: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < within {
        if let Ok(text) = std::fs::read_to_string(path) {
            if text.contains(needle) {
                return true;
            }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn an_edit_runs_the_program_again() {
    let d = tmp("edit");
    let file = d.join("main.md");
    std::fs::write(&file, program("one")).expect("write");
    let out_path = d.join("out.txt");
    let out = std::fs::File::create(&out_path).expect("create");
    let child = Command::new(bin())
        .arg("run")
        .arg(&file)
        .arg("--watch")
        .stdout(Stdio::from(out))
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn");
    let _guard = Guard(child);

    assert!(wait_for(&out_path, "one", Duration::from_secs(10)), "the first run happened");

    let mut f = std::fs::OpenOptions::new().append(true).open(&file).expect("open");
    std::fs::write(&file, program("two")).expect("rewrite");
    let _ = f.flush();

    assert!(
        wait_for(&out_path, "two", Duration::from_secs(10)),
        "the edit was noticed and the program ran again: {:?}",
        std::fs::read_to_string(&out_path)
    );
}

#[test]
fn a_broken_program_does_not_stop_the_watcher() {
    let d = tmp("broken");
    let file = d.join("main.md");
    // `y` is undefined, so the first run refuses; the watcher has to stay alive
    // for the fix to be picked up.
    std::fs::write(&file, "---\nmidad: \"0.1\"\nmodule: t\n---\n\n```exec\nprint(y);\n```\n").expect("write");
    let out_path = d.join("out.txt");
    let err_path = d.join("err.txt");
    let child = Command::new(bin())
        .arg("run")
        .arg(&file)
        .arg("--watch")
        .stdout(Stdio::from(std::fs::File::create(&out_path).expect("create")))
        .stderr(Stdio::from(std::fs::File::create(&err_path).expect("create")))
        .spawn()
        .expect("spawn");
    let _guard = Guard(child);

    assert!(wait_for(&err_path, "E0241", Duration::from_secs(10)), "the error was reported");
    std::fs::write(&file, program("fixed")).expect("rewrite");
    assert!(
        wait_for(&out_path, "fixed", Duration::from_secs(10)),
        "the fixed program ran: {:?}",
        std::fs::read_to_string(&out_path)
    );
}
