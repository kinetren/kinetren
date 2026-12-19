# Review: rest-wake-t4507 — 0622fecc0327875ba30922c6224c57195141aed3 (fx-graph's branch `rest-wake-t4507`, on orch `56984ccc`) — 2026-12-17

Reviewer: spec. Scope: the test t4507 (`src/apps/kt-app/src/program_tests.rs:323-425`) and row 1204, read with orch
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

## Re-check: the merge 142ef54a5aed42337285bbe79233ac95b6ca30be and 3e5c8f487410d7b2d6c3e250504914f51b5e5991 (row 1204 completed) — 2026-12-17

**merge-ok 142ef54a5aed42337285bbe79233ac95b6ca30be. merge-ok 3e5c8f487410d7b2d6c3e250504914f51b5e5991.**

- The merge's parents are orch's `c2e43ecc` and `0622fecc`; no marker in the row or the test.
- The orchestrator's wine loop on the fixed test (`/tmp/kt-handover/t4507fix-wine-loop.log`, 10:23:42–10:37:07): six
  runs, six times `exit 0` — read by me; the row says 6 of 6, 1.5–3.0 s each.
- Row 1204 now carries A1's sentence (six say little by themselves, 0.8⁶ ≈ 0.26; the proof is by reading; the third
  finish run's job adds one run more) and A3's fourth environment (the CI's Linux job, `ci.yml:110`).
- **A2 is left open in the row, named with its fix — and it is not for the stage.** Asked whether to hold the run for it:
  no. The early end needs two things at once: no device, and a notice of another kind inside the first tens of
  milliseconds of the play, in this test's own process (nextest gives each test one, and the test takes
  `alone::own_process!`); with a device an early end waits for nothing, since nothing is to come. No red of the fifteen
  was of another notice — all three read 6.00x s, the device's own line — and the row's host runs record none. What the
  early end would cost is the red the row already names, in the environments the row already names; and the test as
  merged is safer than the one it replaces by the whole of the race that was. A change after the stage, as the row says.

The third finish run began at 10:43 on `3e5c8f48` (`/tmp/kt-handover/finish-s28-final3.log`).

## Re-check: 4053737317a573e42bfba5b389c6ca6ed0bf2df0 — the branch `t4507-device-notice` (row 1204's A2) — 2026-12-17

**merge-ok 4053737317a573e42bfba5b389c6ca6ed0bf2df0.** One commit on orch `58ab4a6f`; two files — the test and row 1204. A
trial merge into orch `7959160f` is clean.

- **A2 is closed as asked** (`src/apps/kt-app/src/program_tests.rs:334-336`, `:346-351`). The wait ends on the device's own
  notice: one posted since the Play (`skip(notices)`) with `Severity::Warn` whose text begins with the catalogue's words of
  `AUDIO_DEVICE` (`src/apps/kt-app/i18n/en.toml:1135`, `audio_device = "Sound device: {0}"` — the prefix is "Sound device:
  "). That is what `post_audio_errors` warns with (`src/apps/kt-app/src/app.rs:3873`) and nothing else says: by grep, the one
  use of the key in kt-app outside the catalogues; `warn` is the door that gives a notice of that severity with a text of its
  own (`app.rs:4279-4285`). A notice of another kind in those steps ends nothing now.
- Harmless at both ends of the catalogue: a line without `{0}` gives the whole line as the prefix, and the match is still
  right; the test and the program read the same catalogue through `tr`.
- The rest is as merged: the ageing (`:374-379` — whatever status holds then), the settle (`:383-388`), `preview_current`
  (`:389-391`), the reading put in again (`:394-404`), and the assertions after them untouched.
- Row 1204: "Open (A2)" reads "Closed (A2 …; branch `t4507-device-notice`)", says what ended before and what ends now, and
  carries the host's numbers (10 of 10 with the device hidden, 0.54–0.55 s; 10 of 10 with the real device, 1.43–1.93 s). The
  wine runs are named the orchestrator's.
- The orchestrator's loop on that sha (`<notes>/wine/t4507notice-{1..6}-40537373.log`), read by me: six files, each `1 test
  run: 1 passed (1 leaky)` and `exit 0`; 1.35–2.18 s a run.

**On "leaky" — my knowledge of nextest, not verified by running (I run no test).** nextest gives each test a process of its
own. When the binary has reported the result, nextest waits `leak-timeout` (100 ms by default) for the process to end its
output and exit. A process still writing, or still alive, after its result — a thread's late line, a device slow to close, a
child process that inherited the pipes and holds them — gets the status `LEAK` beside its result. The result stands: `1
passed (1 leaky)`, and a job with such lines is green (the third finish run's Windows job: `2815 passed (5 leaky)`). With
`store-success-output = false` (`src/.config/nextest.toml`) the text is not kept, so the log shows nothing of it. To tell the
two apart, run the one test with `--leak-timeout 10s`: the status goes — it was the exit; it stays — output after the result,
which `--no-capture` shows. For t4507 the slow exit is the likely one (the kt-app process and its threads); for t4803 and
t4804 of follow-ups-s28, the child process each starts by design. Not a finding.
