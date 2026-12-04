//! `midad vendor`: copy a library's files into a project, and remember what was
//! copied.
//!
//! midad has no package manager, so using a library means copying its files
//! into your project. That is fine until the copy drifts: the library gets a fix,
//! your copy does not, and nothing tells you. `midad vendor` writes a small
//! manifest next to the copied files and `midad check` reads it back, so a
//! vendored copy that no longer matches what was vendored is a warning rather
//! than a silent difference.
//!
//! This is a fingerprint, not a signature: FNV-1a over the file's bytes. It
//! catches accidental drift, which is the whole job; it does not defend against
//! anyone who wants to forge it.

use std::path::{Path, PathBuf};

/// The manifest written into a vendored directory.
pub const MANIFEST: &str = ".vendor";

/// FNV-1a, 64-bit. Small, dependency-free, and good enough to notice that a
/// file changed.
fn fingerprint(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn fingerprint_file(path: &Path) -> Result<u64, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Ok(fingerprint(&bytes))
}

/// Where `midad vendor <src>` puts the copy when `--into` is not given:
/// `lib/<name of src>`.
fn default_into(src: &Path) -> PathBuf {
    let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "lib".to_string());
    PathBuf::from("lib").join(name)
}

/// Copy every `.md` file from `src` into `into`, then write the manifest.
///
/// Flat, not recursive: a library is a directory of files that import each
/// other by relative path, and a nested copy would silently change those paths.
pub fn vendor(src: &str, into: Option<&str>) -> Result<String, String> {
    let src_path = Path::new(src);
    if !src_path.is_dir() {
        return Err(format!("{src}: not a directory"));
    }
    let target = match into {
        Some(d) => PathBuf::from(d),
        None => default_into(src_path),
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(src_path)
        .map_err(|e| format!("cannot read {src}: {e}"))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x == "md"))
        .collect();
    files.sort();
    if files.is_empty() {
        return Err(format!("{src}: no .md files to vendor"));
    }
    std::fs::create_dir_all(&target).map_err(|e| format!("cannot create {}: {e}", target.display()))?;
    let mut manifest = String::from("# written by `midad vendor`; do not edit\n");
    manifest.push_str(&format!("source: {src}\n"));
    for f in &files {
        let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let bytes = std::fs::read(f).map_err(|e| format!("cannot read {}: {e}", f.display()))?;
        let out = target.join(&name);
        std::fs::write(&out, &bytes).map_err(|e| format!("cannot write {}: {e}", out.display()))?;
        manifest.push_str(&format!("{:016x}  {name}\n", fingerprint(&bytes)));
    }
    let manifest_path = target.join(MANIFEST);
    std::fs::write(&manifest_path, manifest).map_err(|e| format!("cannot write {}: {e}", manifest_path.display()))?;
    let n = files.len();
    let files_word = if n == 1 { "file" } else { "files" };
    Ok(format!("{n} {files_word} vendored into {} from {src}", target.display()))
}

/// Every vendored directory under `root` whose copy no longer matches its
/// manifest. One string per problem, ready to print as a warning.
pub fn drift(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name();
            if p.is_dir() {
                // `.git` is never a project, and `target` is a build directory
                // that can be enormous.
                if name != ".git" && name != "target" && name != "node_modules" {
                    stack.push(p);
                }
                continue;
            }
            if name != MANIFEST {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&p) else { continue };
            let mut source = String::from("(unknown)");
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some(s) = line.strip_prefix("source:") {
                    source = s.trim().to_string();
                    continue;
                }
                let mut parts = line.split_whitespace();
                let (Some(hex), Some(file)) = (parts.next(), parts.next()) else { continue };
                let Ok(want) = u64::from_str_radix(hex, 16) else { continue };
                let path = dir.join(file);
                let where_ = dir.display();
                match fingerprint_file(&path) {
                    Ok(got) if got == want => {}
                    Ok(_) => out.push(format!(
                        "{where_}/{file} has changed since it was vendored from {source}: run `midad vendor {source}` to refresh it, or delete {where_}/{MANIFEST} if you meant to fork it"
                    )),
                    Err(_) => out.push(format!("{where_}/{file} is listed in {where_}/{MANIFEST} but is missing")),
                }
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("midad-vendor-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("temp dir");
        d
    }

    #[test]
    fn vendor_copies_and_drift_notices_a_changed_copy() {
        let root = scratch("copy");
        let lib = root.join("midad-web");
        std::fs::create_dir_all(&lib).expect("lib");
        std::fs::write(lib.join("view.md"), "one\n").expect("write");
        std::fs::write(lib.join("notes.txt"), "not markdown\n").expect("write");
        let into = root.join("app/lib/web");

        let src = lib.to_str().expect("utf8");
        let msg = vendor(src, Some(into.to_str().expect("utf8"))).expect("vendor");
        assert!(msg.starts_with("1 file vendored"), "{msg}");
        assert!(into.join("view.md").exists());
        assert!(!into.join("notes.txt").exists(), "only .md files are vendored");
        assert!(drift(&root).is_empty(), "a fresh copy is not drift");

        std::fs::write(into.join("view.md"), "edited\n").expect("write");
        let d = drift(&root);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(d[0].contains("view.md has changed since it was vendored"), "{d:?}");
    }

    #[test]
    fn a_missing_vendored_file_is_reported() {
        let root = scratch("missing");
        let lib = root.join("lib-src");
        std::fs::create_dir_all(&lib).expect("lib");
        std::fs::write(lib.join("a.md"), "a\n").expect("write");
        let into = root.join("app/lib");
        vendor(lib.to_str().expect("utf8"), Some(into.to_str().expect("utf8"))).expect("vendor");
        std::fs::remove_file(into.join("a.md")).expect("remove");
        let d = drift(&root);
        assert_eq!(d.len(), 1, "{d:?}");
        assert!(d[0].contains("is missing"), "{d:?}");
    }

    #[test]
    fn the_same_bytes_give_the_same_fingerprint() {
        assert_eq!(fingerprint(b"abc"), fingerprint(b"abc"));
        assert_ne!(fingerprint(b"abc"), fingerprint(b"abd"));
    }
}
