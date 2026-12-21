# Review: the cures of found-defects 858, 859 and 860 — the first complete run of `windows-test` on the real runner — 501c04adf41b4c442a25f9eab4f1b43bc48aba66 (fx-graph's, branch `windows-test-real-runner`, from orch `1a024cbd`) — 2026-12-21 10:05

Reviewer: spec. Scope: one commit, 13 files, +399/−79 — `src/libs/kt-gpu/src/engine.rs` (+129), `src/libs/kt-gpu/src/lib.rs` (+43),
five test files of kt-gpu, `src/libs/kt-gpu/CLAUDE.md`, `src/libs/kt-plugin-api/tests/math.rs`, `.github/workflows/ci.yml` (+70),
`src/scripts/dist-check.py` (+71), `src/apps/kt-cli/tests/dist_guard.rs` (+57), `docs/found-defects.md` (+4/−3). The trial merge into
orch `ec1929e5` is clean in twelve files and conflicts in `docs/found-defects.md` alone, in two hunks; with the rows resolved as section 6
says, on an export of the merged tree `openspec validate --all --strict` 75 of 75 and six guards rc 0. A review by reading and by the
static guard run on planted drifts; no build, no test, no step of the workflow run.

**Verdict: merge-ok 501c04adf41b4c442a25f9eab4f1b43bc48aba66, with the conflict resolved by row as section 6 says — not by hunk.** No
finding in the code: the predicate is the old test moved, the door asks it, the ten tests skip on a refused adapter and panic under
`KT_REQUIRE_GPU=1`, t4656 and t4657 hold the predicate and the door without a device, 859's class is Windows', and the guard is red on
each of t4658's nineteen classes (run here on the planted lines). Advisories: A1 one door of the class walk is misclassified in row 858
(`pipeline_cache.rs`), A2 "nine" where ten are named — in the row, in two comments and in the commit's message, A3 the two hunks of the
conflict and the file with the resolved rows, A4 four words of the workflow (the setup step's guarantee by the workflow, a dialog, the
policy key, the provider of the events), A5 what t4658 does not hold, A6 two rows and a number, A7 two voices and three copies, A8 one
assertion that could say so.

## What the commit is

- **858.** The engine's refusal of an adapter is one public predicate, `GpuFxEngine::engine_refusal` (`engine.rs:1600-1608`), the test
  `build` makes, asked before anything is built (`:1615`). One door asks it: `kt_gpu::test_door` (`lib.rs:382-394`) and
  `kt_gpu::headless_or_skip` (`:401-410`): an adapter the engine refuses prints `skipped: the only adapter is …, which the engine refuses: …`
  and ends the test; under `KT_REQUIRE_GPU=1` a panic, as with no adapter. `test_engine()` asks the predicate before it builds
  (`:363`). Five test files took the door; t4656 (`engine.rs:5141`) is the predicate on assembled adapters; t4657 (`:5163`) is the door's
  words and the two flags, each in a child of the test.
- **859.** `bound()` widens the class of `pow` under `cfg!(windows)`, not under wine (`math.rs:60-62`); the class line of t4181 asserts
  `(2, 2, 700)` on Windows and `(2, 2, 2)` elsewhere (`:173-174`).
- **860.** The `windows-test` job keeps WER's evidence: a `shell: powershell` step before the tests turns WER on and sets LocalDumps
  (`ci.yml:393-420`); at a failure a step prints the Application log's errors since that moment into the job's log and into
  `wer-application.log` (`:432-453`); an upload takes the dumps and that log, kept three days (`:455-466`). The guard:
  `dist-check.py`'s `check_windows_test_wer` (`:572-639`, called at `:1083`) and t4658 (`dist_guard.rs:2273-2313`).
- **Row 1212**: the flake of `kt-cli::dist_guard t3239`, found on the way, not understood, not ordered.

## (1) `engine.rs` — the predicate is the old test, moved

