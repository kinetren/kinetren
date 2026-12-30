//! Test 1170 (worktree-version-and-thumb-lock) and test 5410 (version-watch-own-ref): which
//! files the version's build script watches in a git WORKTREE.
//!
//! The defect: `build.rs` watched `../../../.git/HEAD` and `.git/refs/heads`; in a worktree
//! `.git` is a file, nothing was watched, and the binary kept the hash of an older commit.
//! What is asserted is the consequence cargo acts on: among the watched paths there is one
//! whose content changes with the commit (the old rule returned nothing here). And the
//! reverse: a commit on ANOTHER branch of the same repository changes none of them — in a
//! worktree the refs are shared with every parallel session, and each of their commits must
//! not relink this tree. version-watch-own-ref adds the other half: the shared `packed-refs`
//! is NOT watched — the repository rewrites it with no change of this checkout's commit
//! (packing refs, deleting a packed entry, a merge into a packed branch), and every such
//! rewrite must not relink this tree.

#[path = "../git_watch.rs"]
mod git_watch;

use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"])
        .args(["-c", "core.hooksPath=/dev/null"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn commit(dir: &Path, n: &str) {
    std::fs::write(dir.join("f.txt"), n).unwrap();
    git(dir, &["add", "f.txt"]);
    git(dir, &["commit", "-q", "-m", n]);
}

/// What cargo compares, made comparable across fast commits: a file by its content, a
/// directory by its entries (an mtime may not tick within one second).
fn snapshot(paths: &[PathBuf]) -> Vec<(PathBuf, Vec<String>)> {
    paths
        .iter()
        .map(|p| {
            let v = if p.is_dir() {
                let mut e: Vec<String> = std::fs::read_dir(p)
                    .unwrap()
                    .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                    .collect();
                e.sort();
                e
            } else {
                vec![std::fs::read_to_string(p).unwrap_or_default()]
            };
            (p.clone(), v)
        })
        .collect()
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap()
}

/// The watched paths of `dir`, made comparable.
fn watched(dir: &Path) -> Vec<PathBuf> {
    git_watch::watch_paths(dir).iter().map(|p| canon(p)).collect()
}

#[test]
fn t1170_worktree_commit_changes_a_watched_file() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("t1170: no git on this machine — nothing to watch, nothing to check");
        return;
    }
    let root = std::env::temp_dir().join(format!("kt-t1170-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let main = root.join("main");
    std::fs::create_dir_all(&main).unwrap();
    git(&main, &["init", "-q", "-b", "master"]);
    commit(&main, "one");
    git(&main, &["worktree", "add", "-q", "-b", "feature", "../wt"]);
    let wt = root.join("wt");
    // the scene: `.git` of the worktree is a FILE, the layout the old rule could not see
    assert!(wt.join(".git").is_file(), "the scene degenerated: .git of a worktree is not a file");
    assert!(!wt.join(".git/HEAD").exists());

    // a plain checkout: its HEAD and the branch file
    let plain = watched(&main);
    assert!(plain.contains(&canon(&main.join(".git/HEAD"))), "plain checkout: {plain:?}");
    assert!(plain.contains(&canon(&main.join(".git/refs/heads/master"))), "plain: {plain:?}");

    // the worktree: ITS HEAD (in the main git dir) and ITS branch
    let names = watched(&wt);
    assert!(names.contains(&canon(&main.join(".git/worktrees/wt/HEAD"))), "worktree: {names:?}");
    assert!(names.contains(&canon(&main.join(".git/refs/heads/feature"))), "worktree: {names:?}");

    // a commit on ANOTHER branch (another session's) touches nothing watched here
    let before = snapshot(&git_watch::watch_paths(&wt));
    commit(&main, "two");
    assert_eq!(snapshot(&git_watch::watch_paths(&wt)), before, "a commit on master would relink the worktree");

    // a commit in the worktree changes a watched file — cargo reruns build.rs
    commit(&wt, "three");
    assert_ne!(snapshot(&git_watch::watch_paths(&wt)), before, "a worktree commit changed no watched file");

    // `packed-refs` appears and the branch goes packed-only: what is watched is the parent
    // directory, where the next commit writes the loose file — and NOT `packed-refs`, though
    // it now exists (version-watch-own-ref: red on the rule that watched it)
    git(&wt, &["pack-refs", "--all"]);
    assert!(!main.join(".git/refs/heads/feature").exists(), "pack-refs left the loose ref");
    assert!(main.join(".git/packed-refs").is_file(), "the scene degenerated: pack-refs made no packed-refs");
    let packed = watched(&wt);
    assert!(packed.contains(&canon(&main.join(".git/refs/heads"))), "a packed-only branch: {packed:?}");
    assert!(
        !packed.contains(&canon(&main.join(".git/packed-refs"))),
        "packed-refs exists and is watched — a foreign rewrite would relink this tree: {packed:?}"
    );

    // the commit on the packed branch writes the loose file into the watched directory, and
    // the watched set is the exact file again — still without `packed-refs`
    let before = snapshot(&git_watch::watch_paths(&wt));
    commit(&wt, "four");
    assert_ne!(
        snapshot(&git_watch::watch_paths(&wt)),
        before,
        "a commit on a packed branch changed nothing watched"
    );
    let relaid = watched(&wt);
    assert!(relaid.contains(&canon(&main.join(".git/refs/heads/feature"))), "after the commit: {relaid:?}");
    assert!(
        !relaid.contains(&canon(&main.join(".git/packed-refs"))),
        "packed-refs is watched next to the loose file: {relaid:?}"
    );

    // no repository (the temp dir is not inside one): nothing — a missing path would rerun
    // the script on every build
    let bare = root.join("plain-dir");
    std::fs::create_dir_all(&bare).unwrap();
    let inside_repo = Command::new("git")
        .current_dir(&bare)
        .args(["rev-parse", "--git-dir"])
        .output()
        .is_ok_and(|o| o.status.success());
    if !inside_repo {
        assert_eq!(git_watch::watch_paths(&bare), Vec::<PathBuf>::new());
    }

    let _ = std::fs::remove_dir_all(&root);
}

/// t5410 (version-watch-own-ref): a foreign change of the shared refs does not rebuild the
/// version. `packed-refs` is shared by every worktree and is rewritten by the repository's
/// life outside this checkout — a branch packed into it, a packed-only branch deleted — and
/// none of that is this tree's commit. The watched lists are re-read directly, no build is
/// run (the t1170 way): none of the watched files may change, and `packed-refs`, though it
/// exists beside the worktree's loose branch file, is not among them.
#[test]
fn t5410_foreign_packed_refs_rewrite_changes_no_watched_file() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("t5410: no git on this machine — nothing to watch, nothing to check");
        return;
    }
    let root = std::env::temp_dir().join(format!("kt-t5410-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let main = root.join("main");
    std::fs::create_dir_all(&main).unwrap();
    git(&main, &["init", "-q", "-b", "master"]);
    commit(&main, "one");
    // master packed only: `packed-refs` exists before the worktree does
    git(&main, &["pack-refs", "--all"]);
    assert!(main.join(".git/packed-refs").is_file());
    git(&main, &["worktree", "add", "-q", "-b", "feature", "../wt"]);
    let wt = root.join("wt");
    // the scene: the branch file is loose, `packed-refs` sits beside it in the common dir
    assert!(
        main.join(".git/refs/heads/feature").is_file(),
        "the scene degenerated: worktree add did not write the loose ref"
    );
    commit(&wt, "two");

    let paths = git_watch::watch_paths(&wt);
    let names = watched(&wt);
    let packed_refs = canon(&main.join(".git/packed-refs"));
    assert!(
        !names.contains(&packed_refs),
        "packed-refs exists and is watched — the scene below would relink this tree: {names:?}"
    );
    let before = snapshot(&paths);

    // a branch foreign to the worktree is packed INTO `packed-refs` (git 2.43 rewrites the
    // file and prunes the loose one)
    git(&main, &["branch", "foreign", "master"]);
    git(&main, &["pack-refs", "--include", "refs/heads/foreign"]);
    assert!(
        std::fs::read_to_string(&main.join(".git/packed-refs"))
            .unwrap()
            .contains("refs/heads/foreign"),
        "the scene degenerated: pack-refs --include touched no packed-refs"
    );
    assert!(!main.join(".git/refs/heads/foreign").exists(), "the scene degenerated: --include left the loose ref");
    assert_eq!(snapshot(&paths), before, "a foreign pack-refs rewrite would rebuild this tree");

    // a packed-only foreign branch is deleted: its entry leaves `packed-refs`
    git(&main, &["branch", "-D", "foreign"]);
    assert!(
        !std::fs::read_to_string(&main.join(".git/packed-refs"))
            .unwrap()
            .contains("refs/heads/foreign"),
        "the scene degenerated: the deleted branch's packed entry stayed"
    );
    assert_eq!(snapshot(&paths), before, "a foreign branch deletion would rebuild this tree");

    // and the old standby: a commit on the main branch (master is packed only) writes ITS
    // loose file — not watched here
    commit(&main, "three");
    assert!(main.join(".git/refs/heads/master").is_file());
    assert_eq!(snapshot(&paths), before, "a commit on master would relink the worktree");

    let _ = std::fs::remove_dir_all(&root);
}
