# Proposal: ripple-and-trim-modes

> DESIGN, revision 2 (2026-11-24), base `229c694b`: implementation-ready. Q1 decided (A9); Q2 and Q3 at the end set two
> defaults and hold nothing. Code starts on the orchestrator's go. Tests: t3415–t3432, t4239–t4242.

## Why

The owner took candidate ★1 on 2026-11-01 (`docs/ktprompts/kkt-26.11.01-candidates.md`, registry
`kkt-26.11.01-index.md` P1; also `v26.10` N2 "other basic NLE features, check the feature DB" and U9
"a ripple variant waits for F-TL-001"): "No ripple — after each deleted piece of an interview I drag by hand
the whole tail. I want it like in Vegas: auto-ripple by a button (track / all tracks) with a red indicator,
ripple-delete, roll, slip, slide, "close all gaps on the track", and scissors over a region from the keyboard,
which close the gap at once."

Today the model has no shift operation at all: `ops::punch_out_region` says "Without ripple" in its
doc comment, `C` (region-cut-key, F-TL-015) keeps the gap, paste always overwrites, there is no slip
or slide gesture, and the only roll is the roll of a transition joint. Notes F-TL-001 (ripple),
F-TL-002 (slip and slide) and F-TL-008 (close gaps) did the reconnaissance and took the Vegas form.

## What Changes

- **One shift operation in the model** (`ops::ripple_plan`): given an edit point, a signed length and a
  scope, it returns the batch that moves everything at or after the point — events by `MoveClip` of
  each link group once, markers in a safe order, named areas, morpher blocks, camera events, foreign
  placeholders and `timeline_end` — or a refusal naming the obstacle. The boundary is a VERTICAL line at
  the edit point on every track of the scope, not each track's own "next event" (Vegas's desync trap,
  F-TL-001 trick 2).
- **Post-edit ripple**: after a normal edit, one command shifts what follows by what the edit freed or took, on its track
  (F) or on all tracks (Ctrl+Shift+F). It joins the edit's undo step.
- **Auto-ripple mode**: a four-position toolbar button, Vegas's three modes and off (affected tracks / affected tracks
  with markers and areas / all tracks with markers and areas; the owner's G7) with a red outline on the selection and a red playhead while on; default
  off. In the mode, Delete, Cut, region cut (`C`), paste/insert and edge trims ripple.
- **Ripple versions that keep identities** (invariant 3): a rippled region cut keeps the left remainder's
  `ClipId` and makes the right one by `Split`, so the effects' state survives; the old
  `punch_out_region` re-creation is not used under ripple.
- **Locked tracks and other reels stay**: a locked track is named, not moved; a ripple acts in the reel it was made in.
- **Roll** at a plain cut (two butt-joined events), **slip** (the material moves under a fixed event;
  keys stay glued to the material by construction), **slide** (the event moves, its butt-joined
  neighbours trim) — each a drag with a modifier from the controls table, slide only as an explicit
  modifier. The end of the material is shown as an error stop (rule 16), from `MediaRef.duration`.
- **Close gaps** of the selected events (F-TL-008, the Vegas form: by selection; an empty selection on
  one track = the track). No "close every gap in the project" item.

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `ui-timeline`: ripple, roll, slip, slide and close-gaps gestures, the auto-ripple mode and its
  indicator, the post-edit ripple command and its keys.
- `ui-reach`: the commands are reachable from the Edit menu, the toolbar, the event's right-click menu
  and the keys of each layout.
- `morpher`: a ripple that would detach a reference-mode layer (`Marks`/`Areas`) from its targets is
  refused with the reason, never applied silently.

## Impact

- kt-model: `ops::{ripple_plan, close_gaps}`, `RippleScope`; commands `MoveForeign`, `SetTimelineEnd`, `Slip`;
  `TimelineModel::amend_batch`; rippled variants of delete, region cut, paste, trims.
- kt-app: toolbar button, indicator, gestures (`timeline.rs`), `controls.rs`, menus, `user_store`, i18n ×5.
- kt-engine, kt-gpu, kt-fx: untouched (FX state survives by id). Project format, OTIO: nothing.
- Feature notes: F-TL-001, F-TL-002, F-TL-008.

## The owner's answers (2026-11-30, `docs/ktprompts/kkt-26.11.30.txt`)

- Q1 (A9, 2026-11-20): the ripple refuses and highlights a spanning event; his live check C9.
- Q2, line 10, whole: "Three modes like Vegas" — option (c), row G7: the button has four positions: off, affected tracks, affected
  tracks with markers and areas, all tracks with markers and areas (design D1, D3).
- Q3, line 11, whole: "A move is a move (rec.)" — option (a), row G8: a dragged event never ripples.

No question is left.
