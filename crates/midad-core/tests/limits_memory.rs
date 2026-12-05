#![allow(clippy::expect_used)]
//! Fuel and the deadline bound CPU, not memory. Before these caps, forty
//! `s = s + s` steps were killed by the OS (reproduced on `3a45e02`, exit 137
//! under `ulimit -v`); now they are a runtime error a program can see.

use midad_core::runtime::Runtime;

fn run(exec: &str) -> Result<String, String> {
    let src = format!("---\nmidad: \"0.1\"\nmodule: t\n---\n```exec\n{exec}\n```\n");
    let (p, d) = midad_core::analyze(&src);
    assert!(d.iter().all(|x| x.is_warning()), "{:?}", d.iter().map(|x| x.message.clone()).collect::<Vec<_>>());
    let p = p.expect("program");
    let mut rt = Runtime::new(&p).expect("runtime");
    rt.capture = Some(String::new());
    match rt.run_main() {
        Ok(()) => Ok(rt.capture.clone().unwrap_or_default()),
        Err(e) => Err(e.message.to_string()),
    }
}

#[test]
fn doubling_a_string_stops_at_the_limit() {
    let err = run("let s = \"xxxxxxxxxxxxxxxx\";\nlet i = 0;\nwhile i < 40 {\n  s = s + s;\n  i = i + 1;\n}\nprint(len(s));").expect_err("must fail");
    assert!(err.contains("string would exceed"), "{err}");
}

#[test]
fn a_string_under_the_limit_still_builds() {
    let out = run("let s = \"xxxxxxxxxxxxxxxx\";\nlet i = 0;\nwhile i < 20 {\n  s = s + s;\n  i = i + 1;\n}\nprint(len(s));").expect("run");
    assert_eq!(out.trim(), (16usize << 20).to_string());
}

#[test]
fn replace_that_would_blow_up_is_refused() {
    let err = run("let s = \"aaaaaaaaaaaaaaaa\";\nlet i = 0;\nwhile i < 20 {\n  s = s + s;\n  i = i + 1;\n}\nlet t = replace(s, \"a\", \"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\");\nprint(len(t));").expect_err("must fail");
    assert!(err.contains("string would exceed"), "{err}");
}

#[test]
fn a_list_stops_growing_at_the_limit() {
    let err = run("let xs = [];\nlet i = 0;\nwhile i < 5000000 {\n  push(xs, i);\n  i = i + 1;\n}\nprint(len(xs));").expect_err("must fail");
    assert!(err.contains("list would exceed"), "{err}");
}

/// A program with a `permissions:` block, so the file builtins are reachable.
fn run_perm(perms: &str, exec: &str) -> Result<String, String> {
    let src = format!("---\nmidad: \"0.1\"\nmodule: t\npermissions:\n{perms}---\n```exec\n{exec}\n```\n");
    let (p, d) = midad_core::analyze(&src);
    assert!(d.iter().all(|x| x.is_warning()), "{:?}", d.iter().map(|x| x.message.clone()).collect::<Vec<_>>());
    let p = p.expect("program");
    let mut rt = Runtime::new(&p).expect("runtime");
    rt.capture = Some(String::new());
    match rt.run_main() {
        Ok(()) => Ok(rt.capture.clone().unwrap_or_default()),
        Err(e) => Err(e.message.to_string()),
    }
}

fn cap_scratch(tag: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("midad-cap-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("mkdir");
    d
}

/// A file over the 16 MiB cap is a named runtime error, not an allocation the
/// OS has to kill. The file is sparse, so the test does not write 64 MiB.
#[test]
fn reading_a_file_over_the_cap_is_a_named_error() {
    let d = cap_scratch("read");
    let big = d.join("big.txt");
    let f = std::fs::File::create(&big).expect("create");
    f.set_len(64 * 1024 * 1024).expect("sparse");
    drop(f);
    let base = d.to_str().expect("utf8");
    let perms = format!("  fs_read: [\"{base}/big.txt\"]\n");
    let exec = format!("print(unwrap_or(read_file(\"{base}/big.txt\"), \"NONE\"));");
    let e = run_perm(&perms, &exec).expect_err("must refuse");
    assert!(e.contains("16 MiB"), "{e}");
    assert!(e.contains("read_file"), "{e}");
}

/// A file under the cap still reads, so the cap is a ceiling and not a switch.
#[test]
fn a_file_under_the_cap_still_reads() {
    let d = cap_scratch("small");
    std::fs::write(d.join("small.txt"), "hi").expect("w");
    let base = d.to_str().expect("utf8");
    let perms = format!("  fs_read: [\"{base}/small.txt\"]\n");
    let exec = format!("print(unwrap_or(read_file(\"{base}/small.txt\"), \"NONE\"));");
    assert_eq!(run_perm(&perms, &exec).as_deref(), Ok("hi\n"));
}

/// Writing more than the cap is refused before the file is touched. The string
/// is built by doubling, so the test does not carry a 33 MiB literal.
#[test]
fn writing_more_than_the_cap_is_a_named_error() {
    let d = cap_scratch("write");
    let base = d.to_str().expect("utf8");
    let perms = format!("  fs_write: [\"{base}/out.txt\"]\n");
    let exec = format!(
        "let s = \"{}\";\nlet i = 0;\nwhile i < 19 {{\n  s = s + s;\n  i = i + 1;\n}}\nprint(str(write_file(\"{base}/out.txt\", s)));",
        "x".repeat(64)
    );
    let e = run_perm(&perms, &exec).expect_err("must refuse");
    assert!(e.contains("16 MiB"), "{e}");
    assert!(!d.join("out.txt").exists(), "nothing may be written");
}
