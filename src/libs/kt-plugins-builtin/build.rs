//! The version of every family crate's plugins in the keys of the frames and mixes kept on disk (project-cache-folder
//! D1b): the hash of the crate's source, and beside it the stored references that hold each kind (determinism-relaxed
//! D4), so an edit and a re-store both move it. Nobody has to move it by hand, so nobody can forget.

use std::path::{Path, PathBuf};

include!("../kt-time/src/refver.rs");

/// Every file under `dir` (the build reruns when one changes).
fn watch(dir: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    for e in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
        if e.is_dir() {
            watch(&e);
        } else {
            println!("cargo:rerun-if-changed={}", e.display());
        }
    }
}

fn main() {
    let libs = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let root = libs.join("../plugins");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut crates: Vec<PathBuf> = std::fs::read_dir(&root)
        .expect("src/plugins")
        .map(|e| e.unwrap().path())
        .filter(|p| p.join("src").is_dir())
        .collect();
    crates.sort();
    let mut text = String::from("const SOURCES: &[(&str, u64)] = &[\n");
    for c in crates {
        watch(&c.join("src"));
        let h = source_version(&c.join("src"));
        text.push_str(&format!("    ({:?}, 0x{h:016x}),\n", c.file_name().unwrap().to_string_lossy()));
    }
    text.push_str("];\n");
    text.push_str("/// (folder, file, its version) of every stored reference a kind can be held by.\nconst REFS: &[(&str, &str, u64)] = &[\n");
    let mut gpu = Vec::new();
    for dir in ["kt-engine", "kt-media", "kt-gpu"] {
        let refs = libs.join(dir).join("references");
        println!("cargo:rerun-if-changed={}", refs.display());
        for (name, path) in references_in(&refs) {
            println!("cargo:rerun-if-changed={}", path.display());
            let v = file_version(&name, &std::fs::read(&path).unwrap());
            if dir == "kt-gpu" {
                gpu.push((name, v));
            } else {
                text.push_str(&format!("    ({dir:?}, {name:?}, 0x{v:016x}),\n"));
            }
        }
    }
    text.push_str("];\n");
    let g = set_version(gpu.iter().map(|(n, v)| (n.as_str(), *v)));
    text.push_str(&format!("/// The stored frames of the device's passes (kt-gpu): every video kind and transition is held by them.\nconst GPU_REFS: u64 = 0x{g:016x};\n"));
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("sources.rs"), text).unwrap();
}
