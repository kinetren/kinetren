# Tasks

## 1. The gate

- [x] 1.1 `started_at_launch()`: `if !self.shared.on() { return; }` before `started.swap(true)` — nothing is set, no sender thread spawns, the session stays unstarted and `exit()` keeps silent for it — verify: t4840 red before, green after
- [x] 1.2 The row 1373 in `docs/found-defects.md` (five cells; the owner's word of 2026-10-22, the proof of 13:19 and the stand's 401)

## 2. The proof

- [x] 2.1 t4840: the four shapes of `resolve_consent` — on / stored off / env off / no key; only on spawns the sender and sends `app_started`; a frame and `exit()` after the refused ones add nothing — verify: red before (the thread spawned and the body left at off), green after

## 3. The delivery

- [x] 3.1 The whole kt-app under Linux (`--no-fail-fast`, heavy.sh + the lock), the eight guards, validate strict — the numbers into the report
- [ ] 3.2 The shas to the orchestrator → the reviewer → the merge
