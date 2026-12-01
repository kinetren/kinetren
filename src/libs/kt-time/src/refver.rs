// The version of a path or a kind in the salts of the durable stores (determinism-relaxed D4): the hash of the stored
// references that hold it, not of its source. An edit that keeps the result within its class leaves the references, and
// so the kept prerender, the kept mix and the cached render, as they were; a change that leaves the class re-stores a
// reference and moves the salt. Std only: the build scripts of kt-engine and kt-plugins-builtin `include!` this file.

/// The tests whose references are a kind's own, by family: a file `t<test>_<id>.bin` or `t<test>_<id>.<case>.bin`.
pub const AUDIO_KIND_TESTS: &[&str] = &["t973c", "t1981", "t2171"];
pub const GENERATOR_KIND_TESTS: &[&str] = &["t1048"];
pub const TRANSITION_KIND_TESTS: &[&str] = &["t1019"];

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

fn fnv(h: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *h = (*h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// One file's hash: its name and its bytes.
pub fn file_version(name: &str, bytes: &[u8]) -> u64 {
    let mut h = FNV;
    fnv(&mut h, name.as_bytes());
    fnv(&mut h, &[0]);
    fnv(&mut h, bytes);
    h
}

/// The version of a set of files, given each one's (name, hash), whatever order they come in.
pub fn set_version<'a>(files: impl IntoIterator<Item = (&'a str, u64)>) -> u64 {
    let mut v: Vec<(&str, u64)> = files.into_iter().collect();
    v.sort();
    let mut h = FNV;
    for (n, f) in v {
        fnv(&mut h, n.as_bytes());
        fnv(&mut h, &f.to_le_bytes());
    }
    h
}

/// Whether the reference file `name` (no folder) is one of `tests`' references of the kind `id`.
pub fn is_kinds(name: &str, tests: &[&str], id: &str) -> bool {
    let Some(stem) = name.strip_suffix(".bin") else { return false };
    let Some((test, rest)) = stem.split_once('_') else { return false };
    tests.contains(&test) && (rest == id || rest.strip_prefix(id).is_some_and(|r| r.starts_with('.')))
}

/// The `.bin` files of a references folder, by name: (name, path).
pub fn references_in(dir: &std::path::Path) -> Vec<(String, std::path::PathBuf)> {
    let mut v: Vec<(String, std::path::PathBuf)> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| (e.file_name().to_string_lossy().into_owned(), e.path())).collect())
        .unwrap_or_default();
    v.retain(|(n, _)| n.ends_with(".bin"));
    v.sort();
    v
}
