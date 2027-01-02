# Proposal: fx-preset-change

> DESIGN, revision 3 (2026-11-24), base `229c694b` (graph v2d merged): implementation-ready. Decided by the owner's A4. Code
> starts on the orchestrator's go. Tests: t3595–t3596, t3932–t3934, t4243–t4244.

## Why

The owner, `kkt-26.11.07` line 12: "after adding an effect it is impossible - TO CHANGE ITS PRESET WITHOUT RECREATING
IT; YOU HAVE TO KEEP DELETING IT IF YOU CHANGED YOUR MIND AND SET IT AGAIN SEEING THE PRESET ALREADY IN THE DROP-DOWN MENU." Today the
kind's variants (`UiDecl.variants`) are offered only by the picker when a slot is ADDED, and a chain preset is
appended at the end of the chain. Note F-UI-010.

His decision, 2026-11-20 (`kkt-26.11.20.txt` lines 7–8, whole): "Q52 preset change: "I think if it is a preset of a particular effect - then it replaces. if
it is a preset of the chain - then one can simply join to the existing chain on the graph the one from the preset or quickly select with the mouse
and delete the extra or join".

## What Changes

- **A "Preset" menu at the head of every effect slot's form** (above the rows), listing the same variants the
  picker offers for this kind, then the user's single-effect presets of this kind. Choosing one **replaces the
  whole effect**: every value and every curve becomes the preset's (a variant has no curves, so the slot's curves
  go; a user preset brings its own curves, re-hung on the event's entry point). One undo step returns the former
  effect with its curves. The slot keeps its place in the chain, its on/off switch and its masks (where it acts),
  and its identity, so an audio effect keeps its tail.
- **The menu reads the truth**: it names the preset the effect currently equals (values and curves), or
  "(custom)" after any edit; picking the shown preset again resets to it.
- **A chain preset joins the chain on the graph** where the picker adds (after the selected node on a lane that branches,
  else at the end), its nodes arrive as one SELECTION; the person deletes the extra ones with Delete, moves them by
  dragging or wires them where wanted (graph v2d). Nothing of the existing chain is removed.
- **Selecting several nodes with the mouse**: Ctrl+click adds or removes a node, a drag on the empty canvas draws a
  selection frame; Delete removes every selected node in one undo step; dragging one of them moves them all.
- The same head and the same selection work in the event's, the track's and the morpher's graph (one widget).

## Capabilities

### Modified Capabilities

- `ui-reach`: the preset menu on a slot, its reading, one undo step; a chain preset as a selected group; selecting
  several nodes, deleting and moving them.
- `automation`: an effect's preset replaces its curves; a chain preset's curves come with its nodes.

## Impact

- kt-app: `fx_registry::presets_of`, the form's head, `apply_preset` (event, morpher, track); `ChainEdit.group`,
  `Op::{RemoveMany, ShiftMany}`; i18n ×5; `shortcuts.md`.
- kt-model: nothing (the gestures go through v2d's `perform` and its checks). No engine or format change.
- Idle: nothing runs at rest.

## Questions to the owner

Decided (2026-11-20, A4, his Q52): an effect's preset replaces the whole effect, curves too, Undo returns them; a
chain preset joins the existing chain on the graph, the extra nodes selected and deleted with the mouse. No open
question.
