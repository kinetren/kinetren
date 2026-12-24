# Tasks

## 1. The margin and the rule

- [x] 1.1 `FRESH` (2.1 s) and the freshness test by `mtime_ns` in `src/libs/kt-media/src/index.rs`; a fresh or future file skips the map lookup and goes to the hash; the `held` verdict falls to the folder's own content — verify: t4828 red before the rule, green after
- [x] 1.2 The single-flight hash per (key, identity) on `Folder` (`src/libs/kt-media/src/cache_folder.rs`): the first lane hashes, the lanes that join take the running result, a joiner re-verifies the mtime afterwards — verify: t4830

## 2. The tests

- [x] 2.1 t4828 (`src/libs/kt-media/tests/index_db.rs`): two same-length writes with the mtime set by hand at one moment (now) — the second `ensure_media` answers a NEW content id
- [x] 2.2 t4829 (`src/libs/kt-media/tests/index_db.rs`): an old mtime with a known identity — the second opening reuses the id and `hashed_for_tests()` stands
- [x] 2.3 t4830 (`src/libs/kt-media/tests/index_db.rs`): three barrier lanes ensure one just-written file — `hashed_for_tests()` grows by exactly one, all three answers equal
- [x] 2.4 t4831 (`src/libs/kt-media/tests/sidecar_stall.rs`): the t1460 scene without hand-set mtimes — the map holds 200 lines on a machine of any tick
- [x] 2.6 t4833 (`src/libs/kt-media/tests/sidecar_stall.rs`) + the leader's error path in `hash_shared` (the reviewer's W-2 on `e100edee`): the registration removed before the wake, the joiners exit on `done` and hash on their own — WRITTEN during the quiet phase; the run (the red on the old lines, t4833's green, the re-runs t4828–t4833, t1460, t3829, kt-media whole) waits for "builds allowed"
- [x] 2.5 t4832 (`src/libs/kt-media/tests/sidecar_stall.rs`), the reviewer's word of 01:33: an old file with a known identity is Reused with no hash, beside t1460 — the natural case of the rule's old side; the two compaction messages say the exact case — "a write that kept the previous identity" (the reviewer's W-B) — the first run waits for "builds allowed" (as 3.3)

## 3. The registry and the delivery

- [x] 3.1 Row 1362 → fixed in `docs/found-defects.md` (five cells, counted after strip); row 1361 stays as it stands
- [x] 3.2 kt-media whole on Linux under `src/scripts/heavy.sh` + the heavy lock — the numbers into the report; the wine filter named for the orchestrator's run
- [ ] 3.3 `src/scripts/finish.sh` (rebuilds kt-app/kt-cli, version in the report)
