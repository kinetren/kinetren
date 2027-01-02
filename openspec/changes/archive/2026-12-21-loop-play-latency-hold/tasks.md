# Tasks

Test numbers t900–t905 are reserved by this change. Every stage ends with a commit (English
message, the first line = the stage and what was done).

## 0. Records before code

- [x] 0.1 The owner's complaint (kkt 2026-10-27 item 1) is recorded in `docs/user-feedback.md`, round "The owner's list of 2026-10-27 and ktprompts v26.10.18"; this change's artifacts written. Verify `openspec validate loop-play-latency-hold --strict` is green

## 1. Prove the cause before the fix

- [x] 1.1 Write t901 and t903 in `src/libs/kt-engine/tests/frame_order.rs` against the CURRENT release rule (`(generation, wraps)`), with the deterministic callback/UI schedule of design D4. Verify both are RED for every latency > 0 with Play from outside, and record here the longest hold per (quantum, latency) — it must match the table in design.md; if it does not, stop and revise the design
  - Done 2026-10-28. t901 keeps BOTH rules in one run (`Release::HeadWrap` = before the change,
    `Release::DisplayLap` = after); the red leg is an assertion of the test, so it stays a proof.
    Longest hold, UI frames at 60 Hz, region 1 s, four laps, Play from outside
    (quantum / latency → by the head's wrap, by the display lap):
    480: 0→2/2, 512→270/2, 1 024→271/3, 2 048→59/2, 4 800→56/2, 9 600→50/2, 14 400→44/2;
    1 024: 0→3/2, 512→60/2, 1 024→270/2, 2 048→270/2, 4 800→57/2, 9 600→51/2, 14 400→45/2;
    2 048: 0→3/2, 512→58/2, 1 024→62/2, 2 048→268/2, 4 800→58/2, 9 600→52/2, 14 400→46/2.
    It matches the design's table in kind: ~60 UI frames = the whole first lap frozen, ~270 = every
    lap frozen (the run is 4.5 laps), at latency 0 nothing. The every-lap regime appears where the
    latency is about one callback (the head's wrap is seen by the UI before the shown fold), not
    only for large latencies — the model's table had it at 2 048/2 048 and for 480; the sweep adds
    480/512…1 024 and 1 024/1 024…2 048. The design holds; nothing to revise.
- [x] 1.2 Add the output latency (ms, from `latency_smooth`) and the last callback size (frames) to the perf panel's audio rows in `src/apps/kt-app/src/app.rs` and the five catalogs (a permanent diagnostic; `i18n_tests.rs`/`font_tests.rs` stay green). Verify `cargo test -p kt-app i18n font` is green
- [x] 1.3 Probe on wine: build the Windows zip (`./scripts/release-build.sh --target windows`), and on a wine machine WITH an audio device (the owner's; the build container has none) open a copy of `src/fixtures/demo.ktproj` (our fixture, not the owner's project), draw a region, place the cursor before it, press Play; record the perf panel's latency, callback size and the "V skipped" rollback count during the freeze, plus the black box (`Ev::Wrap`/`Ev::Stall`). Verify the rollback count grows during the freeze (the hypothesis) and write the numbers here; if it does not grow, the cause is elsewhere — stop and revise
  - Pending: needs the owner's wine machine with an audio device (the build container has
    none). The perf panel rows of 1.2 ("Out latency … ms", "Callback frames …") are what to read.
  - Moved to owner-check C17 by the owner's word of 2026-12-21 (kkt-26.12.20 M10, "v.1. archive it"): the
    change is archived with this task open; the numbers, when he sends them, go to found-defects 16.

## 2. The display lap

- [x] 2.1 Write t900 and t902 in `src/libs/kt-engine/src/player.rs` (pure functions). Verify they are RED
  - They test the new `DisplayLap` API, so before 2.2 they did not compile; the behavioural red
    proofs are t901's head-wrap leg and t904 run with the old release (checked: "after a fold the
    key is 162000 — not at the region start 90000").
- [x] 2.2 Implement the display lap and the jump clamp in `src/libs/kt-engine/src/player.rs` (design D1–D3: the lap reported with the frame, forward-only within a generation, the target clamp after a jump kept in the `video_clock` state). Verify t900, t902, t22, t44, t56, t114, t134 are green
- [x] 2.3 Switch `draw_preview` (`src/apps/kt-app/src/app.rs`) to release by `(generation, display lap)`. Verify t901, t903 (now green), t117 and t114 are green
- [x] 2.4 Write t904 (live player, latency 9 600 frames injected before Play, three laps from a cursor before the region). Verify green on a debug build three runs in a row (it is timing-based like t117)
- [x] 2.5 Commit stages 1–2 (`cargo test -p kt-engine`, `cargo clippy -p kt-engine --all-targets` with no new warnings)

## 3. The program

- [x] 3.1 Write t905 in `src/apps/kt-app/src/layout_tests.rs` with the spec's PATH (harness: inject the latency, region by a ruler drag, cursor before it, Space, three laps). Verify green, and RED with stage 2.3 reverted
  - Red with 2.3 reverted: "the preview folded 2 times in three laps — the picture froze", the key
    stuck at 357 000 (the region's end). The harness drops the audio output and is the callback
    itself, so the latency is the test's, not a sound card's.
- [x] 3.2 Extend the live scenario `src/scripts/live/loop.py` with "Play from outside the region": cursor before the region, Space, `kt_live.step` screenshots at the start, mid-lap and after two folds; the preview colour must change with the region's clips. Verify `./scripts/live-check.sh loop` is green (on a machine with an audio device; the scenario reports "no playback" otherwise)
  - Green under Xvfb here (a virtual output plays): steps 05–09 in `target/live-out/loop/`. The
    first run caught the scenario itself: a drag from 6 s grabbed the old region's end and left the
    cursor INSIDE; the region now starts at 6.5 s and the step asserts that Play jumped. The
    virtual output's latency is 0 ms, so this run proves the path, not the latency — t905 and the
    owner's wine run (1.3/3.5) do.
- [x] 3.3 Correct `src/apps/kt-app/AGENTS.md` line 23 ("a rollback ≤2 cells is ignored" — the ratchet has had no size tolerance since R.14 item 14) and name the display lap there. Verify `features-index.py --check` and `specs-user-path.py --check` are green
- [x] 3.4 Run the UI guards of the ui-reach and ui-timeline specs (`reach_tests.rs`, `layout_tests.rs`) and `cargo test --workspace --no-fail-fast`. Verify green; commit stage 3
  - `cargo test --workspace --no-fail-fast`: 1146 passed, 4 red. t476, t411, t640 are load flakes of the
    full parallel run (each green alone; t640 is the sqlite "database is locked" the `t640-sigbus` branch
    works on). t804 was red from this round's stage-0 proposals: `render-window-v1-parity` and
    `shared-window-shell` named live scenarios not yet on disk; they now name them by task, and t804 is
    green.
- [x] 3.5 Ask the owner to repeat item 1 on wine with the new build (Play from outside, a second region); record his answer in `docs/user-feedback.md`
  - Asked in owner-check C17 since 2026-11-25 (kt26.12.08); by the owner's word of 2026-12-21 the change is archived
    with the answer still to come - the row stays open until it does.

## 4. Finish

- [x] 4.1 Run `./scripts/finish.sh` from `src/`. Verify it is green and record the version `vYY.MM.DD-hash` and the live screenshots of 3.2 here
  - VERSION kt26.10.28-8ced70e8. Live: `loop` green on the rerun (its old step 2, the click right of the
    region, read a stale playhead sample once under 4 parallel workers); `trans` red twice in the
    parallel run ("cursor placed … 0 ≈ 360000": the ruler click not applied under load), green alone;
    neither path touches the display clock. Screenshots: `target/live-out/loop/05-step-outside-region.png`,
    `06-step-outside-cursor.png`, `07-step-outside-start.png`, `08-step-outside-mid-lap.png`,
    `09-step-outside-after-folds.png`.
- [x] 4.2 After archiving: append the "why" (release by the display lap, not the head's wrap; the jump clamp; the wine latency numbers of 1.3) to `openspec/specs/transport/design.md`
  - Done at the archive, 2026-12-21, without the wine numbers: the probe (1.3) was never run on a machine with a sound
    device - it is owner-check C17's.
