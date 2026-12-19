# Review: windows-picture-icd-registry — 27b02b1987d293402a2681b19065f8d709ad63d5 (fx-graph's branch, on orch `4688b013`) — 2026-12-20

Reviewer: spec. Scope: the whole change in its four own commits — `03ed9579` (the propose phase), `e968d959`, `8da971d9`
(the guard and its cases), `27b02b19` (FFmpeg — my F1 of `docs/reviews/ci-first-run-855.md`); nine files, +776/−9. Read
by reading; by scripts in an export of the tip (`/tmp/spec-r62-icd-Ru4EPx`); the stand's files of the orchestrator read.
A trial merge into orch `4688b013` is clean.

**Verdict: merge-ok 27b02b1987d293402a2681b19065f8d709ad63d5.** Both causes of the first run are cured in the workflow,
the guard reads the job, and its cases break it twenty-seven ways. Nothing found that would cost the owner his run.
Four advisories; A1 is a small defect of the workflow's words about its own log.

## Verified by reading

- **The registry step** (`.github/workflows/ci.yml:464-471`): `reg add "HKLM\SOFTWARE\Khronos\Vulkan\Drivers" /v
  "%GITHUB_WORKSPACE%\vk\lvp_icd.x86_64.json" /t REG_DWORD /d 0 /f`, `shell: cmd`. `reg add` makes a key that is not
  there; a 64-bit cmd writes the 64-bit view, and the tests are x86_64; the manifest's `library_path` is read beside
  it. The junction's step below uses the same `%GITHUB_WORKSPACE%` in the same shell, and passed in the first run.
  `VK_DRIVER_FILES` is gone, its reason in the download step's comment (`:448-463`).
- **The loader's rule, from the stand's own files** (`<notes>/windows-picture-855/`): `loader_secure_getenv` returns
  nothing for any name when `is_high_integrity()` is true (`loader_environment.c-v1.4.335:150-160`) — there is no list
  of exceptions, so all three driver variables are one door; the X1 log shows the loader under wine saying so for
  twelve variables, at INFO, in an elevated process — so `VK_LOADER_DEBUG` is honoured there (it is not read through
  that door), and the probe step's `error,warn` will put the loader's errors in the log on the runner.
- **FFmpeg, as `windows-test` takes it** (`:437-447`, the test step's `env` `:508-513`): the same archive, the same
  SHA-256, the same `7z e` into `src/target/ffmpeg-win/9.0.2`, the same two variables; the last line lists the DLLs.
  The mechanism is the one the product uses: `KINETREN_FFMPEG_DIR` is read by kt-ffmpeg's search
  (`src/libs/kt-ffmpeg/src/search.rs:219`), `KT_FFMPEG_WIN_DIR` by kt-ffmpeg's own tests
  (`src/libs/kt-ffmpeg/tests/loader_windows.rs:13`). In the first run the loader's answer named only "next to the
  program" — the variable was not set.
- **The two probes** (`:472-480`, `:481-501`). `vulkaninfo.exe` beside the loader, `--summary`, its output through
  `tee`, red unless `llvmpipe` is in it; with `set -o pipefail` a non-zero exit of vulkaninfo is red at that line, its
  words in the log. The PowerShell text reads right to the last line: `Add-Type -PassThru -MemberDefinition` gives the
  type, `$k::LoadLibraryExW('vulkan-1.dll', [IntPtr]::Zero, 0)` is the call the tests make, the module's path comes
  from the process's own module list, `$got -ne $want` (case-insensitive for strings), a missing module reads as
  `$null` and is red too, `exit 1` fails the step. Not run anywhere: the host has no PowerShell — the design says so
  (D5).
- **The guard** (`src/scripts/dist-check.py:466-543`, `check_windows_picture`): comments are dropped before any pattern
  (`uncommented`, `:466-470`) — the first draft took a comment's `shell: cmd` and `LoadLibraryExW` for the keys, the
  design says; the job's text names none of the three variables (`\bVAR\s*[=:]`, the tests' `env:` included); the
  registration before the tests, as a `REG_DWORD` 0 of that manifest's path, in a `shell: cmd` step; the FFmpeg step
  before the tests, unpacked into the folder of the version it names, that folder named by both variables in the tests'
  step; `check_windows_pin` reads this job's copy of the pin beside the three (`:375-392`). Each pattern is met by
  what the workflow does, by my reading of the four texts.
