use std::fs;
use std::path::{Path, PathBuf};

const MAX_LINES: usize = 500;
const PURE_CRATES: &[&str] = &[
    "mako-core",
    "mako-theme",
    "mako-glass",
    "mako-ui",
    "mako-render-cpu",
    "mako-test",
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("mako-core lives under <workspace>/crates/mako-core")
        .to_path_buf()
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path
                .file_name()
                .is_some_and(|n| n == "target" || n == ".git")
            {
                continue;
            }
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_rust_file_exceeds_max_line_cap() {
    let root = workspace_root();
    let mut files = Vec::new();
    collect_rs_files(&root, &mut files);
    assert!(!files.is_empty(), "expected Rust source files in workspace");

    let mut violations = Vec::new();
    for file in files {
        let content = fs::read_to_string(&file).expect("read .rs file");
        let count = content.lines().count();
        if count > MAX_LINES {
            violations.push(format!("{} ({count} lines > {MAX_LINES})", file.display()));
        }
    }
    assert!(
        violations.is_empty(),
        "Files exceeding {MAX_LINES}-line limit:\n{}",
        violations.join("\n")
    );
}

#[test]
fn pure_crates_forbid_unsafe_code() {
    let root = workspace_root();
    let mut missing = Vec::new();
    for crate_name in PURE_CRATES {
        let lib_rs = root
            .join("crates")
            .join(crate_name)
            .join("src")
            .join("lib.rs");
        if lib_rs.exists() {
            let content = fs::read_to_string(&lib_rs).expect("read lib.rs");
            if !content.contains("#![forbid(unsafe_code)]") {
                missing.push(lib_rs.display().to_string());
            }
        } else {
            missing.push(format!("{} (missing)", lib_rs.display()));
        }
    }
    assert!(
        missing.is_empty(),
        "Pure crates missing #![forbid(unsafe_code)]:\n{}",
        missing.join("\n")
    );
}
