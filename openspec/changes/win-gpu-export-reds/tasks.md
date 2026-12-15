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
      the unit tests carry their module path); rows 1190–1195 get its evidence
- [ ] 3.2 archive the change; `src/scripts/finish.sh` is the orchestrator's (once per stage)
