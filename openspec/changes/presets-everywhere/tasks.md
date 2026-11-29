# Tasks: presets-everywhere

> Revision 2 (2026-11-29): Q68 c and Q69 b answered; nothing waits. Tests: t3904–t3907, t4301–t4303. After `fx-preset-change`.

## 0. Notes

- [x] 0.1 note F-AUT-013
- [x] 0.2 proposal, design (D1–D5, class walk), deltas `automation`, `ui-reach`; `openspec validate presets-everywhere --strict`
- [x] 0.3 the owner's answers folded in (D4 asks, D6 shared chains, D7 the sets)

## 1. The model (kt-model)

- [ ] 1.1 blocks for transitions, generator values, masks, cameras, patches, geometry; paste by each domain; t3904
- [ ] 1.2 `take_from` with a checklist, stretch/keep, Copy/Follow, skip-and-count; t3906
- [ ] 1.3 `SharedChain`, `chain_ref` on events, tracks and patches, expansion before the morph pass, Unfollow, format by content, OTIO row; t4301 (`src/libs/kt-model/tests/shared_chains.rs`), t4302 (`src/libs/kt-engine/tests/shared_chains.rs`)

## 2. The interface (kt-app)

- [ ] 2.1 `PresetStore` per kind (the chain file unchanged), the built-in sets of D7 with gallery pictures; t3905, t4303 (`src/apps/kt-app/src/user_store.rs`: every built-in preset applies to an item of its kind)
- [ ] 2.2 `entity_head` on every entity form + the guard; the pick mode; the checklist window (registry row with reason); i18n ×5; t3907
- [ ] 2.3 the planned live scenario `take_from` written with the scenario

## 3. Close

- [ ] 3.1 What's new; F-AUT-013 verdict; registry A2/A3 moved
- [ ] 3.2 `src/scripts/finish.sh` (orchestrator), version in the report
