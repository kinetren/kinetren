# Review: the 18 warnings of the Windows type-check (win-check-warnings, found-defects 1253) — 186e4657996d683fb121be007cf31d9a302d45e5, the branch's tip f518f6edf539f906ff146c66ea6d3a1d4c9e1385 (features-slow's) — 2026-12-20

Reviewer: spec. Scope: one working commit, `186e4657` — 8 files, +29/−15: `exit_watch.rs`, `journal.rs`, `load_watch.rs`, `map_watch.rs`, `reel_preview.rs`,
`layout_tests.rs`, `reach_tests.rs`, `docs/found-defects.md`. The branch's two other commits outside orch are merges (orch `d5eb26c1`, then
`wand-follow-s3b` `f4047457`), both in orch; the net change of a trial merge into orch `2f77d48f` is this commit's eight files and nothing else (tree
`127ee219`). A review by reading: no build, no test; the author's logs under `features-slow-2b18bc/src/target/fs-w24-{c4,c6,d1,d2,d3}.log` were read.

**Verdict: merge-ok f518f6edf539f906ff146c66ea6d3a1d4c9e1385 (the working commit `186e4657`).** No finding. Every gate stands where the code that alone uses
it stands, on each of the three builds a file has (the product's, the tests', Windows's); no line of behaviour changes; the three edits in tests keep their
meaning; the code of wand-follow 2.4 is not touched. Two advisories, words and one blank line: the row's arithmetic is off by one in two places, and the
removal left two blank lines.

## Each gate, by place

- **`journal.rs`** — `DATA_DIR_NAME`, `FORMER_DATA_DIR_NAME`, `data_dir_in`, `copy_tree` under `any(target_os = "linux", test)` (`:42`, `:46`, `:83`,
  `:132`). `data_dir_in` is called in the product by `data_dir` alone, inside `#[cfg(target_os = "linux")]` (`:66-71`); `copy_tree` by `data_dir_in` alone
  (`:90`, `:139`); the two names by those two. The test that reads them (t830) stands in the file's `#[cfg(test)]` module (`:605-606`, the test at `:814-833`):
  it compiles on every system — Linux by both arms, Windows and macOS by `test`. Before the change the four were dead on Windows in the product's build.
- **`load_watch.rs`** — `parse_stat`, `pool_name` under the same gate (`:247`, `:256`). Their one product caller is `thread_ticks`, which has a Linux body
  (`#[cfg(target_os = "linux")]`, `:225-237`) and a body for every other system that calls neither (`:240-243`); their test is in the `#[cfg(test)]` module
  (`:478-479`, the test at `:487-491`).
- **`map_watch.rs`** — `use std::time::Duration`, `State`, `lost`, `EVERY`, `LOOKS` under the same gate (`:8`, `:12`, `:23`, `:29`, `:31`). The product's
  user is `watch`, under `all(not(test), target_os = "linux")` (`:51-86`), reached from the Linux `start` alone (`:35-46`); the other `start` is empty
  (`:48-49`). So in the Linux TEST build `watch` is not compiled, and the four are kept alive by t3726 alone (`:88-102`: `EVERY * LOOKS` and five `lost`s) —
  the gate is `any(…, test)`, not `linux` alone, so the Linux test build is not blinded; the same on Windows. The orchestrator's question is answered: the
  four stand on every system that compiles their test.
- **`exit_watch.rs`** — `arm` and `end_now` under `not(test)` (`:21`, `:61`). The product's one call is under `#[cfg(not(test))]` (`app.rs:13452-13453`);
  `watch`, ungated, is what the product's `arm` spawns and what t2951 drives itself (`:86`). Before: dead in every test build.
- **`reel_preview.rs`** — `renders`, `failure`, `pending` under `#[cfg(test)]` (`:201`, `:216`, `:225`), indented like their neighbours; their callers are in
  `layout_tests.rs` alone (by grep; the `.pending()` of `app.rs:2850` and the `.failure(` of `app.rs:6721` are other types'). `cancel_all` is removed: no
  caller in the tree — the `cancel_all` of `analysis.rs:184` and `app.rs:2959` is `Analysis`'s.
- **R.49 holds.** The catalog scanners cut a file at its first LINE `#[cfg(test)]` (`src/apps/kt-app/src/i18n_tests.rs:240`, the pattern `\n#[cfg(test)]`;
  `CLAUDE.md:275`). The three new attributes in `reel_preview.rs` are indented, the first one in that file to start a line is still the tests module's
  (`:850`), and the file holds no catalogue string; the gates of the other files are not of the pattern.

## The tests' three edits

- t3681 (`src/apps/kt-app/src/layout_tests.rs:22894`): `use kt_time::Tick` out — the body names `Tick` nowhere.
- t1627 (`src/apps/kt-app/src/reach_tests.rs:8461`): `k`, `tr` and `Queryable` out of two `use` lines; the body calls none of them.
- t3266 (`reach_tests.rs:8351-8354`): `post(move |_| drop(hold.recv()))` became a closure with `let _ = hold.recv();`. The lane is held by `recv` itself,
  which blocks until the test lets go; what happens to the `Result` after it was never the point. Same wait, same release.

No assertion moves; t4615, t2951, t830, t3726 and the tests of the two watchers are not touched.

## The numbers, by the author's logs

- Red, `fs-w24-c6.log` (the Windows check before): **18** rustc warnings — the product build's 11 (the ten items and ONE warning naming four methods,
  `renders`, `failure`, `pending`, `cancel_all`) and the test build's 7 (three unused imports, `arm`, `end_now`, `cancel_all`, the `drop` of a `Copy`).
- Green, `fs-w24-d1.log`: none of them; the four lines left are the build script's own i18n notes, as before.
- Linux clippy, before (`fs-w24-c4.log`): **8** of them — the product build's one (the four methods) and the test build's seven; after (`fs-w24-d2.log`):
  none — kt-app 9 → 8 in the product and 27 → 20 in tests, the others as the row says.
- The whole crate, `fs-w24-d3.log`: 960 run, 960 passed, 3 skipped — by count kt-app holds 963 `#[test]` and 3 `#[ignore]`.
- In an export of the merged tree: `openspec validate --all --strict` 76 of 76; the four index guards rc 0; found-defects holds 1250–1254 in order.

## Advisories

- **A1. Row 1253's first cell counts 19 where the check said 18, and names six under "5"** (`docs/found-defects.md:475` in the merged tree): "10 items …; 5
  that no build uses where it compiles them (`exit_watch::arm` and `end_now` …; `ReelPreviews::renders`, `failure`, `pending` …; `ReelPreviews::cancel_all`
  — no caller at all); 4 in tests". The commit's message and the orchestrator's brief carry the same two figures. **Fix, in the row's words:** "the product
  build's 11 — the ten, and one warning naming `renders`, `failure`, `pending` and `cancel_all` — and the test build's 7: three unused imports, `arm`,
  `end_now`, `cancel_all` and the `drop`"; and "the Linux clippy said 8 of them" for "7 of the 18" (the product build's one and the test build's seven,
  `fs-w24-c4.log`). Twenty items, eighteen warnings: one warning names four methods, and `cancel_all` is counted in both builds.
- **A2. Two blank lines where `cancel_all` stood** (`src/apps/kt-app/src/reel_preview.rs:300-301`): one line out at the next touch — the tree has no
  formatter's guard.

## Not verified

- The runs are the author's: the Windows check's 0, clippy's none, the crate's 960. Nothing of behaviour changed, so nothing needed a run that was not made.
- The class stays open in the row's own words: the Linux clippy's other warnings stand, and whether the Windows check should refuse warnings (`-D warnings`)
  is a decision of its own.

## Re-check: A1 and A2 taken (2026-12-20 12:10)

features-slow's `3beb47cebb4641c5aa34067266d55b23f6ee35bb` (on `wand-follow-s4`, one commit over `36cb1953`): row 1253 by the counts above — 18 = the
product build's 11 and the test build's 7, twenty items, the Linux clippy's 8 — with the class's decision in its last cell (the Windows type-check
takes `-D warnings` after stage 29); and one blank line at `src/apps/kt-app/src/reel_preview.rs:299-300`. Both closed. The tip is merge-ok in
`docs/reviews/wand-follow-s4.md` (Re-check); one figure of the row's history is still to correct there — its A6: the first text said 5 under the
second heading, naming six, not 7.
