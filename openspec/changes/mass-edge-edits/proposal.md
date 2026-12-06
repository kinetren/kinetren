# Proposal: mass-edge-edits

## Why

The owner, kkt-26.12.07 line 4 (J2, verbatim in `docs/ktprompts/kkt-26.12.07.txt`): "не хватает какого-то
_интуитивно-понятного_ способа массового редактирования, например - есть звук с повторяющейся фразой … режешь фразы на 4
слова например выделяешь ctrl четные события - копируешь, а дальше хочешь их продлить до исходной длинны с левого края а с
правого - укоротить (т.е. по сути получить нечетные события) - вот приходится руками возиться... это только мелкий пример
интуитивно понятной вещи. так-то там побольше можно насобирать."

His example has three parts, and the build fails at each:
- **A trim moves only the event under the hand.** The selection travels with a move, not with a trim.
- **Each edge must land on its own place.** That place is the word boundary in the SOURCE, and the magnet does not know
  it: after a copy, the original cut is not next to the copy on the timeline.
- **Selecting every other word is clicking each.** There is no range select, Select All, Invert or "every other".

Other editors (F-TL-017):
- Premiere and Resolve trim several EDIT POINTS, which must be selected separately from the clips.
- Vegas trims one event at a time.
- None lands each edge on its own source cut.

## What Changes

- **The selection trims together**: dragging an edge of a selected event trims the same edge of every selected event by
  one delta, in one undo step. The event that holds the others back is drawn red and named (D1).
- **Each edge snaps to its own material's cuts**: while dragging, each moving edge also catches the places where its
  source was cut in any event of that media, through its own speed map. So "every word back by one" is one drag (D2).
  The example becomes two drags.
- **Selecting many**:
  - Shift+click selects the run on a track.
  - **Edit › Select** has All, None, Invert, Every other, Same source, and Forward / Backward from the playhead. The
    same items are in the timeline's context menus, and each has a key row, unbound until the owner gives keys (D3).
- **Fill and trim for the selection**:
  - double-clicking an edge zone grows that edge to its neighbour (or the material's end), on every selected event;
  - Trim start/end to the playhead and Extend to the playhead act on every selected event the playhead reaches;
  - each says which events it could not reach (D4).
- A class walk of every editing verb against "repeat per event" (D6). The fade and level drags of a selection are
  recorded as the next stage.

## Capabilities

### Modified Capabilities

- `ui-timeline`: selection-wide edge trims with per-event material snapping, range and pattern selection, fill to the
  neighbour, trims to the playhead for a selection.

## Impact

- kt-app only:
  - `timeline.rs`: the edge drag, the snap targets, the edge double click;
  - `app.rs`: the selection bodies and the trims to the playhead;
  - `controls.rs`: `Cmd` rows for the selection commands and Extend to playhead, appended, unbound;
  - the per-state index (`EventIndex`): `material_cuts` per revision;
  - the guide and the catalogs ×5.
- No model, file or engine change.
- Tests t4470–t4481 (spec-features' fifth block).
- Order:
  - implement after `ripple-and-trim-modes` (the press-modifier reading);
  - `edge-rate-stretch` reuses D1's batch;
  - J3 (Ctrl+A / Ctrl+D frame stepping in OWN) keeps Ctrl+A, which is why Select All stays unbound in OWN.
