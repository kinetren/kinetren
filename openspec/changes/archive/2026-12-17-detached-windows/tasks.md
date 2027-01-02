# Tasks: detached-windows

> Q66 answered 2026-11-29 (`kkt-26.11.29.txt` line 8, E5): "The tools and the course (rec.)" — option a. Q67 answered 2026-11-30 (G2): option a. Nothing waits. Tests: t3901–t3903.

## 0. Notes

- [x] 0.1 note F-UI-012
- [x] 0.2 proposal, design (D1–D5, class walk), delta `ui-reach`; `openspec validate detached-windows --strict`
- [x] 0.3 test numbers from the orchestrator's block; the owner's answers folded in (design rev 2: a deferred viewport, D1 D2)

## 1. Build (kt-app)

- [x] 1.1 `Shell::detachable`, the detached host (immediate viewport, own title row, StartDrag/BeginResize with the pointer release), dock by button and by drop; t3901
- [x] 1.2 the settings store: detached flag, size, position (not on Wayland); the guards t779/t921/t1125 for both hosts; t3902
- [x] 1.3 the per-surface repaint gate; the `idle` and a playing measurement; t3903
- [x] 1.4 i18n ×5; the planned live scenario `detached` written with the scenario

## 2. Close

- [x] 2.1 What's new; F-UI-012 verdict; registry W2 moved
- [x] 2.2 `src/scripts/finish.sh` (orchestrator), version in the report — **kt26.12.08-d83b48d6** (stage 27, where the change stood; ticked at the archive, 2026-12-17)