- **The cases** (`src/apps/kt-cli/tests/dist_guard.rs:1999-2199`): twenty-seven, each an edit of a copy and the words
  the guard must say (`assert_each_is_caught`, `:1090`: an unchanged copy passes; each break is red and named). The
  steps are taken out and moved by their names; `first-run` rebuilds the job of `0a17e0fc` and expects the first cause
  named. The case that quotes a comment's `shell: cmd` and the one that leaves the call's name in the step's messages
  hold the rule that words are not checks. The test skips on Windows with its reason, as t971 does.
- **The documents.** The proposal and the design say both causes with the log's numbers (155 + 32); D8 is FFmpeg; the
  stand's three unknowns are named as not shown. The delta adds two requirements to `distribution`, neither title in
  main; each scenario has its `TEST t4645 (path)`. Row 855 is `fixed by the change … both causes`, the green owed; row
  1205 walks the class (the CI's six jobs, each with its guard). Tasks 3.3 and 4.1–4.3 wait for the green, as D7 says.

## Verified by script, in an export of the tip

- `python3 -I src/scripts/dist-check.py --check`: exit 0 — "container, make, workflows, README and binary name agree".
- `openspec validate --all --strict`: 78 of 78 (orch's 77 after archive-16, and this change).
- The workflow by PyYAML: the job has eleven steps, `continue-on-error` true; the tests' step carries `WGPU_BACKEND`,
  `KT_REQUIRE_GPU`, `KT_FFMPEG_WIN_DIR`, `KINETREN_FFMPEG_DIR` and `working-directory: src`; the `vulkaninfo` step
  carries no `working-directory` (A1).

## Advisories

- **A1. The log will not be in the artifact.** The `vulkaninfo` step (`ci.yml:472-480`) has no `working-directory`, so
  it runs in the workspace root and `tee ../vulkaninfo.log` (`:478`) writes to `D:\a\kinetren\vulkaninfo.log` — one
  above the workspace. The upload step (`:520-528`) takes `vulkaninfo.log` from the workspace root, where the tests'
  `../nextest-picture.log` lands because that step has `working-directory: src` (`:507`). So the artifact will hold
  the test log alone. The step's own output is in the job's log through `tee`, and a red still names itself — so this
  holds nothing; but "its `vulkaninfo.log` … uploaded with the test log" (the proposal, task 1.3, D5, the Risks' "the
  two logs") is not true as it stands. **Fix:** `tee vulkaninfo.log` and `grep -q llvmpipe vulkaninfo.log` (`:478-479`),
  and the string of the case `no-llvmpipe-check` (`dist_guard.rs:2092`). The guard reads neither the log's path nor the
  upload step: one case — the log the step writes is the log the upload takes — would close the class.
- **A2. Two sentences of the delta** (`openspec/changes/windows-picture-icd-registry/specs/distribution/spec.md`). The
  first scenario ends "What a comment says is not read: the key and the command are" (`:25`) — cut; and the first
  requirement's last sentence, "Until the job's first green run on the real runner it stays `continue-on-error`"
  (`:12`), is out of date by task 4.2: 4.1 removes the flag before the archive deploys the text. Drop or reword it
  there.
- **A3. A second door to gyan.dev.** The job now stops where `windows-test` stopped on the 17th (row 856: the site's
  503 four times) — before its tests, at a step whose name says what it was; `continue-on-error` keeps the rest of
  the run green. One line in the Risks, or nothing.
- **A4. Row 855's "the loader itself."** is orch's text (`40cecf88` cut "was found"): said there
  (`docs/reviews/ci-first-run-855.md`, the re-check), not this change's.

## Not verified — what the CI's run alone tells

- The registry read on the runner (the stand has no DXGI, so the loader never reached the key there); that PATH alone
  brings the tests to `vk\vulkan-1.dll`; lavapipe 26.2.6 on the runner's Windows Server 2025; the PowerShell step's
  text, run.
- The job after both fixes — how many of the 155 need FFmpeg too, and whether anything else was hidden behind the
  adapter. The first run's log said of each panic one thing only.
- t4645's twenty-seven under nextest (27 of 27, fx-graph's number) and the guard's six violations on `0a17e0fc`'s
  files — the same six by my reading of the guard's branches: the variable, the registration, the two probes, the
  FFmpeg step, its folder.

## Re-check: 452442b8e64d9a3ef1d3e30dc0d792d0605ca3f0 — the branch `icd-registry-advisories`, A1–A3 closed (on orch `85a8e532`) — 2026-12-20

**merge-ok 452442b8e64d9a3ef1d3e30dc0d792d0605ca3f0.** One commit, eight files, +141/−28; nothing beyond it on the
branch; a trial merge into orch `85a8e532` is clean.

- **The merge of the change** (`b6ac3286`): the guard's three files and the change's directory are identical on orch
  `85a8e532` and on the branch's tip `27b02b19` (`git diff` empty) — fx-graph's numbers stand for the merged tree.
  Row 855 on orch says again "the loader itself was found" and "fixed by the change … both causes".
- **A1 is closed as asked, and the class with it.** `.github/workflows/ci.yml:472-481`: `tee vulkaninfo.log` and
  `grep -q llvmpipe vulkaninfo.log` (`:480-481`), the step's comment says why. The guard reads each step's `tee`
  against the step's working directory — the workflow's root when it has none, where `upload-artifact` reads — and
  against the upload step's list, both ways (`src/scripts/dist-check.py:472-477`, `:553-565`); a `vulkaninfo` step
  that is there must write its log (`:566-569`); and it acts only when the step exists, so the first run's files give
  the former six violations, not seven. t4645 has six cases more — a log outside the workspace, one not uploaded,
  the test log not uploaded, one written from another folder, none written, no upload step
  (`src/apps/kt-cli/tests/dist_guard.rs:2205-2252`), and the case `no-llvmpipe-check`'s string moved with the
  workflow (`:2099-2100`). The delta's second scenario says the step writes its log where the upload reads it.
- **A2 is closed:** the delta's first requirement ends at "the module is the job's own", and the first scenario at
  "naming the job" (`specs/distribution/spec.md:12`, `:25`).
- **A3 is closed:** the Risks name gyan.dev's 503 (`design.md:141-143`). Tasks 5.1–5.3 are ticked; row 855 counts
  thirty-three cases.

Verified by script, in an export of the tip (`/tmp/spec-r62-icdadv-vQ3M9B`): `dist-check.py --check` exit 0;
`openspec validate --all --strict` 78 of 78; PyYAML — the `vulkaninfo` step has no working directory and writes
`vulkaninfo.log`, the tests' step writes `../nextest-picture.log` from `src`, the upload takes both. On two drifts of
my scratch copy the guard says what the cases expect: `tee ../vulkaninfo.log` → "`../vulkaninfo.log` is written by a
step and not taken by the upload step" (and "…`vulkaninfo.log` is taken by the upload step and written by none"); the
upload without `vulkaninfo.log` → "`vulkaninfo.log` is written by a step and not taken by the upload step".

Not verified: the artifact's content on the runner — a run of the CI alone. One thing to know, not a finding: the
guard reads a working directory as one word (`(\S+)`), so a step of this job given one by an expression with a space
would be read wrong — red, and saying so, never green.

What this sha leaves to the run: everything of the list above (the registry on the runner, PATH alone to the loader,
lavapipe on the runner's Windows, the PowerShell step in work), then tasks 3.3 and 4.1–4.3.