- The condition is the same three conjuncts in the same words: the name lowercased contains `microsoft basic render`, `!compile_only`,
  and `KT_GPU_ALLOW_WARP` is not `1` (`engine.rs:1601-1603`; the removed block stood right after `info`, with the same three lines); the
  error is the same
  `GpuInitError::Unsupported(format!("{} (software D3D12): no picture", ai.name))`. On a card, on lavapipe, on a GL adapter the predicate
  is `Ok(())` and `build` goes on as it did; `GpuBackendInfo`'s `software` flag keeps its own `|| name_l.contains("microsoft basic render")`.
- What moved is the place inside `build`: before, the refusal stood after `let info = GpuBackendInfo {…}`; now it is `build`'s first
  statement. Nothing stands between the two places that a real adapter would miss — `info` is a struct of the adapter's facts, no side
  effect, no log, and the context (the device, the queue) was made by the caller before `build` in both versions. `compile_check`
  (`build(ctx, true, false, false)`) still runs on WARP: t1650's door is `new_d3d12()`, and t4656 holds the `compile_only` branch.
- `test_engine()`'s `.and_then(|()| GpuFxEngine::new(ctx))` asks what `build` asks again — two asks, one answer; it changes no outcome.

## (2) The doors — the class walked

The fifteen files of `libs/kt-gpu/tests/` that opened `GpuContext::new_headless()` before the commit, on the branch:

| File | Its door on the branch | Class |
|---|---|---|
| `arbiter.rs` | `context()` is the door (`:34`) | the predicate |
| `own_waits.rs` | `context()` is the door (`:20`) | the predicate |
| `exit_begins.rs` | t3604 takes the door (`:11`) | the predicate |
| `llvm_gate.rs` | t4551 and t4552 take the door (`:23`, `:58`); the second device (`:35`) stands behind it | the predicate |
| `exit_while_warming.rs` | the child takes the door and ends with exit 0 and its words (`:18`); the parent takes it (`:39`) and reads the child's line (`:53-57`) | the predicate |
| `compute_shared.rs` | t3817: `shares_display()` is false on a software adapter (`:84-87`) | the compute share's refusal |
| `stream_held.rs` | `shared()`: the same (`:40-43`) | the compute share's refusal |
| `gl_context_holder.rs` | GL only (`:17`, `:156`, `:211`) | nothing needed |
| `prewarm_gl.rs` | GL only (`:26`) | nothing needed |
| `gpu_errors.rs` | t2720: a device and no engine, the flag honoured (`:13-17`); t2721 through `test_engine()` (`:52`) | nothing needed |
| `one_instance.rs` | t2087: contexts only (`:10`); the flag is not read there | nothing needed for the refusal |
| `pass_time.rs` | behind `test_engine()` (`:81`); the bare device of `:139-147` is behind it too | the predicate, by `test_engine()` |
| `export_ring.rs` | behind `test_engine()` (`:183`) | the same |
| `local_cost.rs` | behind `test_engine()` (`:126`) | the same |
| `pipeline_cache.rs` | t2125: its own door, `GpuContext::new_headless().ok().and_then(\|c\| GpuFxEngine::new(c).ok())` (`:59-62`) | R.31's pattern — A1 |

- **The three environments.** No adapter (the wine stand): `new_headless()` is `Err`, the door says `wgpu adapter unavailable (…)`, as the
  old doors did. lavapipe (the Linux job): the predicate is `Ok`, the test runs. WARP alone (the real runner): the predicate is `Err`, the
  door prints its line with the adapter's name, the test ends — and under `KT_REQUIRE_GPU=1` it panics; no job of the CI sets the flag
  for `windows-test` (`ci.yml:107`, `:194`, `:578` are the `test`, `ffmpeg-test` and `windows-picture` jobs). `KT_GPU_ALLOW_WARP=1` lets
  WARP through and the door stands open, as before.
