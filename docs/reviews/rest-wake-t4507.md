# Review: rest-wake-t4507 — 0622fecc0327875ba30922c6224c57195141aed3 (fx-graph's branch `rest-wake-t4507`, on orch `56984ccc`) — 2026-12-17

Reviewer: spec. Scope: the test t4507 (`src/apps/kt-app/src/program_tests.rs:323-414`) and row 1204, read with orch
`c2e43ecc` (the review's A29 of the image's paper). The product's code is not touched: `git diff --stat 7276dfa1 56984ccc`
over kt-app, the libs and kt-cli's sources is empty, as the row says.

**Verdict: merge-ok 0622fecc0327875ba30922c6224c57195141aed3 — into orch; then the third finish run. merge-ok
c2e43ecc.** No blocker; three advisories, words only.

## Checked and fine

- **The cause**, read before the sha (in `win-gpu-export.md`, the section of 361e1652) and the row's: the rest loop ended
  at the first frame with nothing scheduled while the audio thread was still inside the device's open;
  `post_audio_errors` (`src/apps/kt-app/src/app.rs:3871-3874`) posted the failure on a later frame, and `rest_wake`
  (`:3153-3160`) asked for the line's end — 6003.79 ms is `STATUS_TTL_MS` less about a millisecond and the five `plus`
  adds. A warning in the bell and a line for six seconds when the device does not open is the design (kept-mix-settle
  D5).
- **The wait** (`program_tests.rs:343-346`): `OutputCtl::open` — the device opened — or a notice in the bell — it did not.
  True on a machine with a device, where `open` turns true and no notice comes. Bounded by the deadline: `until` is
  `step_until` (`src/apps/kt-app/src/layout_tests.rs:34-41`), which steps on `kt_time::test_deadline()` and says what
  never happened.
- **The line aged** (`:371-374`) as t4615 ages it (`src/apps/kt-app/src/idle_tests.rs:2349-2356`). `warn` writes the bell
  and `status` and nothing else (`app.rs:4279-4285`), so one timestamp moved back by `STATUS_TTL_MS + 20` takes the wake
  away. No six seconds: 0.54 s with the device hidden, and under wine the first run of the orchestrator's loop —
  `Summary [ 2.822s] 1 test run: 1 passed` (`wine/t4507fix-1-0622fecc.log:294`).
- **The settle waited for** (`:378-386`): `kt_time::rest::reached_by(deadline, "audio-render")` polls each millisecond
  to the deadline and on failure says who is busy (`src/libs/kt-time/src/rest.rs:281-283`, `:302-314`); then
  `preview_current`, or no executor, by `until`. Why it is there: the first shape of the fix, the wait alone, was red 3
  of 3 with a real device on the host — a callback's block moved the playhead at the pause, and its frame was composed in
  the hover. The settle closes that by construction.
- **The assertions are as they were.** The diff ends before the rest loop; `next(&h) > 3600 s`, the composites equal,
  and the meter's `seq` and `post` unmoved after the 300 ms are untouched.
- **The reading put in again** (`:389-400`). The hand's record carries `frames: -1`; where the meter's own last pass
  replaced it, the reading goes in again with nothing in flight, and the pause's keeping of the measure is asserted where
  the record is still the hand's — a new assertion. In 40 captured runs with a device the branch was not taken: a safety
  net that says so on stderr is right for a test whose subject is the rest.
- **The class**: "of kt-app's tests that call `play()`, t4507 alone reads a rest after it" — as my grep found: the other
  readers of `repaint_delay` (t1148, t3280, t4357, `canvas_view_tests`, the users of `next_repaint`) do not play.
- **Row 1204**: the old loop's count — 3 red of 15, runs 7, 11 and 14 with their numbers; the host's counts on the final
  text; and three things found on the way, left in the row (the harness's audio build carries 0 clips, so the meter is
  never fed; `pipeline-warm` never rests on the host; row 1189's open part).
- **c2e43ecc**: A29 — row 1187 cites `src/scripts/ffmpeg-test.sh:51` now.

## Advisories

- **A1. Six runs say little by themselves.** If the fix did nothing, six green under wine would still happen in one loop
  of four (0.8⁶ = 0.26): the old test was red 3 of 15. The proof is the reading — the wait ends after the bell, and the
  bell's line is aged before the rest is read — and the third finish run's job adds one. Say so in the row when the
  count is written, or let the loop pass the old one's 15.
- **A2. The wait ends on any notice** (`:345`). `app.notices.len() > notices` is true for a notice of another kind posted
  in those steps — the same race, narrower. Name the device's: the notice whose text is `AUDIO_DEVICE`'s, or the status
  entry `warn` set.
- **A3. One environment is not named.** The row names wine, the host with the device hidden and the host with a real
  device. The CI's Linux job runs the workshop with `cargo nextest run --workspace` on a runner that has no sound device
  (`.github/workflows/ci.yml:110`): the race lived there too, and a red of t4507 in that job's log is this row's.
