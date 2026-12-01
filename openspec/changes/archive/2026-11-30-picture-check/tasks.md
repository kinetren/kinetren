# Tasks: picture-check

> Waits for Q72, Q73 (markers and the flashing row only; 1.1 and 1.2 without `flash` need neither). `loudness-norms` is merged. Tests: t3908–t3910.

## 0. Notes

- [x] 0.1 note F-EXP-009
- [x] 0.2 proposal, design (D1–D5, class walk), deltas `export`, `ui-reach`; `openspec validate picture-check --strict`
- [x] 0.3 the owner's answers folded in

## 1. Build

- [x] 1.1 kt-model `lint::check` (flash, gap, missing, bars); t3909
- [x] 1.2 kt-engine per-frame statistics on collected frames, the span reducer, `ExportReport.picture`; t3908
- [x] 1.3 kt-app: the render window's Picture section, Edit → Check the edit (Diagnostics section), jumps, Mark all; i18n ×5; t3910

## 2. Close

- [x] 2.1 What's new; F-EXP-009 verdict; registry T15 moved
- [ ] 2.2 `src/scripts/finish.sh` (orchestrator), version in the report

## Revision 2 (2026-11-30)

- [x] R.1 the Compliance section, one switch per check, off means not computed (D6); t4405, t4406
- [x] R.2 "Mark" as `MarkerKind::Check` markers replaced per check (after `marker-kinds`)
- [x] R.3 a device export keeps its surfaces with the checks on: the card reduces the frame for them (D2, D6); t3753
