# Tasks

## 1. The download

- [x] 1.1 `download_and_install`: a `dest` that is there at the rename step is not removed; the partial folder goes; the outcome is `kept` (design D1)
- [x] 1.2 the window takes `kept`: the facts are forgotten, the line of design D3 in the error style, nothing shown as installed, no rescan by the program, "Tried:" cleared (D2); the key `ffmpeg.kept` in the five catalogues with the words of D3
- [x] 1.3 `remove_stale` goes by attempt and by the owner lock: `.download-<pid>.lock` made and locked before the first byte, let go after the attempt's files went; another pid's entries go together only when the lock is free and the lock file is old (D5; the orchestrator's word of 2026-12-17: one fix for 1044's class and 1250)

## 2. The proof

- [x] 2.1 t4802 (`src/apps/kt-app/src/reach_tests.rs`): shown red on the old code — the appeared folder removed, the window showing it as installed — then green; t4803 (`src/apps/kt-app/src/ffmpeg_setup.rs`): shown red on the old code — the held attempt's archive taken at the first sweep — then green; t848, t867, t949, t950, t951, t952, t953, t125, t100, t128 and t171 green
- [x] 2.2 the whole of kt-app once (its numbers into row 1047); `cargo check --workspace --all-targets`; clippy of kt-app; the guards of `scripts/finish.sh`; `openspec validate --all`

## 3. The record

- [x] 3.1 rows 1047 and 1250 → fixed with the evidence; row 1044's verdict says where its lock is reused; the What's new line (kt26.12)
- [x] 3.2 the wine run is the orchestrator's (the filter names t4802 and t4803): 10 of 10 on 23c44268 (2026-12-17), merge-ok with A1–A3 (`docs/reviews/follow-ups-s28.md`); the change archived with its deltas in `openspec/specs/media-index/spec.md` and `openspec/specs/ui-reach/spec.md`, and its "why" appended to both designs (2026-12-20, branch `wand-follow-s3b`: each delta was the main requirement plus its scenarios — nothing of the main specs was lost)