- **The children.** t2129's child is the test's binary again: on a refused adapter it prints the door's line and calls `exit(0)`
  (`exit_while_warming.rs:18`); under the flag it panics, the child ends by 101, and the parent's `assert!(out.status.success())` is red.
  t4657's children are the lib's own binary with `--exact` (`engine.rs:5194-5209`); the parent clears `KT_REQUIRE_GPU` and
  `KT_GPU_ALLOW_WARP` and sets each child's own (`:5203-5205`); the child that requires the GPU catches the panic in itself
  (`:5184-5190`) and ends by 0. No timing in either.
- **Read on the way, outside the fifteen:** `offline_engine()` (`lib.rs:197-198`) is `.ok()` — `None` on WARP, kt-app's harness answers
  `no_device()`; the three `new_d3d12()` doors (`tests/compute_host.rs:112`, `:123`, `fx-video-codec/tests/codec.rs:612`) open the D3D12
  device and compile shaders on it, or run the compile check, which is not refused; kt-app's `idle_tests.rs` t4482 and t4482c (`:1839`,
  `:2209`) put egui_wgpu renderers on a device; the crate's own t2025 (`pass_time.rs:561`) is a device. None builds an engine that
  would be refused.
- **The numbers, without a run:** kt-gpu 165 `#[test]` less 4 ignored = 161 (the parent 159, plus t4656 and t4657); kt-plugin-api 21;
  `dist_guard.rs` 37 (the parent 36, plus t4658) — the author's three.

## (3) The steps of `ci.yml`, by reading

- **Where they stand.** The job's default shell is bash (`:361-363`); the setup step comes after the junction `D:\kt` and before the tests
  (`:393`, `:422`); the reading step and the upload carry `if: failure()` (`:437`, `:458`). Both PowerShell steps have no
  `working-directory`, so their directory is the workflow's root: `Tee-Object -FilePath wer-application.log` (`:453`) writes there, and
  `upload-artifact` reads `wer-dumps/` and `wer-application.log` (`:462-464`) from the root where `nextest-windows.log` is written by
  `tee ../nextest-windows.log` from `src` (`:430`) and read (`:473`). The lesson of A1 (icd-registry) holds: no step writes `../x.log`.
- **PowerShell 5.1.** `Join-Path`, `New-Item -Force`, `New-ItemProperty -PropertyType ExpandString|DWord`, `Set-Service -StartupType`,
  `Start-Service`, `Out-File -Encoding ascii`, `Get-WinEvent -FilterHashtable` with `Id = 1000, 1001`, `Tee-Object -FilePath` — all of
  5.1. `shell: powershell` is 5.1 on windows-latest. The BOM the author guards against is real: 5.1's `utf8` writes one, and a BOM
  before `WER_SINCE` hides the name from the runner; `-Encoding ascii` is right.
- **The administrator.** `HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting` and its `LocalDumps`, `Set-Service`, `Start-Service`
  need the administrator's token, which the runner has. The global `LocalDumps` key is the documented one; `DumpFolder` as `ExpandString`,
  `DumpCount`, `DumpType` 1 are the documented values.
