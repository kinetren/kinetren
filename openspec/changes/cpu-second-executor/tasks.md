# Tasks: cpu-second-executor

> Task 1.1 may start now (kt-gpu `context.rs`, kt-cli); 1.2 after `device-decode-sources` and `export-into-surface` have merged, on a machine WITH a card. Test: t4173. No further section: a design follows only from 1.3.

## 1. The measurement

- [ ] 1.1 `--adapter software|card` (design D1); t4173 (`src/apps/kt-cli/tests/cli.rs`); `cargo test -p kt-gpu -p kt-cli`, clippy; commit
- [ ] 1.2 the numbers of D2 on a machine with a card, written into D2 with the machine's adapter, driver and processor; the commands prepared for the reference machine (S7), or put to the owner as one script with its own project (no trace)
- [ ] 1.3 the verdict by D3: above — revision 2 of this design (D4) and its feature note; below — S6 in `kkt-26.11.17-index.md` says "measured, dropped" with the numbers, the owner told, the change archived with the flag alone
