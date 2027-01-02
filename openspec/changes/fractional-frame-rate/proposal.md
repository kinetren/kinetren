# Proposal: fractional-frame-rate

> DESIGN ONLY (spec-engine, 2026-11-30, base orch `de970e81`). The owner's G11 (Q81): "item 1. fractional rate. I am for breaking
> changes if that is simpler." Found-defects 823 (the project half), note F-SPD-005
> (`docs/features/time/retiming/frame-rate-conform.md`). Tests reserved: t4190–t4197.

## Why

A project's rate can only be a whole number that divides 90 000 (`ProjectSettings.fps: u32`, `FpsGrid::new` panics
otherwise). Footage at 23.976, 29.97 and 59.94 (cameras, phones, TV) falls onto a whole grid, so one frame repeats:

- 23.976 in a 24 project: every 42 s;
- 29.97 in 30: every 33 s;
- 59.94 in 60: every 17 s.

The owner chose fractional rates. He accepts breaking changes if they make it simpler.

## The two ways, compared (design D1)

- **29.97 first (option a), the tick stays 1/90000 s.**
  - Stage 1 is small: 29.97 is 3003 ticks, so only the rate's TYPE refuses it.
  - Stage 2 (23.976 = 3753.75 ticks, 59.94 = 1501.5) makes frames of unequal length (3753/3754).
    - It must teach every "frame step" use (59 sites in 20 files) and every `t += step` loop (about 25) a frame function.
    - Its bugs are silent: drift, a step used as a duration, a blend weight per step.
    - Nothing breaks in files.
- **A finer tick (option b): 1/360000 s.** Every 1001-family rate becomes whole:
  - 23.976: 15015 ticks;
  - 29.97: 12012;
  - 59.94: 6006;
  - 119.88: 3003.

  Frames stay of equal length, and the grid code stays as it is. The cost is wide but mechanical:
  - the literal 90 000 is in 206 product lines in 48 files, and 964 test lines;
  - the sound's 15/8 is in about a hundred places;
  - every time value in a file is ×4, which needs a breaking file version, through the import;
  - the disk caches go cold once.

## What Changes (recommended: the finer tick)

1. **Every tick goes through one constant.** No literal 90 000 outside kt-time, guarded by a scan. This changes no behaviour
   and can merge in pieces beside other work.
2. **`TICK_HZ` = 360 000.**
   - The audio burst becomes 7680 ticks; tick↔sample is 2/15.
   - Grain seeds read the time at the former grain (`tick / 4`), so noise, VHS, the camera and the noise generator look as
     they did.
   - The disk salts and the media index's version rise once.
3. **The rate is a fraction** (`Rate { num, den }`) in the project, the reels, the settings window, the welcome window and
   the render dialog.
   - The first clip sets a fractional rate.
   - The timecode of 29.97 and 59.94 is drop-frame by default (`;`), with non-drop selectable; 23.976 counts at 24.
4. **The file.** Version 12 takes the time values ×4. It is shared with `project-scale`, so a person imports each project
   once. The import of a version ≤ 11 multiplies every time value, including plugin parameters whose unit is ticks.

## Capabilities

### Modified Capabilities

- `time-model`:
  - the unit becomes 1/360000 s;
  - the burst becomes 7680 ticks;
  - the frame rate is a fraction whose frame is a whole number of ticks;
  - drop-frame timecode;
  - no literal tick rate outside kt-time.
- `project-format`:
  - the rate is a fraction;
  - the import of version ≤ 11 scales the time values.
- `export`: a fractional project writes its own rate.

## Impact

- **Code:**
  - kt-time (the constant and `FpsGrid` over `Rate`);
  - every crate's literals (step 1);
  - kt-model (`ProjectSettings.fps`, the reel's `fps`, `validate`);
  - kt-engine (`video_frames_in`, `Rate::whole` sites, the render cache's `fps`);
  - kt-media (`synthetic`, `segment`);
  - kt-ffmpeg (`gop_frames`);
  - kt-plugin-api (`noise_seed`; the time unit in the ABI's version);
  - the plugins that read ticks;
  - kt-otio (`RationalTime` at `TICK_HZ`, `KtSettings.fps`);
  - kt-app (the lists, the first clip, timecode).
- **Files:**
  - version 12 together with `project-scale`;
  - older builds cannot open new files;
  - the render cache's FORMAT and the media index's version rise;
  - the prerender is cold once.
- **Pictures and sound:** unchanged for existing projects (the seeds at the former grain; audio identical by the exact
  ratio).
- **Idle:** nothing.
