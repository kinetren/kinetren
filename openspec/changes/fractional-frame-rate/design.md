# Design: fractional-frame-rate

> DESIGN ONLY (2026-11-30), base `de970e81`. The owner's G11; the arithmetic in F-SPD-005 "The project's own rate".

## D1. The rate and the grid

`FrameRate { num: u32, den: u32 }` (reduced; `den ∈ {1, 1001}` offered, any accepted from a file if `num/den ≤ 240`).
`frame_start(n) = floor(n · 90000 · den / num)` in i128; `frame_index(t)` = the largest n with `frame_start(n) ≤ t` (closed form:
`floor((t · num + num − 1) / (90000 · den))` corrected by one step); both exact, no float. `frame_step_after(n)` replaces the constant
step. With `den = 1` and `90000 % num == 0` every value equals today's: integer projects keep their bytes (t4415).

## D2. Callers

The 86 uses of `frame_step` in 23 files (counted 2026-11-25) fall in three forms: (a) `t + step` walking frames → `frame_start(i + 1)`;
(b) `t / step` → `frame_index(t)`; (c) a duration in frames × step → `frame_start(i + k) − frame_start(i)`. A guard (t4416) scans the
crates for `frame_step()` used as a constant multiplier outside `kt-time`. The audio side is untouched (its burst is 1920 ticks).

## D3. Where the rate is chosen

The project settings list 23.976, 24, 25, 29.97, 30, 50, 59.94, 60 (and custom); the first clip sets the project's rate to its own
fraction (the notice "fps stays …" goes); a composition may keep its own rate (R.62). A clip of another rate is conformed by the
existing floor rule (F-SPD-005), now on a fractional grid.

## D4. Timecode

The ruler, the timecode field and the counter titles count frames of the fractional grid; 29.97 and 59.94 show drop-frame
(`hh:mm:ss;ff`, frames 0 and 1 dropped every minute except every tenth) by default, non-drop on the project's choice.

## D5. Format, OTIO, render

`fps` written as `"24000/1001"` when fractional, as today's integer otherwise (by content). OTIO's rate is the fraction. The render
writes the rate as itself (t3601 holds the muxer half); its frame count is `frame_index(end)`.

## Rejected

- **A finer tick (1/360 000 s)** — every file and every seed changes for the same result; the owner allowed breaking only if simpler.
- **Rounding 23.976 to 24 at render** (Q81 c) — he chose the fraction.
