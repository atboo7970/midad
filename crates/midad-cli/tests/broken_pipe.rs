//! A closed stdout ends the output, it does not panic.
//!
//! `midad run prog.md | head -2` used to panic in `println!` when the reader
//! went away ("failed printing to stdout: Broken pipe", exit 101). A program
//! whose consumer exits early now stops printing and finishes quietly, and any
//! state it still has to flush at exit survives.
#![allow(clippy::expect_used)]

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

/// A program that keeps printing long enough for the reader to go away.
const CHATTY: &str = r#"---
midad: "0.1"
module: chatty
---

```exec
let i = 0;
while (i < 200000) {
  print("line " + str(i));
  i = i + 1;
}
```
"#;

#[test]
fn a_closed_stdout_ends_the_output_without_a_panic() {
    let path = std::env::temp_dir().join("midad_broken_pipe.md");
    std::fs::write(&path, CHATTY).expect("write the program");

    let mut child = Command::new(env!("CARGO_BIN_EXE_midad"))
        .arg("run")
        .arg(&path)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("run midad");

    // Read one line, then drop the reader: this is what `head -2` does.
    let mut out = BufReader::new(child.stdout.take().expect("stdout"));
    let mut line = String::new();
    out.read_line(&mut line).expect("first line");
    assert!(line.starts_with("line "), "unexpected first line: {line:?}");
    drop(out);

    let status = child.wait().expect("wait");
    let mut err = String::new();
    {
        use std::io::Read;
        child.stderr.take().expect("stderr").read_to_string(&mut err).expect("read stderr");
    }
    assert!(!err.contains("panicked"), "the runtime panicked: {err}");
    assert!(status.success(), "exit status {status:?}, stderr: {err}");
}
