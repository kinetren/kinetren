// A kind's version in the salts of the durable stores (determinism-relaxed D4): the hash of the source it is built from
// (`source_version`, comments and blank lines left out) and, beside it, of the stored references that hold it, so an edit
// of the code moves it and so does a re-store. The source half is never replaced by the references: they cover the
// settings a test runs, not every setting a person uses (spec-engine's reading of 43d8d74a; the owner's caches rule: no
// guess that can go stale silently). Std only: the build script of kt-plugins-builtin `include!`s this file.

/// The tests whose references are a kind's own, by family: a file `t<test>_<id>.bin` or `t<test>_<id>.<case>.bin`.
pub const AUDIO_KIND_TESTS: &[&str] = &["t973c", "t1981", "t2171"];
pub const GENERATOR_KIND_TESTS: &[&str] = &["t1048"];
pub const TRANSITION_KIND_TESTS: &[&str] = &["t1019"];

const FNV: u64 = 0xcbf2_9ce4_8422_2325;

/// The source of a folder as the salts read it: every `.rs` and `.wgsl` file under it by path, each line trimmed, blank
/// lines and `//` comments left out (an edit that can change nothing moves nothing).
pub fn source_version(dir: &std::path::Path) -> u64 {
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let mut all: Vec<std::path::PathBuf> =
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
    let mut all = Vec::new();
    files(dir, &mut all);
    let mut h = FNV;
    for f in all {
        let text = std::fs::read(&f).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
        for line in String::from_utf8_lossy(&text).lines() {
            let l = line.trim();
            if l.is_empty() || l.starts_with("//") {
                continue;
            }
            fnv(&mut h, l.as_bytes());
            fnv(&mut h, b"\n");
        }
    }
    h
}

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
