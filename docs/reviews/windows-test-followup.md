# Review: windows-test-followup at 31d64d43e9b9045d1a8d52573f1c2f6b49666312 — the second half of found-defects 859, the review's A1, A2, A4–A8, and the cure of 1212 (fx-graph's, branch `windows-test-followup`: `356c03a1`, `725082b8`, orch `685861ac` merged in as `31d64d43`) — 2026-12-22, 17:55

Reviewer: spec. Scope: the order `/tmp/kt-handover/order-fx-graph-859-followup.md` against my review of `501c04ad` and its re-check
(`docs/reviews/windows-test-real-runner.md`: A1–A8, the rule of the cfg lines). Nine files over orch's tip: `.github/workflows/ci.yml`
(+22/−8), `docs/found-defects.md` (+5/−5), `src/apps/kt-cli/tests/dist_guard.rs` (+51/−30), `src/scripts/dist-check.py` (+49/−17),
`src/scripts/live/_why.py` (+12/−2), `src/libs/kt-gpu/{CLAUDE.md, src/lib.rs, src/engine.rs, tests/pipeline_cache.rs}`,
`src/libs/kt-plugin-api/tests/math.rs`. The branch stands on orch's tip, so the merged tree is its own (tree `5e47c62a`). A review by
reading: no build, no test run; what ran were read-only scripts — the export's own guard on copies of the files its test copies. Line
numbers are the tip's. Numbers were not taken. The orchestrator's wine stand on this commit runs since 16:54; its word is his.

**Verdict: merge-ok 31d64d43e9b9045d1a8d52573f1c2f6b49666312 — on the stand's word, which is the orchestrator's by his own plan.** No
finding by reading. The rule of the cfg lines is kept as it was written: the one added line under `cfg!(windows)` and the unchanged
lines that read it are computed by hand on both sides below (section 1) — the class line is `(2, 2, 700)` against `(2, 2, 700)` under
Windows and wine, `(2, 2, 2)` against `(2, 2, 2)` on Linux. A1's and A2's rests, A4, A5, A6, A7 and A8 are taken where each was
asked (section 2). t4658's 27 drifts were planted here by a replica of the test, with the export's own guard: all red with the
message the test expects, 26 by one error and `upload-kept-longer` by two — as the commit says (section 3). Row 1212's cure is read
and holds: the three dead letters of `/proc`, the stand-in's `finally` (section 4). The trial merge into orch's tip `685861ac` was clean. Orch's tip is
`94d5eee1` now, with `pass-head-1260` in it, and there the merge conflicts in `docs/found-defects.md` — row 857 and rows 858–860 are
adjacent lines, each rewritten by its own branch; resolved by rows, the file beside (section 5); on both trees validate 76 of 76
and six guards rc 0. Three advisories, all words.

## (1) 859 — the class line, computed by hand on both sides

The walk, by the added lines of the branch's diff under `src/` (`git diff 685861ac 31d64d43 -- src | grep '^+.*cfg'`): one line,
`math.rs:63`. Two unchanged lines read it, and one unchanged line skips the guard's test under Windows; all four are computed.

- `:62-64`: `fn bound(name: &str) -> u64 { if cfg!(windows) && name == "pow(10, x)" { 700 } else { 2 } }` — the rule narrowed from the
  prefix `pow(` to the one forward that measures, as the order left it to the author to decide.
- `:175-176`, the class line: `let pow = if cfg!(windows) { 700 } else { 2 }; assert_eq!((bound("sin"), bound("pow(2, x)"),
  bound("pow(10, x)")), (2, 2, pow), "the classes");`

| | under Windows and wine | on Linux |
|---|---|---|
| `bound("sin")` | 2 — not the name | 2 |
| `bound("pow(2, x)")` | 2 — `"pow(2, x)" == "pow(10, x)"` is false | 2 |
| `bound("pow(10, x)")` | 700 | 2 |
| the left of `assert_eq!` | `(2, 2, 700)` | `(2, 2, 2)` |
| the right | `(2, 2, 700)` — equal, green | `(2, 2, 2)` — equal, green |

- `:177-178`, the sweep — `t.worst > bound(t.name)` — by the numbers the stand and the runner printed (row 1191, row 859): under
  Windows `pow(10, x)` 350 ≤ 700, `pow(2, x)` 1 ≤ 2 (1917 of 20000 points), and every other tally as it was before the first cure:
  the f32 forwards' names begin with `powf(`, `exp10f`, never `pow(`. On Linux every tally at most 1 (the author's 21 of 21).
