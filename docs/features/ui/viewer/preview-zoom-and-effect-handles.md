---
id: F-UI-011
title: Zooming the preview past the frame, and handles for every effect that has a place on it
status: done
priority: B
cost: M
category: ui/viewer
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: yes
crates: [kt-app, kt-plugin-api]
invariants: [7, 12]
ui_rules: [1, 13, 17]
round: features-slow
point: change preview-canvas-and-gizmos
tests: [t3597, t3598, t3599, t4229, t4230, t4231]
depends_on: [F-UI-001, F-UI-009]
checked: 2026-11-20
---

# F-UI-011 — Zooming the preview past the frame, and handles for every effect that has a place on it

## Essence

A pan zoomed to 3× has its frame and handles three times larger than the picture: they lie outside the
preview, and nothing can be grabbed. Every compositor lets the viewer zoom OUT (25 %, 50 %) so that the canvas
is small and the space around it — the pasteboard — holds the off-frame outlines and handles; and zoom IN to
place a point precisely. The second half: effects with a place on the frame (a centre, a radius, an angle, four
corners) are edited by handles on the picture, not by numbers.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026 | Pan/Crop window's own zoom; preview "Zoom" in the Video Preview | the Pan/Crop window shows the frame in a workspace you can zoom out of, so an oversized frame is reachable [NOT VERIFIED live] |
| Adobe Premiere | 26 | Program Monitor zoom level (10 %…400 %, Fit) | at 25 % the gray pasteboard shows the bounding boxes of clips outside the frame; handles are reachable there [NOT VERIFIED live] |
| DaVinci Resolve | 21 | Viewer zoom; Transform/Crop on-screen controls; Fusion viewer | zoom out shows off-frame controls; OFX effects expose on-screen controls [NOT VERIFIED live] |
| Final Cut Pro | 12 | Viewer zoom (Fit, 12.5–400 %) and on-screen controls of effects | effects declare on-screen controls (centre, radius, angle) [NOT VERIFIED live] |
| After Effects | 26 | Composition viewer magnification; effect point controls | the pasteboard shows layer bounds outside the comp; every effect "point" parameter is a crosshair on the viewer [NOT VERIFIED live] |

## The trick behind it

**1. The pasteboard draws outlines, not pictures.** Outside the composition, compositors draw the layer's
bounding box and handles, not the layer's pixels — the composite is still the frame's size, so zooming out
costs nothing in rendering. Only the overlay grows.

**2. Effect handles come from the parameter's TYPE, not from per-effect code.** AE makes every "point"
parameter a crosshair automatically; an angle parameter gets a dial around its point; a radius a circle. An
effect author declares types, the viewer draws the handles — so every new effect is controllable on screen
without new UI code.

## Pros

- Large zooms and off-frame positions become editable; precise placement at 200–400 %.
- Every effect with a place on the frame gets handles by declaration.

## Cons

- Two zooms (the timeline's and the viewer's) — the viewer's must be visibly separate and reset by one gesture.

## What users say

The owner, `docs/ktprompts/kkt-26.11.01b.txt` line 10: "when you try to edit the zoom panning in the preview -
there is no way to zoom out in the preview to fix a big zoom, or set a rotation - in short there is no normal
control of the effect in the preview, it looks cheap".

NO QUOTES: no web access in this spec session (2026-11-20) for outside quotes; editor rows [NOT VERIFIED].

## How it fits Kinotrain

CAPABILITY: openspec/specs/ui-timeline/ (the viewer, the pasteboard) and ui-reach/ (handles by declared kinds) — the
contract is in `spec.md`, the "why" in `design.md`. The composite is unchanged (invariant 7); zoom and pan redraw the
presented picture scaled and compose nothing (invariant 12). Handles come from `UiDecl.handles` of the plugin.

## Estimate

| What | Answer |
|---|---|
| Scope | M |
| Where | kt-app (viewer transform, pasteboard overlay, handle kinds), kt-plugin-api (a handle declaration on rows) |
| Project format | none (the viewer zoom is UI state) |
| Tests | handles of a 3× zoomed frame reachable at 33 %; zoom never recomposes; a radius handle edits the row |
| Depends on | F-UI-001, F-UI-009 (done) |
| Breaks compatibility | no |

## Verdict

Take it: a viewer zoom (Fit, 25–400 %) and pan with a pasteboard of outlines and handles, and handle kinds
declared on passport rows (point exists; radius, angle, quad added) so every effect gets on-screen control.

Design `preview-canvas-and-gizmos` revision 2 (2026-11-24): Space stays play, Ctrl+0 stays the interface zoom, Fit is Shift+0;
handles are declared on the six built-in effects whose rows are places on the frame (the note's "every `_x`/`_y` pair" is
today one pair, Radial Blur's).

Built 2026-11-30 (features-slow): `viewer.rs` (`Viewer2d::canvas_rect`, the one source of the canvas's rectangle),
`HandleDecl` in `UiDecl` with `register`'s checks, `handlectl.rs` over an event's, a morpher's and a track's slot. Fit's
command is number 42 (38–41 went to Cut and the scale keys first).

## Sources

- `docs/ktprompts/kkt-26.11.01b.txt` line 10; the owner's feedback rounds "the second list" (B9 taken: "zoom and
  pan the preview canvas past the frame, a rotation handle on the on-screen frame, and on-screen handles for
  effects that have a place on the frame").
