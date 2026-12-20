# Proposal: timeline-gestures-f1-f5

## Why

The owner's remarks of 2026-11-29 (`docs/ktprompts/kkt-26.11.29.txt` lines 11–15, registry F1–F5), verbatim:
"При выделении нескольких событий их нельзя взять и переместить на другие треки мышкой почему-то"; "по прежнему
если выделить регион и сделать ctrl+c ctrl+v то почему-то копируется событие целиком вместо выделенного региона с
соытиями"; "ctrl+x или ctrl+s тоже не работает - хочется вырезать регион и вставить в другое место"; "я немогу
расширить событие если у него есть фейд? оно просто не дает тянуть"; "я не могу фейд уменьшить в ноль вообще … это
зависит от масштаба таймлайна". Five defects, found-defects 1006–1010.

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
