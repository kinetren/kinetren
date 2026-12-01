//! The reference version of every built-in kind (determinism-relaxed D4): what names a plugin in the salts of the
//! frames and mixes kept on disk. It is the hash of the stored references that hold the kind, not of its source: an edit
//! within the kind's class keeps what was kept, a re-stored reference (a change that left the class) moves it. Nobody has
//! to move it by hand, so nobody can forget.

use std::path::Path;

include!("../kt-time/src/refver.rs");

fn main() {
    let libs = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let mut text = String::from("/// (folder, file, its version) of every stored reference a kind can be held by.\nconst REFS: &[(&str, &str, u64)] = &[\n");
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
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("refs.rs"), text).unwrap();
}
