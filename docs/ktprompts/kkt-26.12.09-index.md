# Registry of the owner's message `kkt-26.12.09`

Source — [`kkt-26.12.09.txt`](kkt-26.12.09.txt) (verbatim, his message of 09.12.2026). Columns and states — as in
[`v26.10-index.md`](v26.10-index.md).

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| K1 | 3 | the machine went down out of memory (the stage-28 finish.sh ran beside three executors' builds and tests; the kernel log of 2026-12-08 21:01 and 2026-12-09 01:04 names an `export_pipeline` test at 3.4 GB and rustc at 2 GB among the killed; 36 GB, no swap) | no → found-defects 849: every session's heavy work (builds, tests, live checks, finish.sh) shares one memory budget that nothing bounds; a guard is to be built (one slice for all heavy work, a cap per session); capability `distribution` (the build and test tooling) | executor (infra lane) | 29 |
| K2 | 4 | fix the tests the CI fails, and run all the tests | no → `fails/26.11.30/ci-fails.txt`: the FFmpeg 9 job (no wgpu adapter in its container: t290, t2082, t2086, t2808, t3722, t1556) and the Linux job (t199, t3735, t2084, t2082, t2080) | executor (infra lane) | 29 |
| K3 | 4 | why the stages test and pass while the CI fails | no → found-defects 850: the CI runs another configuration than finish.sh — `CARGO_PROFILE_DEV_DEBUG=0` (no line tables: the crash-report tests t2080/t2082/t2084 cannot name file and line), the FFmpeg 9 job's container has no Vulkan driver, and the stage never runs `ffmpeg-test.sh` nor `windows-test.sh`; a guard is to name every difference between the CI jobs and the stage check, each with its reason; capability `distribution` | executor (infra lane) | 29 |
| K4 | 9 | C23 answered: variant A is enough, no leveler. But he will not level everything by hand: the algorithms set the levels everywhere, he corrects them; a re-analysis, run any number of times, keeps his corrections (they are not baked in) | no: feature → change `program-loudness-levels` revision (the computed match and the person's correction are two layers: a re-analysis replaces only the computed one; line 14: the auto-matching is switched on by an explicit action, never on by itself); capability `audio-render` | spec session (design), then executor | 29 |
| K5 | 18 | the old "Match loudness…" window and the track's Match button are removed, with t4502, t4503, t4503b, t4503c; the "Auto-level loudness" switch (t4540–t4550) replaces them | partial → change `program-loudness-levels` 5.4a (the removal, branch `loudness-k5`); the switch that replaces them is its 5.4 | executor features-slow | 29 |
| K6 | 19 | the heavy.sh rule goes into the root CLAUDE.md | partial → the rule is in root `CLAUDE.md` › Rules for agents; nothing yet catches a cargo run outside heavy.sh (found-defects 849, open part) | orchestrator | 28 |
