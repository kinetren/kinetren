# Tasks: win-gpu-export-reds

> Found-defects 1190–1195: the nine reds of GPU, export and math in stage 28's Windows job (under wine). Tests
> t3687, t3688, t3689 new. The wine run is the orchestrator's (task 3.1); the change is archived after it.

## 1. The mechanisms
- [x] 1.1 1190: t2086, t2808 and t290's timed half skip with the child's words without a video device (`KT_REQUIRE_GPU=1` fails); t4624b starts with the testkit's `no_gpu`
- [x] 1.2 1191: t4181 by class — the periodic in ulps of 1.0, `pow` of the stand at 700 under wine, the rest two ulps; `kt_time::testing::under_wine`
- [x] 1.3 1192: t1980 under wine prints every kind and judges none
- [x] 1.4 1193: t3239's stand-ins on Linux, the rig's texts everywhere
- [x] 1.5 1194: the disk tier's reader thread lets a reader go before its segment's files are removed, drops a reader that failed, and finishes what the cache folder's own drop left (t3687, t3688, t3689; the walk in design.md)
- [x] 1.6 1195: t4622b waits for the first player's store

## 2. The host
- [x] 2.1 the twelve tests green (t2086, t2808, t290, t3239, t1980, t2980, t3687, t3688, t3689, t4622b, t4624b, t4181); with the no-device stand-in the four skip with the words; with `KT_REQUIRE_GPU=1` they fail
- [x] 2.2 red on the code before: t3687, t3688, t3689 on the old reader thread
- [x] 2.3 the class of the reader thread and the edited tests: kt-engine's lib and the seven test binaries that use the disk tier, the edited binaries of kt-cli and kt-plugin-api — 193 of 193
- [x] 2.4 `cargo check --workspace --all-targets` green; clippy of the four touched crates clean on the touched files; `scripts/windows-test.sh --check` green (it caught the `extern` block of edition 2024 in the first writing)

## 3. Wine
- [ ] 3.1 the orchestrator's run under wine of the twelve tests
      (`-E 'test(/^(t2086_|t2808_|t290_|t3239_|t1980_|t4622b_|t4624b_|t4181_)/) | test(/::(t2980_|t3687_|t3688_|t3689_)/)'` —
      the unit tests carry their module path); rows 1190–1195 get its evidence. Green on `9eb6c3a2`, 12 of 12
      (2026-12-17); once more on the sha of section 4, with t4900 and t4901
- [ ] 3.2 archive the change; `src/scripts/finish.sh` is the orchestrator's (once per stage)

## 4. The review's fixes (2026-12-17)
- [x] 4.1 F1: a lookup hands a dropped segment over to the reader thread and waits for nobody — t4901, red on the
      first writing; the callers walked with their threads (design D5); t3689 takes the thread's turn before it looks
- [x] 4.2 F2: the no-device skip needs the device to be missing in the test's own process — t4900, red on the first
      writing; with the no-device stand-in the four skip, with `KT_REQUIRE_GPU=1` they fail
- [x] 4.3 A5: a periodic function's tally is the lesser of the result's ulps and the ulps of 1.0; t4181 is named for
      its classes
- [x] 4.4 A6, A9, A1, A4: What's new says when a removed file is gone; row 1192 names a real Windows runner as
      t1980's judge; row 1187 has the stands' three readings, written before they run; the gate's design D3 says what
      its holder waits for
- [x] 4.5 `cargo check --workspace --all-targets` green; clippy of the four touched crates clean on the touched files;
      the seven touched integration tests and the fourteen render-cache unit tests green on the host
- [x] 4.6 (2026-12-17, the lock after the stands of 1187) the class of the reader thread and the edited tests on
      the fixes: the seven test binaries that use the disk tier 56 of 56, kt-plugin-api's math 1 of 1; kt-cli's `cli`
      and `dist_guard`: t1671 red — a test's wait is not bounded by the clock — on t4901's two deadlines of five
      seconds; they are `kt_time::test_deadline()` now (what the test checks is the order: the answer while the
      reader stands), and kt-cli's `cli`, `dist_guard` and `name_guard` ran again, every test of theirs
      (`--no-fail-fast`): 74 of 74; `scripts/windows-test.sh --check` green, before and after that line
- [x] 4.7 A2 (2026-12-17 02:44–02:46, the host's lavapipe, a cold cache, one run each; `kt-cli preview` for an open
      with one device and with two, `kt-cli export` of 60 frames on 4 engines; with the gate and with `KT_LLVM_GATE=0`):
      an open — the engines made by 1.48 s against 1.52 s and by 1.51 s against 1.47 s, the first frame 0.04 s after
      them in all four runs: no price within the noise; the export — the engines made by 3.26 s against 1.93 s, the
      first frame at 13.74 s against 13.19 s: half a second; the longest wait at the gate of a thread on a frame's
      path 1.61 s, of a warm worker 10.13 s; without the gate the export's start burns 57.3 s of processor time
      against 23.2 s. In row 1187 and the gate change's design ("The gate's price"); the export's first frame waiting
      about 10 s after its engines in both arms is found-defects 1198
