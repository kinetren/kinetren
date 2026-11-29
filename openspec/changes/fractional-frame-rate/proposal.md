# Proposal: fractional-frame-rate

> DESIGN ONLY (spec session, 2026-11-30). The owner's answer to Q81 (`docs/ktprompts/kkt-26.11.30.txt` line 16, row G11). Note
> F-SPD-005; found-defects 823. Tests reserved: t4415–t4419.

## Why

His answer, whole: "п.1. дробная частота. я за breaking changes если это проще." — option (a): the project (and a composition) may
have a fractional rate; breaking changes are allowed if simpler. Today `ProjectSettings.fps: u32` and `FpsGrid` require
`90000 % fps == 0`: a 23.976, 29.97 or 59.94 clip leaves the project at its integer rate, and one frame repeats every 42 s, 33 s or 17 s.

The choice of the means is ours ("если это проще"): a fraction on the 90 kHz tick (this change) touches the frame grid's ~86 callers in
23 files; a finer tick (1/360 000 s) touches ~434 literals in 55 files, every `.kt` and the noise seeds of every effect that seeds by
the burst. The fraction is the simpler, so it is taken, and it breaks nothing in older files.

## What Changes

- **`FrameRate { num, den }`** replaces `fps: u32` in the project and in a composition's own rate (`Sequence.fps`); 24/25/30/50/60 are
  `den = 1`; 30000/1001, 24000/1001, 60000/1001 (and their doubles) are offered by name (29.97, 23.976, 59.94).
- **The frame grid becomes a function**: frame n starts at `floor(n · 90000 · den / num)` ticks; 29.97 is exact (3003 ticks), 23.976 and
  59.94 return to whole ticks every 4 and 2 frames, at most 1 tick (11 µs) off, never adding up. `FpsGrid::{frame_index, frame_start,
  align_floor, frame_step}` keep their names; `frame_step` becomes the step AFTER frame n (`frame_start(n+1) − frame_start(n)`); the
  callers that add a constant step move to `frame_start(index + k)`.
- **The first clip sets the project's rate** whatever it is (the "fps stays …" notice goes); the project settings list the NTSC rates.
- **Timecode** of 29.97 and 59.94 is drop-frame by default (a label rule: `timecode-is-text`'s counter and the ruler), non-drop on
  choice; 23.976 has no drop-frame.
- **Muxer and OTIO**: the render writes the rate as itself (already: `MuxConfig.frame_rate`, t3601); OTIO writes the fraction.

## Capabilities

### Modified Capabilities

- `time-model`: the frame grid as an exact function of the frame number on the 90 kHz tick.

## Impact

- kt-time (`FpsGrid`, `FrameRate`), kt-model (`ProjectSettings`, `Sequence.fps`, `validate`, the first-clip rule), kt-engine (every
  `frame_step` caller: the order, the prefetch, the video frame map, the export's frame count), kt-app (the settings, the ruler's
  timecode, the notice), kt-otio (rate), kt-cli. Format: a fractional rate is the next file version by content; integer projects are
  byte for byte as before.
- The `.kt` of an integer project does not change; nothing goes through the import door.
