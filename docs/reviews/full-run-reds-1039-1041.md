# Review: full-run-reds, found-defects 1039–1041 — 0d033067028ea2ee9d0410786ec780a186f1963d (full-run-reds, on orch a7be1946)

Reviewer: spec. Scope: `git diff a7be1946..0d033067`, four files: `docs/found-defects.md` (rows 1039–1041),
`src/apps/kt-app/src/app.rs` (`autosave_from`, three call sites), `disk_tests.rs` (t3731), `reach_tests.rs` (t850).
Read only; the run is features-slow's and the orchestrator's (954 run, 954 passed, 3 skipped, 251.7 s). No interface
is touched, so the checklist (1–43) does not apply. The product's own path is unchanged: outside a test build
`autosave_from` answers what `Instant::now()` did.

**Verdict: merge-ok 0d033067028ea2ee9d0410786ec780a186f1963d.** No blocker; five advisories.

## (a) `autosave_from` under `cfg!(test)`

- The three writes are the only ones (`app.rs:1319`, `:1739`, `:2416`); no fourth site arms the timer at "now".
- The tests that need the autosave set it back themselves, and still get it: `layout_tests.rs` eight times at 40 s
  (`:3888`, `:3912`, `:4875`, `:4946`, `:6308`, `:6381`, `:6389`, `:6417`), `ui_wait_tests.rs` three times (`:475`,
  `:517`, `:532`, and the held job's moment at `:538`), and t1833 (`idle_tests.rs:133`) to now, for the rest wake it
  asserts at `:137-141`. After an autosave the trigger sets the day ahead again (`:2416`), as it set now before.
- None is left that silently never autosaves. No test shortens the interval: `autosave_secs` is set by
  `KT_AUTOSAVE_SECS` only (`app.rs:1268`, `:1688`), which the live scenarios set and no test does; a test that
  waited for the real 30 s would have been red before.
- `autosave_due` (`:6358-6363`) reads `elapsed()`, zero for an instant in the future. `rest_wake` (`:3172-3175`)
  then asks a day ahead for a dirty app, where it asked 30 s before: no test asserts that bound without setting the
  timer, t1833 does.
- One assertion is true by construction now (A1): `layout_tests.rs:660`, "autosave right after start — too often".
  The product's own branch of `autosave_from` is the live scenarios' (`crash`, `recover`: `KT_AUTOSAVE_SECS=2`), as
  row 1040 says.

## (b) Row 1040's class walk

Stated truly, where I checked:

- the environment: t850 is the only test of kt-app that sets it (`reach_tests.rs:5181-5182`, `:5253-5254`);
- `set_media_grace` is thread-local (`app.rs:12278-12292`) and every user runs in a process of its own: the eight
  tests of `disk_tests.rs` (`own_process!` at `:192`, `:253`, `:294`, `:357`, `:433`, `:467`, `:496`, `:534`) and
  t2332 (`ui_wait_tests.rs:643`). `hold_loads_for_tests` is a static (`app.rs:12295-12303`), and its one user is
  t2332;
- `set_surfaces_bound_for_tests` only in t4100's child (`welcome_prefs_tests.rs:575`, after the spawn at `:560-573`);
- `set_state_for_tests` is a method on the instance (`kt-engine/src/render_cache.rs:1412`), and the test's is its
  harness's (`layout_tests.rs:24859-24860`);
- `ANSWER_GRACE` and `COMPOSE_GRACE` are the test's bound (`app.rs:12267-12268`, `:11060`).

Not checked test by test: the counters' sentence (t2951, t3609, t2238, t4538b: none in a process of its own, as the
row says) and the automatic still's rest.

The fix is the class's, not one test's: one function, three sites, every whole-project comparison in the crate. The
other groups are rows of their own (1032, 1036, 1037, 1038, 1039, 1041). Two members to name:

- A2. `LOCK_WAIT` is still the product's 10 s for a test (`app.rs:12261`): t3731 and the test at
  `disk_tests.rs:400` set `since` by hand, where `ANSWER_GRACE`, `COMPOSE_GRACE` and `CLOSE_WAIT` (`:13465`) need
  no hand. Make it the test's bound the same way and the line at `disk_tests.rs:219` goes; the "does not answer"
  branch (`:231`) already reads the constant. What remains today is small: after the drop the answer is taken inside
  the frame by the harness's grace (`claim_project_later`, `take_lock`, `app.rs:5241-5304`), so only the lock job's
  own time is under the bound.
- A3. Row 1040 says "≈185 snapshots". I count 86 `.document()` calls in kt-app's `*tests.rs` files (layout_tests 71,
  reach_tests 6, gen_audio_tests 5, stretch_ui_tests 2, ui_wait_tests 1, ripple_ui_tests 1). Say what was counted.

## (c) "fixed": by a run or by argument

- **1039 and 1040.** The red was met in a run of the old code; the rows name it (branch, commit, date, load). The
  fix holds by construction ((a) above; for 1039 the bound starts at the drop and the answer is then taken inside
  the frame). The green is one full run. Neither red was reproduced at will (no seam makes one), so the proof is
  the construction plus the run. "Fixed" is honest.
- **1041.** By reading only, and its row says so; it was never red. The fix holds by construction (a process of its
  own cannot meet a neighbour). The branch that does it under plain `cargo test`, the child of `alone.rs:21-52`,
  is not exercised by nextest: `ran_in_a_child` returns at `:26-28` when `NEXTEST` is set. The green run proves the
  macro harmless there, no more (A4).
- No test is weakened. t3731 still asserts the lock is held after the answer; t850's body is as it was.

## Advisories

- A1. `src/apps/kt-app/CLAUDE.md`, "Writing the project to disk": one bullet — under test the periodic autosave
  fires only when a test sets `last_autosave` back (found-defects 1040); `layout_tests.rs:660` is true by
  construction; the product's branch is the live scenarios'.
- A2, A3: above.
- A4. The evidence cells. 1041: "by construction; the child under plain `cargo test` not run". 1039–1040: the full
  run's numbers (954 run, 954 passed, 3 skipped, 251.7 s on orch a7be1946), which are in the commit message only,
  and the names of the three skips, which are nowhere.
- A5. t850's first skip (`reach_tests.rs:5138-5141`) can no longer be reached in a process of its own, and its
  reason still says "run it under nextest". Make it an assertion, or drop it. The second (`:5155-5158`, no pinned
  build on Windows) stays as it is.

## Not verified

- The full run and its three skips: features-slow's and the orchestrator's.
- t850 under plain `cargo test`.
