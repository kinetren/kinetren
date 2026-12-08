# Proposal: controls-preset-look

> DESIGN ONLY (spec session, 2026-12-05, base orch `bca9f4ce`). Tests: t4430–t4437. Note F-UI-013.

## Why

The owner, `docs/ktprompts/kkt-26.12.05.txt` line 44 (H35), whole: "если я не ошибаюсь, то в других программах пики
аудио дорожек отображаются по разному, а когда я переключаюсь на другие \"пресеты управления\" - я по прежнему вижу наш
вариант.. да и в целом программа слабо имитирует другие лейауты и привычки в этом плане."

Today a style (`controls.rs` `Style`: ours, VEGAS, Premiere, Resolve, Final Cut, After Effects) carries keys, a panel
arrangement and the wheel. The look of the timeline and the habits of a click are ours under every tile. He is right on
the peaks: Premiere and Resolve draw a rectified waveform from the bottom by default; we draw a centred stereo one
(F-UI-013).

## What Changes

- **A style carries a LOOK**:
  - the waveform shape: centred and mirrored (ours, VEGAS) or rectified from the bottom (Premiere, Resolve), with stereo
    split or summed;
  - whether the waveform follows the event's volume: off in every tile, offered;
  - the filmstrip: continuous (ours, Resolve), head–center–tail (VEGAS), head and tail (Premiere);
  - track names: ours as today, "1, 2" (VEGAS), "V1/A1" (Premiere, Resolve).
- **A style carries HABITS**:
  - what a click on empty timeline space does: move the playhead (ours, VEGAS) or clear the selection only (Premiere,
    Resolve);
  - placing from the bin: VEGAS's double-click at the playhead on the selected track; Premiere's `,`/`.` insert and
    overwrite at the playhead on the selected track; Resolve's F9/F10/F12.
- **Each item is a row of Preferences › Controls** under the tile, changeable by itself and remembered (rule 23).
  Picking a tile sets them all; ours is exactly today's.
- **The settings code** gains a version carrying these fields; an older code opens with its tile's defaults.

## Capabilities

### Modified Capabilities

- `ui-controls`: a style's look and habits.

## Impact

- kt-app only: `controls.rs` (fields, codes), the waveform mesh and the filmstrip in `timeline.rs`, the row names, the
  empty-space click, the bin's place commands, Preferences › Controls, i18n ×5. No engine, no format.