- **The setup step's end.** GitHub prepends `$ErrorActionPreference = 'stop'` and appends `if ((Test-Path -LiteralPath
  variable:\LASTEXITCODE)) { exit $LASTEXITCODE }`. The script's first line puts the preference back to `Continue` (`:404`), every
  command is a cmdlet, so a refused registry write, a service that will not start or a file not written is written to the error stream and
  the step goes on; `$LASTEXITCODE` is never set, so the step ends by 0. What can still fail it is a terminating error — a .NET exception —
  and then the tests do not run at all (A4).
- **The reading step.** `WER_SINCE` unset — the step says so and ends by 0 (`:440-443`). `Get-WinEvent … -ErrorAction SilentlyContinue`
  with nothing found is `$null` — the step says "WER saw no application error…" and ends by 0 (`:446-449`). Otherwise the events are
  printed and teed. The upload's `if-no-files-found: warn` makes an empty `wer-dumps/` and no log a warning, not a failure.
- **What the steps cannot show until they run:** whether WER is on, on the image, by a policy the step does not touch; whether a dialog
  holds a dying test; whether the dumps land in the folder; the seconds a dump costs (A4).

## (4) The guard and t4658

`check_windows_test_wer` strips each step's `name:` line and its comments before it looks (`dist-check.py:586-587`), so a key in a name
or a comment is not a check met — the lesson of icd-registry, and t4658's eighth case plants exactly that (`key-in-a-comment`). The
test copies the tree and runs the guard on each planted drift through `assert_each_is_caught`.

**Run here:** the commit's own `dist-check.py --check` on an export of its tree, with each of the nineteen drifts planted in
`ci.yml` by a script — each red with the message t4658 expects (`no-dumps-step`, `dumps-after-the-tests`, `dumps-in-bash`, `full-dumps`,
`dumps-of-another-folder`, `dumps-uncounted`, `no-since`, `key-in-a-comment`, `no-wer-step`, `wer-before-the-tests`,
`wer-at-any-outcome`, `wer-of-one-id`, `wer-since-not-read`, `wer-log-not-written`, `wer-log-outside`, `dumps-not-uploaded`,
`log-not-uploaded`, `upload-at-any-outcome`, `upload-kept-longer`), and green on the workflow as it stands. The script and its output:
`/tmp/spec-r62-wtr-6GGmIZ/drifts.py`. Two drifts (`dumps-not-uploaded`, `upload-at-any-outcome`) are named by two errors, not one.

**Five drifts t4658 does not name, each green on the planted line** (A5): `-Encoding ascii` → `utf8`; `Disabled -Value 1`; the reading
step moved after the upload step; the `$ErrorActionPreference = 'Continue'` line removed; `-ErrorAction SilentlyContinue` removed.

## (5) 859

The class of `pow` is Windows' by `cfg!(windows)` (`math.rs:61`): the CRT's own `pow`, 350 ulps at the worst on the wine stand and on the
real runner alike (rows 1191 and 859). Under wine the bound was 700 before and is 700 now — green before by wine's C, green now by
Windows' class; on the real runner the red becomes green at the next push of master; on Linux and in the other libms the bound stays 2.
The module's words say why (`:55-59`). One place still says the opposite (A6).

## (6) The conflict — resolve it by row, not by hunk

The trial merge conflicts in `docs/found-defects.md` alone, in two hunks. **Each hunk mixes rows only orch changed with rows only the
branch changed**, so "take theirs" or "take ours" on a hunk loses a row:

| Hunk (the merged file) | Rows | Who changed what | The resolution |
|---|---|---|---|
| `:354-364` | 857 | orch alone (the seek-in-pass fix, `2534281f`) | **orch's** |
| | 858 | orch: the Item cell, "Nine" → "Ten"; the branch: the State cell | **mixed:** orch's Item, the branch's State (with "ten", A2) |
| | 859, 860 | the branch alone (the State cells) | **the branch's** |
| `:576-584` | 1209, 1210, 1211 | orch alone (`4e28ef4a`) | **orch's** |
| | 1212 | the branch alone (new) | **the branch's**, after 1211 |

- "Take theirs" on the first hunk reopens 857 and brings "Nine" back; on the second it puts 1209 and 1210 back to the texts before
  `4e28ef4a`. "Take ours" on the first loses the cures of 859 and 860; on the second it loses 1212.
- Two files with the resolved rows, made by script from the three sides: `/tmp/spec-r62-wtr-6GGmIZ/row-858-full.txt` (orch's Item; the
  Where cell with "ten"; the branch's State with "The ten on this host", "where the ten are to print", and `pipeline_cache.rs` taken out
  of the `test_engine()` list — A1) and `row-858-minimal.txt` (orch's Item, the branch's cells as they stand); and the whole file with
  both hunks resolved by the table above: `fd-resolved-full.txt`, `fd-resolved-minimal.txt` next to them. The whole file equals orch's
  with rows 858, 859 and 860 changed and 1212 added after 1211 — nothing else.
- On the merged tree with `fd-resolved-full.txt` in place of the marked file: validate 75 of 75 strict, six guards rc 0, no marker left;
  the four rows are five cells, as the header.

## Advisories

- **A1. One door of the class walk is misclassified in row 858.** The row puts `pipeline_cache.rs` under "an engine only after
  `test_engine()` stood"; the file never calls `test_engine()`. t2125's door is its own (`tests/pipeline_cache.rs:59-62`): on ANY failure
  of `GpuFxEngine::new` it prints `skipped: no wgpu adapter` and returns — on WARP, which is the row's case, and on a real card whose
  shader does not build, which is R.31's case, the one `test_engine()`'s own words forbid (`lib.rs:347-350`: "ALWAYS a failure, not a
  skip"). It reads no flag: under `KT_REQUIRE_GPU=1`, which the Linux `test` job sets, a broken build there is a green skip. It is not this
  commit's, and it is green on the runner by that door. **Fix:** the row's words (in `row-858-full.txt`); at the file's next touch two
  lines — `let Some(ctx) = kt_gpu::headless_or_skip() else { return }; let plain = GpuFxEngine::new(ctx).expect("an engine on an adapter
  the engine takes");`.
- **A2. "Nine" where ten are named.** Row 858's own list names ten tests (arbiter's five, t3604, t2129, t4551, t4552, t2864) and its State
  cell says "10 of 10 pass". "Nine" stands in the branch's State cell twice ("The nine on this host", "where the nine are to print"), in
  the Where cell on both sides ("the nine build an engine with `expect`"), in `lib.rs:378` and in `kt-gpu/CLAUDE.md:437`, and in the commit's
  message, which cannot change. **Fix:** ten in the five places; the two comments at the next touch of those files.
