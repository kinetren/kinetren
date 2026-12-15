# Tasks

## 1. The program

- [x] 1.1 `Folder::release_owner` and the owner lock in a `Mutex<Option<File>>`; `carry` lets it go, drops its own reference, then removes the untitled folder (found-defects 1044); t3838 keeps a store of the folder alive across the carry and asserts the handle is let go — shown red on the old code with the line commented, green after; the whole of kt-dirs and kt-media green on the host (141 run, 141 passed)
- [x] 1.2 the spec: `media-index` gains "A folder the program removes is let go first" with the scenario of t3838 (`openspec validate win-paths-folders --strict`); What's new line of 1044

## 2. The tests of paths and folders

- [x] 2.1 t3721: a host-absolute choice and a relative one ignored (found-defects 1042); green on the host
- [x] 2.2 t3826: the writer counts refused writes and fails only on nothing kept; both streams piped (found-defects 1043); green on the host

## 3. The tests of the device and of the host

- [x] 3.1 t985 and t986 start with `no_device()`; t3722's pause-scan takes the device's refusal, `KT_REQUIRE_GPU=1` fails it (found-defects 1045); green on the host
- [x] 3.2 t3310's still by the `image` crate; t2979's module on Linux only (found-defects 1046); green on the host
- [x] 3.3 the rows 1042–1046 and the walk's finding 1047 in `docs/found-defects.md`; `cargo check --workspace --all-targets` green; clippy of kt-dirs, kt-media, kt-cli and kt-app green in the changed lines

## 4. Windows

- [x] 4.1 `scripts/windows-test.sh --check` green in this worktree (the compile of the workspace and its tests for Windows) — on de876a45, with orch's gate that reads anonymous memory (2e214e7f): type-checked in 2m 02s; twice before it, without orch's fix of the gate, the stage stood its ten minutes on the slices' page cache and exited 75 (found-defects 1048, fixed)
- [x] 4.2 the orchestrator's run under wine on dde6d687 (the code of f850371f), 2026-12-15: 7 run, 7 passed, 2817 skipped in 12.3 s — t3721, t3826, t3838, t985, t986, t3722, t3310 (t3721 and t986 "leaky": nextest's word for a process that did not exit at once, as 6 of 2759 in the whole workspace's job); t2979 is not compiled for Windows
- [x] 4.3 the change archived with its delta in `openspec/specs/media-index/spec.md` and the "why" in `openspec/specs/media-index/design.md`; `src/scripts/finish.sh` on the merged tree is the orchestrator's, once per stage
