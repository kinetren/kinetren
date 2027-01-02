//! t9006–t9008 (`repo-english-only`, the owner's decision of 2027-01-02): the repository's
//! written language guard — `src/scripts/lang-en.py`. Everything written into the repository
//! is English; the product's own catalogs (`src/apps/kt-app/i18n/`), its localized packaging
//! metadata and string-literal test data are the only exceptions, because there the text is
//! the product speaking or data mirroring it, not prose.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    // CARGO_MANIFEST_DIR = src/apps/kt-cli
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").canonicalize().unwrap()
}

fn guard(root: &Path) -> (bool, String) {
    let out = Command::new("python3")
        .arg(repo().join("src/scripts/lang-en.py"))
        .arg("--check")
        .arg("--root")
        .arg(root)
        .output()
        .expect("python3 for the language guard");
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.success(), text)
}

#[test]
fn t9006_the_whole_repository_passes_the_language_guard() {
    if cfg!(windows) {
        eprintln!("t9006 skipped on Windows: a repository guard run by python3; it runs in the Linux job");
        return;
    }
    let (ok, text) = guard(&repo());
    assert!(ok, "the language guard is red:\n{text}");
}

/// A minimal tree that must pass: English prose, an i18n catalog, a localized packaging
/// file, a Rust string literal with localized test data.
fn clean_tree(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("kt-lang-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src/apps/kt-app/i18n")).unwrap();
    std::fs::create_dir_all(dir.join("src/packaging")).unwrap();
    std::fs::create_dir_all(dir.join("src/scripts")).unwrap();
    std::fs::write(
        dir.join("src/apps/kt-app/i18n/ru.toml"),
        "[lang]\nname = \"Русский\"\n[timeline]\nreel = \"Лента\"\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/packaging/com.kinetren.Kinetren.desktop"),
        "[Desktop Entry]\nName[ru]=Киноплёнка\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("src/scripts/example.rs"),
        "// English comment.\n/// Another one.\nfn f() {\n    let a = \"Музыка\"; // string data, not prose\n}\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("docs.md"),
        "# Docs\n\nEverything here is English. The stored reel name is «Лента» — a quoted literal, not prose.\n",
    )
    .unwrap();
    dir
}

#[test]
fn t9007_a_clean_tree_passes() {
    let (ok, text) = guard(&clean_tree("ok"));
    assert!(ok, "a clean tree must pass:\n{text}");
}

#[test]
fn t9008_prose_in_another_language_is_red_but_string_data_is_not() {
    let dir = clean_tree("red");
    std::fs::write(dir.join("docs.md"), "# Docs\n\nЗдесь по-русски.\n").unwrap();
    let (ok, text) = guard(&dir);
    assert!(!ok, "a Russian prose line must be red");
    assert!(text.contains("docs.md"), "the report names the file:\n{text}");

    // The same tree without the prose line, but with a Russian COMMENT in code — red too;
    // the string literal in `example.rs` never was (t9007 passed with it).
    let _ = std::fs::remove_file(dir.join("docs.md"));
    std::fs::write(
        dir.join("src/scripts/example2.rs"),
        "// Комментарий по-русски — red.\nfn g() {}\n",
    )
    .unwrap();
    let (ok, text) = guard(&dir);
    assert!(!ok, "a Russian comment must be red");
    assert!(text.contains("example2.rs"), "the report names the file:\n{text}");
}