- **A3. The conflict:** section 6.
- **A4. Four words of the workflow.** (a) The setup step's "never fails the job" is by the script's manners (`$ErrorActionPreference =
  'Continue'`, `:404`), not by the workflow: a terminating error ends the step by 1 and the tests do not run. **Fix:** `continue-on-error:
  true` on the step (`:393`), and a line in the guard for it. (b) A dialog of WER can hold a dying test; the step does not set it off.
  **Fix:** `New-ItemProperty -Path $wer -Name DontShowUI -Value 1 -PropertyType DWord -Force`. (c) A policy key —
  `HKLM:\SOFTWARE\Policies\Microsoft\Windows\Windows Error Reporting\Disabled` — outranks the one the step writes; if the image has it, the
  dumps never come and the reading step says "no application error". **Fix:** the step prints that key too, or sets it; judged at the first
  run. (d) `Id = 1000, 1001` catches any provider's events of those numbers; **Fix:** `ProviderName = 'Application Error',
  'Windows Error Reporting'` in the same table. And a convenience: 5.1's `Tee-Object` writes UTF-16 — the uploaded `wer-application.log`
  reads with `iconv -f UTF-16`.
- **A5. What t4658 does not hold** (section 4): the encoding of the `WER_SINCE` line — the author's own trap, a drift to `utf8` silently
  loses the moment and the reading step says "left no start time"; the reading step after the upload — the artifact then has no
  `wer-application.log`, a warning only; `Disabled -Value 1`. The other two are small. **Fix:** three cases in t4658 and their lines in
  the guard; and the retention check could read the same upload step as the paths check, so one drift is one error.
- **A6. Two rows and a number.** Row 1191 still says "`pow` at 700 under wine and only there": false since 859 — a pointer in its State
  cell. Row 860 names "nextest 0.131.0": the workflow installs the latest by `taiki-e/install-action` (`ci.yml:367-369`) and the Dockerfile
  pins 0.9.146 — the row's number should be the one the runner's log printed for the run it describes.
- **A7. Two voices, three copies.** Under `KT_REQUIRE_GPU=1` a refusal of `test_engine()` says "adapter '…' is present, but the GPU
  engine failed to build: unsupported adapter…" (`lib.rs:370-372`) where the door says "…which the engine refuses" — the door's words
  would do for both. And "the one predicate" is one of three places that know WARP by its name: `compute_rank`
  (`src/compute.rs:173-182`, the compute pick) and the app's software detection (`app.rs:13325`) have their own copies of the substring —
  they agree today; the crate's note (`CLAUDE.md:432-433`) could say so.
- **A8. t4656 asserts, not skips, under `KT_GPU_ALLOW_WARP=1`** (`engine.rs:5142`): no job sets it today; a guard that cannot run says so
  and ends — the crate's rule for doors.

## Not verified — what a run would tell

- Every WER step: none ran anywhere. The first run is the owner's next push of master; its first failure is the first time the module and
  the offset are in the log — or the first time the setup step's print shows what the image refused (A4).
- The path "an adapter stands and the engine refuses it": t4656 and t4657 hold it by assembled facts; the runner's ten are to print the
  door's line and pass at the same push.
- 859's green on the real runner: the same push.
- The author's numbers (161 of 161, 21 of 21, 37 of 37 and 36 of 37, t4658's nineteen) were not run again here; the counts by attribute
  agree.

## Re-check — §5 was not computed, and it is wrong — 2026-12-21, 12:15

The orchestrator's wine stand on `501c04ad` (10:32; 17 tests, 16 green) is red by `kt-plugin-api::math t4181` — by its own class
line, before the sweep is read: `src/libs/kt-plugin-api/tests/math.rs:173-174`.

- `bound(name)` is `if cfg!(windows) && name.starts_with("pow(") { 700 } else { 2 }` (`:60-62`) — every name on `pow(`, `pow(2, x)`
  among them.
- `:173`: `let pow = if cfg!(windows) { 700 } else { 2 };`
- `:174`: `assert_eq!((bound("sin"), bound("pow(2, x)"), bound("pow(10, x)")), (2, 2, pow), "the classes");`

**By hand, on both sides.** Under Windows (and so under wine): the left is `(2, 700, 700)`, the right `(2, 2, 700)` — red. Not under
Windows: `(2, 2, 2)` and `(2, 2, 2)` — green. Before the commit the line could not fail: it passed its flags by hand
(`bound("pow(2, x)", false)`, `bound("pow(10, x)", true)`), so the left was always `(2, 2, 700)`.

**What this review said, and where it failed.** Section (5): "Under wine the bound was 700 before and is 700 now — green before by
wine's C, green now by Windows' class"; the verdict: "859's class is Windows'"; "Not verified": "859's green on the real runner: the
same push". All three were written from `bound()` alone — its body was read, the line that reads it was not computed — and the
stand's own run of that line stood nowhere in "Not verified". A function's body is not its caller's value.

**The class, walked now.** The commit adds three lines under `cfg!(windows)`: t4658's skip (`src/apps/kt-cli/tests/dist_guard.rs`:
under Windows it prints and returns, elsewhere it runs — as this review read it, and the guard ran here), and t4181's two above. One
of the three was not computed.

**What the sweep will read once the class line is right** — by hand from the stand's and the runner's numbers (350 ulps at
`pow(10, x)`, 1 at `pow(2, x)`): `pow(10, x)` 350 ≤ 700; `pow(2, x)` 1 ≤ 2 if its class stays two, 1 ≤ 700 if it does not; every other
tally as the stand measured before the commit. A run tells — the follow-up's stand, before its merge.

**Rule for the next review.** A line that reads differently under `cfg!(windows)` — or under any predicate the stand does not share
with the target — is computed by hand on both sides, and the run of that line stands in "Not verified" by its name. The walk is by
the added lines of the diff (`git show <sha> -- src | grep -n "cfg"`), not by memory of what was read.
