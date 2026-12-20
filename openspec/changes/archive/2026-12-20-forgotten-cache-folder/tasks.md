# Tasks

## 1. The fixes

- [x] 1.1 `carry`: a refused removal leaves one `CacheFolder` record (`REMOVE_REFUSED`: the folder, the system's answer); `kt-cli trace` prints it; the seam `refuse_removal_for_tests` by folder, t4805 in the capture guard's list (design D1)
- [x] 1.2 `Folder::forget` retires; `write`, `append`, `made`, `save_stamps` obey it (design D2)
- [x] 1.3 `sweep_untitled` takes an untitled folder without an owner whose name is an hour old (design D3; found-defects 1251)

## 2. The proof

- [x] 2.1 t4804, t4805 and t4806 (`src/libs/kt-media/tests/cache_folder.rs`): each shown red on the old code, then green; t3838, t3825, t3826, t3650 green
- [x] 2.2 the whole of kt-media under the lock; `cargo check --workspace --all-targets`; clippy of kt-media and kt-cli; `windows-test.sh --check`

## 3. The record

- [x] 3.1 rows 1049 and 1251 → fixed with the evidence; row 1044's verdict says where a refusal is said
- [x] 3.2 the wine run is the orchestrator's (the filter names t4804, t4805): 10 of 10 on 23c44268 (2026-12-17), merge-ok with A1–A3 (`docs/reviews/follow-ups-s28.md`); the change archived, its delta into `openspec/specs/media-index/spec.md` and its "why" appended to the design beside it (2026-12-20, branch `wand-follow-s3b`)