- The module's words (`:7-13`, `:56-61`) say the same: `pow(10, x)` on Windows at 700, twice what it measured; `pow(2, x)` keeps two
  everywhere.
- `dist_guard.rs:2308-2311`, t4658's skip (unchanged): under Windows it prints and returns before any of the 27 cases runs.
- The first cure's line — left `(2, 700, 700)`, right `(2, 2, 700)`, red on the stand — is gone with the prefix.

## (2) The letters of the first review

- **A1's rest** — `pipeline_cache.rs:60-62`: t2125 opens its device by `kt_gpu::headless_or_skip()` and builds its engine by
  `expect("an engine on an adapter the engine takes")`: a refused adapter skips by the door's words, a taken one owes an engine.
  Row 858's State cell says it was paid.
- **A2's rest** — "ten tests built an engine": `kt-gpu/src/lib.rs:377` and `kt-gpu/CLAUDE.md:441`.
- **A4, the workflow's WER steps** (`ci.yml`): (a) `continue-on-error: true` on the LocalDumps step (`:404`); (b)
  `New-ItemProperty -Path $wer -Name DontShowUI -Value 1 -PropertyType DWord -Force` (`:414`); (c) the policy key read and printed,
  not set (`:426-430`) — `Get-ItemProperty … -Name Disabled -ErrorAction SilentlyContinue`, then
  `Write-Output "WER's policy key Disabled: …"`, "not set on this image" when the key is not there; (d)
  `ProviderName = 'Application Error', 'Windows Error Reporting'` in the `Get-WinEvent` table (`:457`); (e) the log written by
  `[System.IO.File]::WriteAllText((Join-Path $env:GITHUB_WORKSPACE 'wer-application.log'), $text)` (`:466-467`) — UTF-8 with no
  BOM, in the workflow's root by an absolute path; `Write-Output $text` keeps it in the job's log. All of PowerShell 5.1.
- **A5, the guard and t4658** — `dist-check.py`, `check_windows_test_wer` (`:603-704`): the step that may not fail the job
  (`continue-on-error: true`), WER on (`Disabled` 0), no dialog (`DontShowUI` 1), the policy key's path, `WER_SINCE` in ascii, the
  two providers, the reading step before the upload; the upload of the dumps is found by its `wer-dumps/` path, and each of its
  lines — the log taken, `if: failure()`, `retention-days: 3` — is its own error. One drift, one error.
- **A6** — row 1191's Verdict cell points at 859 ("the class of `pow(10, x)` — 700 — is Windows' by `cfg!(windows)` … the words
  above … are of 2026-12-17"); row 860 names no version of nextest ("the source of the nextest the runner's log printed for that
  run").
- **A7** — `test_engine()` (`lib.rs:351-373`) asks the crate's door first (`test_door`, `:381-393`): under `KT_REQUIRE_GPU=1` a
  refusal and a missing adapter say the door's words, one voice. After the door, the only `Unsupported` `new` can return is "the
  process is exiting" (`compiled.rs:357`, `:378`) — the comment says so and the skip without the flag is right. The crate's note
  (`kt-gpu/CLAUDE.md:434-437`) says the predicate is one of three places that know WARP's name; by grep they are three:
  `engine.rs:1601`, `compute.rs:174` (`compute_rank`) and `kt-app/src/app.rs:13330`.
- **A8** — t4656 (`engine.rs:5143-5148`): under `KT_GPU_ALLOW_WARP=1` it prints "skipped: …" and ends, as a door does.
- Row 859's State cell carries both halves: the hand's numbers on each side, what the sweep is to read on the stand and the runner,
  "the Windows side is not written here: the stand is the orchestrator's".

## (3) t4658 on planted drifts — run here by a replica

