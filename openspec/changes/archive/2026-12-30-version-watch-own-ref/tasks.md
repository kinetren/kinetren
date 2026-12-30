# Tasks: version-watch-own-ref

> Stop watching the shared `packed-refs` in the version's build rule; prove red-first and
> re-measure the merge cost. Tests: t1170 (updated), t5410 (new; block t5410–t5419).

## 0. Propose

- [x] 0.1 the experiment in a scratch repository (git 2.43.0): every change of a branch ref
  writes the loose file (commit, `update-ref`, fetch fast-forward — even from the packed-only
  state); `packed-refs` is rewritten by packing and by deleting packed entries, with no change
  of this checkout's commit — `orch-logs/fix-version-watch/experiment-packed-refs.log`
- [x] 0.2 the proposal, the design (D0–D6, the class walk), the delta of `distribution`
  (MODIFIED requirement, one scenario updated, one added); `openspec validate
  version-watch-own-ref --strict` green

## 1. The rule

- [x] 1.1 `src/libs/kt-version/git_watch.rs`: `packed-refs` out of `watch_paths`; the module
  doc states why it is not watched (foreign rewrites; the loose file covers own commits, the
  packed-only case goes through the watched directory)
- [x] 1.2 `src/libs/kt-version/build.rs`: the comment naming the watched set moves with it

## 2. The tests

- [x] 2.1 t1170: expectations updated — with `packed-refs` existing it is not watched (red on
  the old rule); the packed-only case still through the watched directory; the loose-file
  layout next to an existing `packed-refs`
- [x] 2.2 t5410 (new): foreign rewrites of `packed-refs` (`git pack-refs --include` of a
  foreign branch, deleting a packed-only foreign branch) change none of the watched files;
  pure list reading, no builds
- [x] 2.3 red-first shown: the updated tests run against the old `git_watch.rs` and are red
  at the `packed-refs` lines; the fix (1.1) turns them green

## 3. Measurements and specs

- [x] 3.1 BEFORE (this tree, warm, old rule): `os.utime` of the shared `packed-refs`, then
  `heavy.sh cargo build -p kt-cli -v` and `heavy.sh cargo nextest run -p kt-app --no-run
  -E 'test(/i18n_tests::/) | test(/reach_tests::/) | test(/font_tests::t100_/)'` — units and
  seconds recorded; the numbers go into the capability's `design.md` and this change's D2
- [x] 3.2 AFTER: same utime, same two commands — kt-version Fresh, nothing rebuilds
- [x] 3.3 own commit still rebuilds the version: after the commit, `heavy.sh cargo build -p
  kt-version -v` runs `…/build-script-build` (3.42 s, `Compiling kt-version`; the trigger is
  the commit's change of the branch's loose ref — no source moved)
- [x] 3.4 the capability's `design.md` gains the decision paragraph (D2's numbers included)

## 4. Close

- [x] 4.1 `openspec validate --all --strict` green (83/83); archive without `.openspec.yaml`
  (2026-12-30-version-watch-own-ref); the merge rule green on the tip c7db9f24f: kt-version +
  kt-cli 130/130 in 96 s, kt-app's readers 152/152 in 74 s, clippy rc 0 in 2 s, validate rc 0
  in 1 s
