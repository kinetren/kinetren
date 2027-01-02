# Review: 1358's third cut — `windows-picture-loader-1358` tip `b7cacd09` (= `326d3e06` + the merge of orch `d10da1f5`) — the loader beside the tests' executables — 2026-12-24, 01:44

Reviewer: spec. Scope: `/tmp/kt-handover/order-review-1358.md`. The cut's four files whole (`ci.yml` +70/−28, `dist-check.py` +34/−8, `dist_guard.rs` +90/−16, row
1358); the job's steps read in step order; the guards' anchors checked against the whole file. Nothing was built or run — the orchestrator's archive experiment
(nextest 0.9.146 and the runner's 0.9.154) is the proof of the three places, and fx-graph's numbers on the tip (kt-cli whole 124, dist-check rc 0, eight guards,
validate 79/79) stand. The four document guards rc 0 and validate 79 of 79 on `9992a506` in my tree.

**Verdict: merge-ok b7cacd09.** The step order is right and each of the three proven places is in it; the guard reads the call, not the step's logic; the
drift cases are one drift one error. The four answers below; two words of weight (W-2's post-test existence check, W-4's uniqueness assert) are for rows, not
blockers.

## The design (W-1) — sound, and the word is enough

The chain holds: the tests' own loader call is `LoadLibraryExW(name, 0, 0)` — a **bare name** — whose search order's FIRST entry is the folder the application
executable was loaded from; for a nextest test process that is the extracted `…\debug\deps` folder. The runner's own record of the first run proved the order (the
System32 loader won against PATH). So: the copy in the tests' folder beats the image's loader, **by the product's own call**, and the guard proves the two things a
reading cannot — the copy is in exactly that folder beside a real executable (an exe is demanded by name), and that file loads (architecture, dependencies) — the
judgement by full path, no search. Two things could void it silently, and both are held: the extraction elsewhere (dist-check's chain names the exact deps path; the
guard demands an exe there), and a changed product call (a product change, reviewed through kt-gpu; t4645's `any-loader-passes` case holds the guard reading the
call, not the step's logic). One half-sentence would make the step's comment carry its own reason: **the tests' loader call is this same `LoadLibraryExW(name, 0, 0)`
of kt-gpu** — whose order the first record proved. Say it with the next touch; not a row of its own.

## W-2 — the double extraction: the risk is closed on the version's identity; close it fully with two lines

`--extract-overwrite`'s semantics (rewrite the archive's files, keep foreign ones) are nextest's own Rust code, and the experiment ran the runner's very version
(0.9.154), on both versions alike; a toolchain flavour of extract semantics is not a thing that code can have. The residual is the consequence, not the likelihood:
the guard runs BEFORE the tests step, and if a second extraction ever removed the copy, the job would go green on the System32 loader — which may well pass the tests
(the lavapipe manifest is in the registry, whatever loader reads it). Two lines after the tests step close it fully: `Test-Path` of the copy beside the executables
(or the guard's module check again), `::error::` and exit 1 — the guard before the tests proves the design, the check after proves it survived the re-extract. A row
for stage 31, or with the next touch of the job.

## W-3 — row 1358's state cell: one lead sentence

The cell (3,799 characters) tells the design, the steps, and the two failed cuts with their proofs — right to keep (no shortage of numbers; the shas are the finding's
history), but the reader meets the cuts' story before the one sentence needed first. Lead with what stands now: "**What stands now:** junction (`mklink /J D:\kt`) →
unpack (`mkdir -p bin/extracted`; `nextest list … --extract-to bin/extracted --extract-overwrite --workspace-remap`) → the guard (the copy beside the tests'
executables, loaded by its full path, red unless that copy) → the tests (`--extract-overwrite`)" — then the design and the cuts as they stand. With the next touch
of the row.

## W-4 — the names: today clean; make the lesson permanent with one assert

Facts on the branch: windows-picture's ten step names are unique within the job, windows-test's eight likewise; the guards' anchors (`WP_*` seven, `WT_*` four) are
unique across the WHOLE file, and none of the two names duplicated across the jobs ("Download the archive and the fixtures", "The checkout where the tests'
compile-time paths point") is an anchor anywhere in `dist_guard.rs`. `step_span` searches the whole file by the step's head line — first match — so a future case
anchored on a cross-job name would hit windows-test's copy silently: the class fx-graph wrote is real but has no member today. Make it stay that way with one assert
at t4645's start: for each name in `WP_*`/`WT_*`, the head line occurs exactly once in `ci.yml` — the guard of the guards' anchors. A row, or with the next touch of
t4645.

## Checked

- The job's step order on the branch: download → FFmpeg → Mesa → manifest → vulkaninfo → **junction** (`:569`) → **unpack** (`:576`, `mkdir -p bin/extracted`, `nextest
  list --extract-to bin/extracted --extract-overwrite --workspace-remap /d/kt/src`, the layout printed) → **guard** (`:595`: the folder demanded, `Copy-Item -Force`,
  the first exe by name, the full-path load, the module's path == the copy, every failure by its own `::error::`) → **tests** (`:632`, `--extract-to bin/extracted
  --extract-overwrite`) → upload.
- `dist-check.py`'s chain is one list, job-scoped, judged by indexes: junction < unpack < loader, mkdir, overwrite in the unpack, the full-path call, `Copy-Item`,
  the deps path, overwrite in the tests step — one error naming all of it with the two cuts' story.
- t4645: 39 cases; the bare-name five replaced by `no-unpack`, `no-beside-copy`, `no-extract-to`, `copy-removed`, `copy-elsewhere`, `any-loader-passes`,
  `loader-after-the-tests`, `unpack-after-the-guard`, `no-mkdir`, `tests-without-overwrite`; `WP_LOADER`'s new name; the old kept cases re-based on the new steps.
- Row 1358: five cells; way (B) rejected with its reason (the pin is lost); "proven by the CI alone — the owner's next push" is the push of master to come.

## Not verified — what a run would tell

The runner alone: the junction's `D:\kt` on a fresh runner, the extraction's layout on the MSVC-built nextest, the loader step's PowerShell on the image — the
owner's next push; the finish run after the merge judges nothing of this job (it has no windows-picture stage) — the job's own proof is the CI's.
