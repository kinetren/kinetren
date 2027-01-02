# Review: the first CI run of master, as registered — orch `7273cc32` and `7959160f` (documents only) — 2026-12-17

Reviewer: spec. Scope: `7273cc32` — the owner's message of 2026-12-17 (`docs/ktprompts/kkt-26.12.17.txt`, the registry's
M1), found-defects 855 and 856, row 103, `docs/user-feedback.md`'s entry, `docs/orchestrator.md`'s bullet and stage
paragraph; `7959160f` — `docs/owner-checks.md` (my four lines of the stage's close). Read against the logs of CI run
135374988666 on master `0a17e0fc` (`/tmp/kt-ci-logs-135374988666.mSpWLr/`), which the orchestrator asked to check.

**Verdict: NOT merge-ok 7273cc3217a195496c52e8995daf05904a5b8dfd — one finding (F1): the picture job was red by TWO
causes, and the words of four documents say one.**
**Verdict: merge-ok 7959160f58b4d9a9f4df3d8754655293b1cd1f88** — the four lines are in C28, C29 and C30 as asked, and
their words are the program's.

## F1 — "187 … every one", "by one cause": 32 of the 187 found no FFmpeg

The log of `windows-picture` (`1_windows-picture.txt`) has 187 panics (`Summary [188.718s] 426 tests run: 239 passed (1
slow), 187 failed, 9 skipped`, `:4119`). Sorted by their message and their site:

| cause | tests | where |
|---|---|---|
| the adapter — "no wgpu adapter … vulkan drivers/libraries could not be loaded", "no compute device", "no device", and three assertions on it | **155** | `libs/kt-gpu/src/lib.rs:343` ×124; the kt-gpu tests' own checks ×27; `libs/kt-media/src/generator.rs:419` ×4 |
| no FFmpeg on the runner — `Decode("FFmpeg not found. … FFmpeg not loaded / rejected [next to the program] …")` | **32** | `libs/kt-media/tests/ffmpeg_conformance.rs`, 27 sites; the first panic at `:3388-3390` of the log |

The 27 sites of the kt-gpu tests' own checks: `arbiter.rs:39` ×6, `own_waits.rs:25` ×2, `compute_start.rs:30` ×5,
`compute_host.rs:31` ×3, `compute_arena.rs:20` ×2, `held.rs:41` and `:85`, `stream_held.rs:35` ×2, `compute_shared.rs:78`,
`exit_begins.rs:12`, `gpu_errors.rs:14`, `llvm_gate.rs:23` and `:63`. The 32 are all of `kt-media::ffmpeg_conformance`
(`:37`, `:57`, `:111`, … — `:424` ×3, `:828` ×4), and its tests have no skip: each unwraps `FfmpegSource::open`.

155 + 32 = 187. The second cause is the job's own: `windows-picture` fetches no FFmpeg and names none — the job at
`.github/workflows/ci.yml:410-468` has neither the step "The pinned FFmpeg build (gyan.dev 9.0.2, hash checked)" of
`windows-test` (`:376-384`) nor its `KT_FFMPEG_WIN_DIR` / `KINETREN_FFMPEG_DIR` (`:395-396`) — while its filter takes
`package(kt-media)` (`:459`). The
registry of the change `windows-picture-icd-registry` cures the 155 and not the 32: **with that change alone the owner's
push is red again, by 32**, and row 103 cannot close on it.

**What to change (words, then the change's scope):**

- `docs/found-defects.md:352` (row 855): "187 of 426 red, every one "KT_REQUIRE_GPU=1, but no wgpu adapter…"
  (`lib.rs:343` ×124, the test files' own device checks ×63)" → 155 of the 187 are the adapter's — `lib.rs:343` ×124,
  the kt-gpu tests' own checks ×27, `generator.rs:419` ×4 — and 32 are `kt-media::ffmpeg_conformance`'s, which found no
  FFmpeg on that runner. A row of its own for the second cause (fx-graph's block, after 1205) or the second sentence of
  this one.
- `docs/found-defects.md:165` (row 103): "was red by one cause — row 855" → by two, the second named.
- `docs/ktprompts/kkt-26.12.17-index.md:10` (M1, the owner reads it): "every test that needs an adapter failed with
  "vulkan drivers/libraries could not be loaded" — 187 of 426" → 155 of 426; and the 32 that found no FFmpeg, with
  their fix. As it stands he waits for a green push that will not come.
- `docs/orchestrator.md:229` ("and 187 tests said "no wgpu adapter"") and `:238` ("red by 187 of 426, all one cause").
- `docs/user-feedback.md:3277-3280`: "read to its cause … The fix goes as a change" — one of its two causes; the
  change carries both.
- **The change `windows-picture-icd-registry` (fx-graph; read ahead at `e968d959`, not a verdict):** its proposal's
  Why repeats "187 of 426 red, every one", and no word of FFmpeg is in it. It must bring the pinned FFmpeg to the job
  as `windows-test` has it — the same step, the same two variables, the same pin t860 keeps equal — and its guard
  (`check_windows_picture`, t4645) must read that too; then the first run says what is left. To say before "builds
  allowed" for the guard. **Added at 23:30, before this was sent:** the branch has moved on — its tip `8da971d9` ("the
  guard reads the picture job, and its cases are t4645's twenty", orch `7959160f` merged in) — and it is the same there:
  the job's steps are the archive, Mesa lavapipe and the loader, the registration, the two probes, the junction, the
  tests and the upload; no FFmpeg step, no FFmpeg variable, the filter still `package(kt-media)`, and the change's
  directory holds no word of FFmpeg. Its sha is to come for the verdict; this is for that review.

The cause of the 155 I did not re-derive: the loader's words come from the orchestrator's wine stand, not from this
log; the CI log shows what the row says of it — the step extracted the three files (`:277-281`), both sha256 OK, and
`VK_DRIVER_FILES` set in the job's environment (`:290`) while every adapter was refused.

## Checked and right

- Row 856 and M1's `windows-test` half: four `curl: (22) The requested URL returned error: 503` at 15:46:19,
  15:56:19, 16:06:19, 16:16:21 UTC (`0_windows-test.txt:271-274`) — thirty minutes; no test ran in that job; closed by
  the owner's word. The correction to his premise — no test fell there, the fetching step did — is said in M1.
- The other jobs, as M1 and the stage paragraph say: `test` `Summary [2156.904s] 2831 tests run: 2831 passed (7 slow),
  21 skipped`; `ffmpeg9` `Summary [515.716s] 1013 tests run: 1013 passed (1 slow), 5 skipped`, its Mesa 25.2.8 / LLVM
  20.1.2 in the first lines (`4_ffmpeg9.txt:6217-6218`); `windows-build` and `flatpak` green.
- The owner's message is verbatim (`kkt-26.12.17.txt`), and its reading in `docs/user-feedback.md` keeps his two
  phrases apart: "this doesn't matter" costs no work; "and here picture" was read the same evening.
- **`7959160f`:** C28 — "(View › Performance: the line reads «Processor … %, at rest» when the program is idle)"
  (`src/apps/kt-app/i18n/en.toml:1228` the window, `:1284` `load_rest`); C29 — the Performance line's "FX: no device",
  "FX: GPU lost: …" (`:1248-1249`) said before the question; C30 — the README quoted with its parenthesis
  (`README.md:160`), Ubuntu 24.04's pair with LLVM 20, and "Debian 12's stack (Mesa 22.3 / LLVM 14) was never run:
  nothing is known of it, neither a fault nor its absence".

## Not verified

- What the picture job says after both fixes — only the CI's run tells (how many of the 155 need FFmpeg too).
- The count of the first green: not this review's.

## Re-check: the orchestrator's `40cecf88` (F1 taken) and `4688b013` ("we go on") — 2026-12-20

**merge-ok 40cecf88. merge-ok 4688b013.**

- F1 is taken where it was asked. Row 855 (`docs/found-defects.md:352`): "187 of 426 red by two causes: 155 with …
  (`lib.rs:343` ×124, kt-gpu's own test files ×27, `generator.rs:419` ×4), and 32 with `Decode("FFmpeg not found…")`";
  "the 239 passed need neither"; the fix names both. Row 103 (`:165`): "red by two causes — … and the job fetched no
  FFmpeg for Windows". The registry's M1 (`docs/ktprompts/kkt-26.12.17-index.md:10`): "155 tests failed …; 32 more
  failed with "FFmpeg not found" … 187 of 426 in all", the fix both. `docs/orchestrator.md:229-231` (155 and 32, with
  the lesson: a red job is counted by the text of each panic) and the stage paragraph ("by two causes … 155 tests; …
  32"). `docs/user-feedback.md:3277-3281`: "read to its causes … (155 tests) … (32 tests), which the review found
  after a first reading had taken all 187 for one".
- The lesson is in the right place — the bullet every executor reads — in one sentence.
- `4688b013`: "we go on" is verbatim, its time (02:12) and its cause (a restart of the tool at 23:36 on the 17th)
  are said; "the work goes on where each tree stands" is what happened.

Two lines for the words:

1. Row 855, the wgpu sentence: "… says only that the backend was requested and did not start (`wgpu-types-30.0.0/src/
   adapter.rs:287–306`); the loader itself." — the edit cut "was found". The sentence was the point of the row's "Not
   the cause": the loader WAS found, the driver was not.
2. `docs/orchestrator.md:237-238`, the stand's files: "`src/target/lvp-probe/` of this worktree (the two archives by
   the job's sha256, `probe.sh`)" — the folder today holds `vk\`, `info\`, `probe.sh` and `wineprefix\`; the two
   archives are gone from it (read on 2026-12-20). "(what the two archives gave: `vk/`, `info/`; `probe.sh`)".
