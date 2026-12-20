# Proposal

## Why

Stage 28's finish run left the Windows job red on eight tests of paths and folders (the workspace's tests
under wine; `windows-paths-folders-s28.md`, found-defects 1042–1046). Seven were defects of the tests: a path
judged by the host's rules, a refusal a writer took for a crash, a video device and Linux programs assumed.
One is a defect of the program on Windows (1044): the cache folder of an untitled project survives its first
save, because the program removes the folder while it holds a file of it open — Linux unlinks an open file,
Windows removes none.

## What Changes

- **The program (1044):** the carry of an untitled project's cache lets the folder's owner lock go before the
  folder is removed, whoever else keeps the folder — the disk tier, the heard mix, a copy's source and the index's
  stores hold it at the first save. Before, only the carry's own reference could have gone, and it was not
  dropped.
- **The tests:** t3721 gives its explicit data directory as a path the host finds absolute (1042); t3826's writer
  counts the writes the system refuses and the child's output is kept (1043); t985 and t986 skip without a video
  device, and the pause-scan run of t3722 takes the device's refusal (1045); t3310 writes its still with the
  `image` crate and t2979 is compiled on Linux only (1046).
- **Found by the walk (1047, open):** the FFmpeg window's Download removes a folder whose DLLs a copy of the
  program has loaded. It is recorded, not fixed here.
- **Found by the runs (1048, Internal):** the `--check` of the Windows compile stood its ten minutes twice and
  exited 75 — `heavy.sh`'s gate for a container stage waited for the heavy slice's `MemoryCurrent`, which is
  nearly all page cache. The orchestrator fixed the gate on orch 2e214e7f; the row is recorded with this change
  because its runs found it.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `media-index`: a rule is added to the cache folder's requirements — a folder the program removes is let go
  first; its scenario is the untitled cache after the first save while a lane still holds it (t3838).

## Impact

- `src/libs/kt-media/src/cache_folder.rs`: the owner lock of a `Folder` is kept where the carry can let it go
  (`Folder::release_owner`); `carry` removes the untitled folder only after that. No other crate sees the field.
- Tests: `src/libs/kt-dirs/tests/dirs.rs`, `src/libs/kt-media/tests/cache_folder.rs`,
  `src/apps/kt-cli/tests/cli.rs`, `src/apps/kt-app/src/{user_store,reach_tests,thumbs,plugins}.rs`.
- `docs/found-defects.md` rows 1042–1048 (1047 found by the walk and open; 1048 found by the runs and fixed on
  orch); a line in What's new for 1044.
