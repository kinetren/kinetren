# Design: version-watch-own-ref

## D0. The mechanism

`watch_paths` (included by `build.rs`) answered the `cargo:rerun-if-changed` list. Its last
entry was `<git-common-dir>/packed-refs`. That file is the whole repository's packed-ref
table, shared by every worktree of `kinotrain.9` through the common `.git`. Anything that
rewrites it — a merge into the packed `master`, `git branch -d` of an entry that sits
packed, `git pack-refs` of one branch (`--include`, git 2.43) or of all (`--all`) — is not
a change of any checkout's commit, and none of them is this tree's doing. Cargo's answer to
a changed rerun-if-changed path is fixed: rerun the build script, and a rerun of THIS script
recomputes the version string, changes the fingerprint of `kt-version`, and relinks
everything downstream (the module comment: "a rerun here relinks every binary"). So every
tree of the repository paid the rebuild for every other tree's ref update.

## D1. The experiment (scratch repository, git 2.43.0, 2026-12-30)

Layout: a branch packed only (`git pack-refs --all`); then, one case at a time:

| operation | loose file of the ref | `packed-refs` rewritten |
|---|---|---|
| commit on the packed-only branch | written | no (stale entry stays, shadowed) |
| real `git update-ref` on it | written | no |
| `git update-ref` to the same value | — (git skips a no-op) | no |
| `git fetch <refspec>`, new branch | written | no |
| `git fetch <refspec>`, fast-forward of a packed branch | written | no |
| `git branch -d`, branch loose+packed | loose removed | no (stale entry stays) |
| `git branch -D`, branch packed-only | — | YES (entry removed) |
| `git pack-refs --all` (packing loose refs) | loose files removed | YES |
| `git pack-refs --include 'refs/heads/foreign'` | foreign packed only | YES |
| HEAD file on a commit | unchanged (`ref: refs/heads/…`) | — |

Two readings. First, the watch list keeps its correctness without `packed-refs`: every real
change of a branch ref writes the loose file, even from the packed-only state, and a
detached HEAD changes the watched HEAD file itself — so each version change of this
checkout is still seen, through a watched file or (before the first loose file exists)
through the watched directory that receives it. Second, the false triggers are real and
one-sided: `packed-refs` moves with the repository's life (packing, deleting packed
entries, foreign merges) while this checkout's commit stands still. The stale shadowed
entries that git 2.43 leaves behind are harmless: git reads the loose file as
authoritative.

Positional `git pack-refs <ref>` is gone in 2.43 (usage error, rc 129); the test uses
`--include`.

## D2. Why the false trigger is expensive (measured, this tree)

The orchestrator's proof on a clean tree: after only the shared `packed-refs` moved,
`cargo build -p kt-version -v` ran `…/build-script-build` and `Compiling kt-version`. The
cascade through the fingerprints (this session's measurement, before the fix — the trees
were warm, nothing but the mtime of the shared `packed-refs` had moved):

| command | what rebuilt | wall |
|---|---|---|
| `heavy.sh cargo build -p kt-cli -v` | `Compiling kt-version` (the script ran: `Running …/build/kt-version-…/build-script-build`), `Compiling kt-cli`; 174 units Fresh | 5.36 s |
| `heavy.sh cargo nextest run -p kt-app --no-run -E 'test(/i18n_tests::/) | test(/reach_tests::/) | test(/font_tests::t100_/)'` | `Compiling kt-app` (lib + the readers' test target) | 53.53 s |

After the fix the same two commands, after the same utime of the shared `packed-refs`
(utime #2), read every unit Fresh and rebuild nothing (AFTER, this session):

- `heavy.sh cargo build -p kt-cli -v`: 176 units Fresh, no `Compiling`, no
  `build-script-build` — `Finished` in 0.26 s;
- `heavy.sh cargo nextest run -p kt-app --no-run` (the same readers filter): no
  `Compiling` — `Finished` in 0.22 s.

(The one-time 42.5 s kt-app rebuild between BEFORE and AFTER was the fix's own
fingerprint change propagating — the warm-up — not a reaction to `packed-refs`.) Every
merge of the orchestrator paid the before-numbers in every worktree; after this change
the trees pay nothing until their own commit moves.

## D3. The class walk — what else watches git state

The mechanism, stated generally: a build input that moves with the repository's life
instead of with the state it claims to track. Walked:

- **Other `build.rs` scripts of the workspace** (kt-engine, kt-plugins-builtin, kt-ffmpeg,
  kt-app): each watches only its own generated files, plugin/plugin-source folders,
  vendored headers, the icons — nothing reads git. `kt-plugins-builtin`'s `refs` are the
  determinism reference files, not git refs. `kt-version` is the one watcher of git state.
- **The scripts** (`finish.sh`, `merge-rule.sh`, `live-check.sh`, `release-build.sh`,
  `red.sh`, `heavy.sh`): they ask git (`describe`, `rev-parse`) at run time and keep no
  cache — nothing to go stale, nothing to trigger.
- **The other half of the old change's name** ("…-and-thumb-lock"): the thumbnail lock is
  a runtime data-dir lock, no git path.
- **`dist_guard.rs` / `dist-check.py`**: read committed files, no git state.

One inhabitant; this change moves it.

## D4. Why not watch `packed-refs` more cleverly instead

- **Watch the file's content hash, not its mtime** — cargo compares mtimes of the paths
  given; a build script cannot opt into hashing. Printing `rerun-if-changed` for a
  hand-made hash file would need a second script run to maintain it — the same run we are
  saving.
- **Watch the entry of THIS branch inside `packed-refs`** — there is no such path: it is
  one file. Watching it is what we remove.
- **Pack the repository's refs so packed-refs stops moving** — that changes the
  repository's git hygiene to suit one build script, and the file would still move on
  every foreign merge of a packed branch.
- **Rejected earlier (worktree-version-and-thumb-lock) and still rejected: the whole
  `refs/heads`** — shared by every session, each commit anywhere relinks every tree.

## D5. What stays watched and the residual cases

- HEAD of this checkout (a detached HEAD changes it; a branch checkout rewrites it).
- The loose file of the branch (a commit, `update-ref`, a fetch fast-forward of the
  branch; a checkout writes it).
- While the branch is packed only: the directory the loose file will appear in — its
  listing changes when the first commit of this worktree (or a FOREIGN branch's first
  commit in the same directory!) writes a loose file there. The foreign case is a rare
  false positive that exists only until this worktree's own commit writes its loose file
  (then the exact file is watched) — a bounded, one-time cost, unlike `packed-refs`'s
  every-merge cost. Left as is: shrinking it further (watching `refs/heads/<name>` before
  it exists) is exactly the "missing path reruns on every build" trap.
- A branch only packed whose loose file NEVER appears (a worktree that never commits):
  its version never changes either — nothing to see.

## D6. The tests

t1170 keeps its shape (layouts built with git, watched lists read directly, snapshots of
file contents and directory listings — no builds) and gains the assertions the new rule
names: in every layout where `packed-refs` exists it is not in the list. The new t5410
does to the watched set what the repository does to `packed-refs` in real life — packs a
branch foreign to the worktree (`--include`), deletes a packed-only foreign branch — and
asserts the snapshot of watched files did not move. Red-first: with the old rule still in
`git_watch.rs`, both the updated t1170 and t5410 are red at the `packed-refs` assertions;
the fix turns them green with no further edit to the test.
