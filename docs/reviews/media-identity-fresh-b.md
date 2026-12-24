# Review: `fd8014cd` — media-identity-fresh after the 02:39 verdict (W-B taken, t4832, design's old-side word) — 2026-12-24, 03:08

Reviewer: spec. Scope: `/tmp/kt-handover/order-review-1362-b.md`; one commit read whole (`git diff e100edee fd8014cd` — three files, +48/−2: the two compaction
messages, design decision 4's addition, task 2.5, the test t4832 with its `set_mtime_epoch` helper). Quiet phase: no builds — and the finding below is one a build
would have caught at once. The four document guards rc 0 in my tree.

**Verdict: НЕ merge-ok `fd8014cd` — одно место: t4832 не компилируется.** Всё остальное держит.

- **The finding.** t4832 counts the folder's hashes through `kt_media::index::hashed_of(&db)` (`sidecar_stall.rs:178`, `:183`) — **no such function exists at this
  tip**: the diff does not touch `index.rs`, and `git grep hashed_of fd8014cd -- src/libs/kt-media` finds only the test's two calls. The accessor that exists is
  `Folder::hashed_for_tests()` (`cache_folder.rs:1204`), and it is what every counting test beside this one uses (`db.folder().hashed_for_tests()` — t4830, t4829,
  the scenes of `cache_folder.rs`). The fix is the conforming form: two lines to `db.folder().hashed_for_tests()`. kt-media whole 144/144 was measured at
  `e100edee`, BEFORE this commit — the quiet phase left the tip unbuilt, and this is exactly the class the finish-run lesson names (a line invisible to a reading
  merge; here invisible to a tree without a build).
- **W-B taken in both messages** (`sidecar_stall.rs:71`, `:139`): "a compaction under the held lock, or a write that kept the previous identity" — the exact case,
  as worded.
- **The design's addition** (decision 4) names t1460 the natural case of the rule's OLD side (the youth predicate is against NOW; the 1970-side mtimes never collide
  with it) and t4832 its neighbour case — my word of 01:33 taken as said.
- **t4832's body, once the accessor line is fixed:** an old file (mtime `UNIX_EPOCH + 7`), the first opening `Rebuilt` (unknown identity, hashed), the second
  `Reused` with the same id and the count standing — the old side's own test, beside t1460; `set_mtime_epoch` names its reason (the 1970-side identity of 1361). The
  task 2.5 is marked done "по написанию" — say in the task that its first run waits for «builds allowed» (as 3.3 does for the finish run).
- W-2 (the leader's error path) is ordered separately — its commit will be read when it comes; W-5 stays with the next touch of the delta, not here.

## Not verified — what a run would tell

The first build of the branch's tip after «builds allowed»: t4832 compiles only after the accessor fix; the wine stand and the runner as in the 02:39 verdict.
