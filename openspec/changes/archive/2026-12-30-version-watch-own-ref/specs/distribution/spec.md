# Spec Delta

## MODIFIED Requirements

### Requirement: The embedded version follows the checked-out commit, in a worktree too
The version baked into `kinetren` and `kt-cli` (`kt_version::FULL`) SHALL name the commit checked out
where they are built, after any commit, checkout or merge, in a plain checkout and in a git worktree
alike (where `.git` is a file). The build script SHALL watch the files git names for that checkout —
its HEAD and the loose file of the branch HEAD points to (or, for a branch that is only packed, the
directory the next commit writes it into) — and SHALL watch only paths that exist. The shared
`packed-refs` of the repository SHALL NOT be watched: it is rewritten by ref updates of other
checkouts that change no commit of this one. A commit on another branch of the same repository, and
any foreign update of the shared refs, SHALL NOT change any watched file. Without git the build
watches nothing and the version comes from the environment or is `kt00.00.00-nogit`.
Why: the former rule watched `../../../.git/HEAD`; in a worktree it does not exist, the version was
never rebuilt, and the crash window said `kt26.11.01-a498ecfe` while `finish.sh` printed `b6c8f121` —
the "stale program" class `finish.sh` exists against. A missing watched path reruns the script on
every build (a relink of everything), and the whole shared `refs/heads` would relink a worktree on
every parallel session's commit. The rule once watched the shared `packed-refs` too; that file is
rewritten by the repository's life outside this checkout — the orchestrator's merge into the packed
`master`, `git branch -d` of a packed entry, `git pack-refs` of one branch or of all — and each
rewrite reran the version script in every worktree at once (measured on a clean tree: after only the
shared `packed-refs` moved, `cargo build` ran the script and recompiled `kt-version`; the cascade
cost is in the capability's `design.md`, change version-watch-own-ref). A change of THIS checkout's
commit never needs it: git writes the branch's loose file even when the branch was only packed
(checked with git 2.43.0: commit, `update-ref`, a fetch fast-forward — the loose file appears,
`packed-refs` keeps its stale shadowed entry), and a detached HEAD changes the watched HEAD itself.

#### Scenario: A worktree commit rebuilds the version
- **WHEN** a temporary repository has a worktree on its own branch; a commit is made on the main
  branch, then in the worktree, then the refs are packed and another commit is made in the worktree;
  and a directory outside any repository is asked
- **THEN** the plain checkout watches its `.git/HEAD` and its branch file; the worktree watches its
  HEAD under `.git/worktrees/<name>` and its branch file; `packed-refs`, once it exists, is not among
  the watched paths; the main-branch commit changes none of the worktree's watched files; each
  worktree commit changes one (the packed case through the watched directory); outside a repository
  nothing is watched
- **TEST** t1170 (`src/libs/kt-version/tests/git_watch.rs`)

#### Scenario: A foreign change of the shared refs does not rebuild the version
- **WHEN** in the same layout `packed-refs` exists next to the worktree's loose branch file; then a
  branch foreign to the worktree is packed into `packed-refs` (`git pack-refs --include`, which
  rewrites the file) and a packed-only foreign branch is deleted (its entry leaves the file)
- **THEN** none of the worktree's watched files changed through both operations — `packed-refs` is
  not among them though it exists; the lists are re-read directly, no build is run
- **TEST** t5410 (`src/libs/kt-version/tests/git_watch.rs`)
