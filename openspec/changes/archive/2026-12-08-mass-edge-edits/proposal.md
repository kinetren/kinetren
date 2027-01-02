# Proposal: mass-edge-edits

## Why

The owner, kkt-26.12.07 line 4 (J2, verbatim in `docs/ktprompts/kkt-26.12.07.txt`): "some
_intuitively clear_ way of mass editing is missing, for example - there is sound with a repeating phrase … you cut the phrases into 4
words, say, select the even events with ctrl - copy, and then you want to extend them to the original length from the left edge and from the
right - shorten (i.e. in essence get the odd events) - and you have to fiddle by hand... this is only a small example
of an intuitively clear thing. one can gather more of them there."

The request is the CLASS, not the example (kkt-26.11.22; the owner repeated it on this very design, J8: "it was just an
example"): one edit made on ANY selection of events at once, each event landing relative to its own material. How he
selected, how many events and what they hold are the example's incidentals. On today's build the example fails twice:
- **A trim moves only the event under the hand.** The selection travels with a move, not with a trim.
- **Each edge must land on its own place.** That place is the cut in the SOURCE, and the magnet does not know it: once a
  piece is moved or copied away, its original cut is not next to it on the timeline.

Other editors (F-TL-017):
- Premiere and Resolve trim several EDIT POINTS, which must be selected separately from the clips.
- Vegas trims one event at a time.
- None lands each edge on its own source cut.

## What Changes

- **The selection trims together**: dragging an edge of a selected event trims the same edge of every selected event by
  one delta, in one undo step. The event that holds the others back is drawn red and named (D1).
- **Each edge snaps to its own material's cuts**: while dragging, each moving edge also catches the places where its
  source was cut in any event of that media, through its own speed map, so edges of events of different lengths each land
  on their own cut in one drag (D2). The example becomes two drags.
- **Shift+click selects a run** on a track, as Shift+click already does in the bin and the curves (D3). Nothing else is
  added to selection: revision 1's Edit › Select items (Every other, Invert, None, Same source, Forward/Backward, All)
  are removed. "Every other" copied how he selected in the example, and the rest had no use of their own here (design
  D8, D9).
- **Fill and trim for the selection**:
  - double-clicking an edge zone grows that edge to its neighbour (or the material's end), on every selected event;
  - Trim start/end to the playhead and Extend to the playhead act on every selected event the playhead reaches;
  - each says which events it could not reach (D4).
- A class walk of every editing verb against "repeat per event" (D6); every item's own use (D9). The fade and level drags of a selection are
  recorded as the next stage.

## Capabilities

### Modified Capabilities

- `ui-timeline`: selection-wide edge trims with per-event material snapping, Shift+click run selection, fill to the
  neighbour, trims to the playhead for a selection.

## Impact

- kt-app only:
  - `timeline.rs`: the edge drag, the snap targets, the edge double click;
  - `app.rs`: the Shift+click run and the trims to the playhead;
  - `controls.rs`: a `Cmd` row for Extend to playhead, appended, unbound;
  - the per-state index (`EventIndex`): `material_cuts` per revision;
  - the guide and the catalogs ×5.
- No model, file or engine change.
- Tests t4470–t4481 (spec-features' fifth block).
- Order:
  - implement after `ripple-and-trim-modes` (the press-modifier reading);
  - `edge-rate-stretch` reuses D1's batch;