The test copies `FILES` into a folder and runs the repository's `dist-check.py --check --root` on it; each of its 27 cases plants a
drift with four helpers (`remove_step`, `step_after`, `edit_after` behind a step's head) and wants red with a message. The replica
(`/tmp/spec-r62-wtf-XlWI3b/drifts.py`, its folder of copies moved out of the export to `/tmp/spec-r62-wtf-t4658-copy`) reads
`FILES` and the 27 expected messages from the test's own source, plants each drift the way the helpers do, and runs the export's own
guard. Result: the unchanged copy green; **all 27 red with the message the test expects**; 26 name one error, `upload-kept-longer`
names two — "every artifact upload needs `retention-days` of 3 or less" and the specific one. The eight new cases
(`dumps-may-fail-the-job`, `wer-dialog`, `wer-turned-off`, `wer-policy-not-printed`, `wer-since-in-utf8`, `wer-of-any-provider`,
`wer-after-the-upload`, `wer-log-in-utf16`) are each one error. A lesson of this run, mine: a work copy inside the export turned the
guard red by "exactly one build container" — the copy's own two Dockerfiles were found by the walk.

## (4) Row 1212 — the cure

- **What it was** (the author's measurement, read): the test binary launched directly, 2000 times — 26 red, 17 at line 23 and 9 at
  line 24, each 30 s. Read from `/proc` every 2 ms: the child died at the kill within 3 ms and went `x` or `R`, `Z`, `X`, gone. The
  wait ended on the `Z`; the ask behind it met the `X`; `_alive` knew one dead letter.
- **The cure** — `_why.py:32-46`: `_dead(state)` — `Z`, `X` and `x` are dead; `_alive` asks it. `dead()` (`:106-114`) is the same
  body: once a child was seen, dead is "no alive child" — so at the `Z`, at the `X` and after it the answer is the same. The stand-in
  of t3239 (`dist_guard.rs:1523-1546`): the letters are asserted by name (`all(_why._dead(c) for c in "ZXx")`, none of `RSDtTIPW`)
  BEFORE the supervisor is started; the supervisor is killed in a `finally` — a failed ask costs no 30 s and leaves nothing.
- **Not the two cures the order named** — SIGKILL or a bounded wait: "the child was never the one that lived". Right by the reading:
  the wait was not too short, its answer was taken back.
- Row 1212: five cells; fixed, with the numbers before and after (2000 and 2400 launches, 0 red; the race forced open: 660 000 asks,
  none gone back) and one thing seen on the way, named as not this test's.

## (5) The merges

- Into orch's tip `685861ac` (the branch's base): clean — the merge-base is orch's tip, the merged tree is the branch's
  (`5e47c62a`). On a full export of it: `openspec validate --all --strict` 76 of 76 (54 active and 22 specs); six guards rc 0 —
  `features-index`, `live-coverage`, `specs-user-path`, `ktprompts-index`, `capture-guard` and `dist-check` (from the export's root,
  by the export's own script).
- **Orch's tip moved while this was written — `94d5eee1` (17:55: `pass-head-1260` merged as `52a361a2`, my review of it as
  `94d5eee1`).** The merge of the branch into it: one conflict, `docs/found-defects.md` (tree `7981d70d`) — (1) rewrote row 857
  and this branch rewrote rows 858–860, and they are adjacent lines. Resolved by rows (`resolve12.py`): orch's file — (1)'s rows
  857, 1260, 1261 and the new 1262–1264 — and this branch's rows 858, 859, 860, 1191, 1212 over the base's; no row is changed by
  both sides; no other line differs; 582 lines. The file: `/tmp/spec-r62-wtf-XlWI3b/fd-resolved-orch.txt` (byte-equal to
  `fd-resolved-1-2.txt`, resolved against (1)'s own tip, tree `2becb108` — so the order of the two merges does not matter). On the
  tree `7981d70d` with it in place (`/tmp/spec-r62-wtf-orch-S1mO3K`): validate 76 of 76, six guards rc 0.

## Advisories — words

- **B1.** `dist-check.py:618`, a comment: `# check_windows_has said it` — `check_windows`.
- **B2.** What the guard holds of the reading step: the file (`WriteAllText` of `wer-application.log`), not its print into the job's
  log — `Write-Output $text` can go and the step's doc still says "into the job's log". And of the policy key: the path of the
  `Get-ItemProperty`, not the `Write-Output` of its value. Two lines in the guard, or two words in the doc.
- **B3.** t3239's python waits are bounded by 600 s of the wall (`deadline = time.time() + 600`, `:1529`), as before the commit —
  not by `kt_time::test_deadline()` (t1671): the Rust side could pass its deadline in. The commit's `finally` is what the row
  needed; this is the file's next touch.


## Not verified — what a run would tell

- **t4181's class line and sweep on the orchestrator's wine stand** (running since 16:54 on this commit) and on the real runner —
  the Windows column of section 1 is computed, not run.
- t4658 itself (27 cases through `cargo nextest`), t3239, t4656, t4657, t2125 on its three adapters, kt-plugin-api's 21 and
  kt-gpu's 161: the author's numbers, not run again here.
- Every WER step: none ran anywhere; the first run is the owner's next push of master.
- Row 1212's 2000 and 2400 launches: the author's.
