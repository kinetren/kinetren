//! `COMPOSITE_PATH_VERSION`: what the composite code outside the plugins' kernels is
//! (project-cache-folder D1b) — the fusion, `plan_chain`, the core passes and shaders, the conversions,
//! the titles and the CPU generators. A frame kept on disk under another is a miss.
//! `AUDIO_PATH_VERSION`: the same for the kept mix's samples (durable-history-and-mix D5).

use std::path::{Path, PathBuf};

/// FNV-1a over a file's lines, comments and blank lines left out: an edit that can change no pixel
/// makes nothing stale.
fn hash_file(h: &mut u64, path: &Path) {
    println!("cargo:rerun-if-changed={}", path.display());
    let text = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    for line in String::from_utf8_lossy(&text).lines() {
        let l = line.trim();
        if l.is_empty() || l.starts_with("//") {
            continue;
        }
        for b in l.bytes().chain(*b"\n") {
            *h = (*h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

/// The files under `dir`, by name.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut all: Vec<PathBuf> =
        std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).map(|e| e.unwrap().path()).collect();
    all.sort();
    for p in all {
        if p.is_dir() {
            files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs" || x == "wgsl") {
            out.push(p);
        }
    }
}

/// The files, from `src/libs` (a folder: everything in it). t3808 reads the same list.
const PATHS: &str = include_str!("composite-path.txt");

/// The kept mix's files, the same way. t4145 reads the same list.
const AUDIO_PATHS: &str = include_str!("audio-path.txt");

/// The Cargo.lock entry of a crate: its name, version and checksum lines.
fn lock_entry(libs: &Path, name: &str) -> String {
    let lock = libs.join("../Cargo.lock");
    println!("cargo:rerun-if-changed={}", lock.display());
    let text = std::fs::read_to_string(&lock).unwrap_or_else(|e| panic!("{}: {e}", lock.display()));
    let head = format!("name = \"{name}\"");
    // every entry of the name: two versions of one crate in the lock both make samples
    let all: Vec<String> = text
        .split("[[package]]")
        .filter(|b| b.lines().any(|l| l.trim() == head))
        .map(|b| b.lines().filter(|l| l.starts_with("name") || l.starts_with("version") || l.starts_with("checksum")).collect::<Vec<_>>().join("\n"))
        .collect();
    assert!(!all.is_empty(), "audio-path.txt names crate {name}, which Cargo.lock does not have");
    all.join("\n")
}

/// FNV-1a of the files a list names, and of the Cargo.lock entries of its `crate:` lines.
fn version_of(libs: &Path, list: &str) -> u64 {
    let mut all = Vec::new();
    let mut crates = Vec::new();
    for p in list.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        if let Some(c) = p.strip_prefix("crate:") {
            crates.push(lock_entry(libs, c));
            continue;
        }
        let p = libs.join(p);
        if p.is_dir() {
            files(&p, &mut all);
        } else {
            all.push(p);
        }
    }
    let mut h = FNV;
    for f in &all {
        hash_file(&mut h, f);
    }
    for c in &crates {
        for b in c.bytes().chain(*b"\n") {
            h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

fn main() {
    let libs = Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("..");
    let out = Path::new(&std::env::var("OUT_DIR").unwrap()).to_path_buf();
    println!("cargo:rerun-if-changed=composite-path.txt");
    println!("cargo:rerun-if-changed=audio-path.txt");
    let h = version_of(&libs, PATHS);
    let text = format!("/// The composite code outside the kernels, as it is in this build.\npub const COMPOSITE_PATH_VERSION: u64 = 0x{h:016x};\n");
    std::fs::write(out.join("composite_path.rs"), text).unwrap();
    let a = version_of(&libs, AUDIO_PATHS);
    let text = format!("/// The kept mix's code outside the audio kernels, as it is in this build.\npub const AUDIO_PATH_VERSION: u64 = 0x{a:016x};\n");
    std::fs::write(out.join("audio_path.rs"), text).unwrap();
}
