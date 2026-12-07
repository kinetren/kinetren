# Proposal: selection-carry-frame-region

## Why

The owner, kkt-26.12.07 (verbatim in `docs/ktprompts/kkt-26.12.07.txt`):

- J1: "при выделении selection (который ctrl + мышь) - морфер выделяется но при попытке перенести - переносятся
  только основные события. а еще если начать выделение на одном зуме и покрутить колесико - то это выделение
  останется относительно позиции экрана, а должно пересчитываться по зуму таймлайна".
- J3: "не работает ctrl+a ctrl+d когда хочешь покадрово пройтись - работает только ctrl+мышкой_по_кнопке. а еще
  хочется и покадрово ходить и иметь возможность выделить таким образом регион".

## What Changes

- A press on a selected event keeps the selected morph and camera blocks; the move carries them by the block's
  shift in the same undo step. Grabbed by a selected morph or camera block, the whole selection moves.
- The timeline's selection frame keeps its anchor as a tick and a row; the curves' segment sweep as a tick; the
  bin's frame in the bin's own coordinates. A wheel scroll or zoom mid-gesture no longer moves the corner.
- Ctrl+A / Ctrl+D step a frame in our layout. Shift+←/→, Ctrl+Shift+A/D and Ctrl+Shift+click on Back/Forward step a
  frame and draw the region (F-TL-018): the edge under the playhead goes with it, as a text caret's selection.
- Two new key-table commands, `FrameRegionPrev` / `FrameRegionNext` (44, 45), in five catalogs.

## Capabilities

### Modified Capabilities

- `ui-timeline`: a batch moves everything selected; a frame in progress is anchored in time (t3763, t3764).
- `transport`: Ctrl+A/D frame steps; the frame step with Shift draws the region (t3762).

## Impact

kt-app `timeline.rs` (`Riders`, `Drag::Selection`, the rubber anchor), `app.rs` (`frame_step_region`),
`controls.rs`, `toolbar.rs`, `automation.rs`, `bin_panel.rs`; catalogs ×5; the guide's shortcuts. The requirement
texts and scenarios were written into the main specs in the same commit (this change is archived as synced).
Live `selection_carry`.
