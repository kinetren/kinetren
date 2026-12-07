---
id: F-TL-017
title: Draw the region by stepping frames
status: done
priority: B
cost: S
category: timeline/navigation
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: yes
crates: [kt-app]
invariants: []
ui_rules: [17, 41]
round: features-slow
point: change selection-carry-frame-region
tests: [t3762]
depends_on: []
trackers: []
services: []
checked: 2026-12-07
---

# F-TL-017 — Draw the region by stepping frames

## Essence

The owner steps through an edit frame by frame (Ctrl+A / Ctrl+D in our layout, as Ctrl+click on the
Back/Forward buttons does) and wants the same steps to draw the region: start where he stands, step,
and the stretch stepped over becomes the region — "и покадрово ходить и иметь возможность выделить
таким образом регион" (kkt-26.12.07 line 5). Our Shift+A / Shift+D already drag a region edge, but by
the big jumps to the next stop point, not by a frame.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| Vegas Pro | 2026 | time selection with Shift | moving the cursor with Shift held extends the time selection from where the move began; arrows move by frame |
| Premiere | 26 | Mark In / Mark Out (I, O) | the range is two marks set at the playhead; stepping frames and pressing O again moves the Out |
| Resolve | 21 | Mark In / Out (I, O) | the same two marks at the playhead; no extend-while-stepping chord |
| Final Cut Pro | 12 | Range Selection, I / O | marks at the playhead; Shift+I / Shift+O jump to them |
| After Effects | 26 | Work area (B, N) | the work area's begin and end set at the current time |

## The trick behind it

- The modifier that EXTENDS a selection is the same one that moves: the step keys with Shift draw the
  range from the place the first step started, so a person never lets go of the keys they navigate
  with. Marking In/Out (I, O) is the second way and stays.
- The edge that moves is the one at the playhead: a range already drawn keeps its far edge, so stepping
  back with Shift shrinks it instead of starting over.

## Pros

- No new idea to learn: Shift+A/D already drags an edge by stop points; Shift with the frame step drags
  it by a frame. The buttons' Ctrl+Shift+click is the same body (rule 17).

## Cons

- Ctrl+A is Select All in many programs; in our layout no command holds it, and the other layouts are
  left as they are (unbound there).

## What users say

NO QUOTES: no forum thread read within the budget; the request is the owner's own (kkt-26.12.07 line 5).

## How it fits Kinotrain
CAPABILITY: openspec/specs/transport/ — the contract is in `spec.md`, the "why" and the code paths are in `design.md`.
Ctrl+A / Ctrl+D step a frame in our layout (as the buttons' Ctrl+click); Shift+Ctrl+A / Shift+Ctrl+D and Shift+Left/Right step a frame and drag the region edge the playhead stands on (`frame_step_region`, `src/apps/kt-app/src/app.rs`): with no region the frame stepped becomes one, a step back from the end shortens it, a step back onto its start clears it, as a text caret's selection. The jumps (Shift+A/D) keep their rule, the edge on the step's side (t119): a jump lands far from both edges. The buttons' Ctrl+Shift+click is the same body.

## Estimate

| What | Answer |
|---|---|
| Scope | S — one stage |
| Where the main work is | kt-app `controls.rs`, `app.rs`, `toolbar.rs` |
| Project format | does not touch (the region is a convenience) |
| Tests that will have to be written | the keys step a frame; Shift with them draws and drags the region; the buttons do the same |
| Depends on | — |
| Breaks compatibility | no |

## Verdict

Take: frame steps on Ctrl+A / Ctrl+D in our layout, and the same steps with Shift drag the region edge
at the playhead (a new region from where the first step started).

## Sources

- docs/ktprompts/kkt-26.12.07.txt line 5 (the owner, 2026-12-07)
