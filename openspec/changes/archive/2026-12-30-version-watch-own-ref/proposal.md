# Proposal: version-watch-own-ref

> The version's build script watched the shared `packed-refs` and rebuilt every worktree on
> every foreign ref update. A defect fix in the rule worktree-version-and-thumb-lock set;
> tests: t1170 (updated) and t5410 (new, block t5410–t5419). One crate in the diff
> (`kt-version`), no API change.

## Why

`src/libs/kt-version/git_watch.rs` (`watch_paths`) answers which files
`build.rs` prints as `cargo:rerun-if-changed`. Among them was
`<git-common-dir>/packed-refs`. In this repository that file is shared by every
worktree and is rewritten by ref updates that change no checkout's commit: the
orchestrator's merge into `master` (`master` sits packed — 798 packed refs to 6 loose;
the file's mtime 2026-12-30 18:37:23 is the moment of the merge 022fbbd29), `git
branch -d` of a branch whose entry is packed, and `git pack-refs` (of one branch or of
all). Each rewrite reran the version script in EVERY tree at once, cargo rebuilt
`kt-version`, and everything behind its fingerprint — `kt-app`, `kt-cli`, their test
binaries — rebuilt with it. The module's own comment says what that costs: "a rerun
here relinks every binary". Proven on a clean tree with not one edit (2026-12-30,
accel-sccache-1): `cargo build -p kt-version -v` printed `Running …/build-script-build`
and `Compiling kt-version` again after only the shared `packed-refs` had moved.

The watched file adds nothing the other watched files do not already give. git names a
checkout's state by its HEAD and its branch ref; every real change of THIS checkout's
commit writes either the HEAD file (a detached HEAD) or the branch's loose file — even
when the branch was only packed. Checked on a scratch repository, git 2.43.0: a commit
on a packed-only branch, a real `git update-ref` on one, and a fetch fast-forward of
one all write the loose file and leave `packed-refs` untouched (its stale entry stays,
shadowed by the loose file, and git reads loose as authoritative).

## What changes

1. **`packed-refs` leaves the watch list** (`git_watch.rs`): the watched paths become
   this checkout's HEAD and the loose file of its branch — or, while the branch is
   packed only, the directory that file will appear in (this case is unchanged). The
   module's doc comment states why `packed-refs` is deliberately not watched. The line
   in `build.rs` naming the watched set moves with it.
2. **The tests state the new contract** (`tests/git_watch.rs`): t1170's expectations
   are updated — in every layout where `packed-refs` exists it is NOT among the watched
   paths (the red-first proof: on the old rule the test is red at those lines); the new
   t5410 re-reads the watched lists after foreign rewrites of `packed-refs` (packing a
   branch foreign to the worktree, deleting a packed-only foreign branch) and asserts
   none of the watched files changed — pure list reading, no builds, like t1170.
3. **The spec says both sides** (`distribution`): the requirement "The embedded version
   follows the checked-out commit, in a worktree too" no longer names `packed-refs`;
   the scenario "A worktree commit rebuilds the version" stays; a new scenario "A
   foreign change of the shared refs does not rebuild the version" is added. The
   capability's `design.md` gains the decision and the measured cost of the false
   triggers.

The scenario a person relies on — a commit in THIS tree rebuilds the version so the
title never lies about the build (the "stale program" class) — is unchanged and is
re-proven on this very tree after the fix: a commit makes `cargo build -p kt-version`
rerun the build script.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `distribution`: the requirement "The embedded version follows the checked-out
  commit, in a worktree too" — the watch list loses `packed-refs`; a foreign change of
  the shared refs SHALL NOT change any watched file.

## Impact

- `src/libs/kt-version/git_watch.rs`, `src/libs/kt-version/build.rs` (one comment
  line), `src/libs/kt-version/tests/git_watch.rs`.
- `openspec/specs/distribution/spec.md` (the requirement above), its `design.md` (the
  decision paragraph).
- Every worktree of the repository after this merge: foreign ref updates no longer
  relink kt-app/kt-cli there; a commit in the tree itself still does.
- No crate API, no manifest, no packaging, no workflow change. `docs/user-feedback.md`
  is not touched (no owner's words in this defect); What's new gets no line (a person
  cannot see the rebuild rules — internal work).
