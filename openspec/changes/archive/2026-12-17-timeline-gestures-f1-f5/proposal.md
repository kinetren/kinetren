# Proposal: timeline-gestures-f1-f5

## Why

The owner's remarks of 2026-11-29 (`docs/ktprompts/kkt-26.11.29.txt` lines 11–15, registry F1–F5), verbatim:
"With several events selected they somehow cannot be taken and moved to other tracks with the mouse"; "still,
if you select a region and do ctrl+c ctrl+v, for some reason the whole event is copied instead of the selected region with
events"; "ctrl+x or ctrl+s does not work either - one wants to cut a region and paste it elsewhere"; "I cannot
extend an event if it has a fade? it just does not let me drag"; "I cannot shrink a fade to zero at all … this
depends on the timeline's scale". Five defects, found-defects 1006–1010.

## What Changes

- A batch of selected events moves across the tracks of the dragged event's kind (F1).
- Copy takes what was pointed at last: a region set after the selection copies itself with its events (F2).
- `Cmd::Cut`: Ctrl+X in every style and Edit › Cut — Copy, then what it took goes (F3).
- At a fade the event's edge is the trim, not the fade's joint (F4).
- A corner fade's inner edge is the corner handle's gesture, which reaches zero at any zoom (F5).

## Capabilities

### Modified Capabilities

- `ui-timeline`: the batch, Copy and Cut, the fade's edges.

## Impact

kt-app `timeline.rs`, `app.rs`, `controls.rs`, `toolbar.rs`, catalogs ×5; kt-model `ops.rs` (`punch_out_of`). No model
or file format change, nothing for OTIO.
