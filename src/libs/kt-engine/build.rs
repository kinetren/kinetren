//! `COMPOSITE_PATH_VERSION`: what holds the composite's pixels outside the plugins' kernels (project-cache-folder D1b),
//! `AUDIO_PATH_VERSION`: the same for the kept mix's samples (durable-history-and-mix D5). Since determinism-relaxed D4
//! both are the hash of the stored references `composite-path.txt` and `audio-path.txt` name, not of source files: a
//! change within the class keeps what was kept on disk, a re-stored reference moves it.

use std::path::Path;

include!("../kt-time/src/refver.rs");

/// The references a list names: a file, `prefix*` (every reference of the prefix in its folder) or a folder (all).
fn version_of(libs: &Path, list: &str) -> u64 {
    let mut all: Vec<(String, u64)> = Vec::new();
    for e in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (dir, pick) = match e.rsplit_once('/') {
            Some((d, p)) => (libs.join(d), p.to_string()),
            None => panic!("{e}: a reference is named with its folder"),
        };
        println!("cargo:rerun-if-changed={}", dir.display());
        let found: Vec<(String, std::path::PathBuf)> = references_in(&dir)
            .into_iter()
            .filter(|(n, _)| pick.is_empty() || pick.strip_suffix('*').map_or(*n == pick, |p| n.starts_with(p)))
            .collect();
        assert!(!found.is_empty(), "{e} names no stored reference");
        for (n, p) in found {
            println!("cargo:rerun-if-changed={}", p.display());
            let v = file_version(&n, &std::fs::read(&p).unwrap());
            all.push((format!("{}/{n}", e.rsplit_once('/').unwrap().0), v));
        }
    }
    set_version(all.iter().map(|(n, v)| (n.as_str(), *v)))
}

const PATHS: &str = include_str!("composite-path.txt");
const AUDIO_PATHS: &str = include_str!("audio-path.txt");

fn main() {
    let libs = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).to_path_buf();
    println!("cargo:rerun-if-changed=composite-path.txt");
    println!("cargo:rerun-if-changed=audio-path.txt");
    let h = version_of(&libs, PATHS);
    let text = format!("/// The stored references of the composite outside the kernels, as they are in this build.\npub const COMPOSITE_PATH_VERSION: u64 = 0x{h:016x};\n");
    std::fs::write(out.join("composite_path.rs"), text).unwrap();
    let a = version_of(&libs, AUDIO_PATHS);
    let text = format!("/// The stored references of the kept mix outside the audio kernels, as they are in this build.\npub const AUDIO_PATH_VERSION: u64 = 0x{a:016x};\n");
    std::fs::write(out.join("audio_path.rs"), text).unwrap();
}
