---
id: F-SPD-005
title: Bringing source frame rate to the project grid
status: researched
priority: B
cost: L
category: time/retiming
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26, kdenlive-26.08]
we_have: partial
crates: [kt-engine, kt-media, kt-model, kt-app]
invariants: [4, 7, 11]
ui_rules: [4, 16, 19]
round: null
point: null
tests: []
depends_on: [F-SPD-003, F-MED-004]
trackers: []
services: []
checked: 2026-09-23
---

# F-SPD-005 — Bringing source frame rate to the project grid

## Essence

A 30p clip, a 60p clip and a 23.976 clip get into a 25 fps project. On every frame of the project one must decide
which frame of the source to show: the nearest one, the previous one (floor), a blend of two neighbouring frames, or one synthesised from motion. To the editor's eye this is either a slight judder every few
frames, or soft doubling, or "as if native", at the cost of rendering. The question of the note is where
this rule lives and what happens when the frame rates coincide.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026 | Resample mode of the EVENT (Smart / Force / Disable) and the default in the project properties | the rule is on the event with the project default; Smart blends neighbouring frames only when the rates differ, Disable — the nearest frame [NOT VERIFIED against the primary source: Vegas help was not opened from this environment; known from the interface 19–22] |
| Adobe Premiere | 26 | Interpret Footage → Assume this frame rate; Time Interpolation (Frame Sampling / Frame Blending / Optical Flow) on the clip | the file's rate is redefined by INTERPRETATION (it changes the clip's duration), the method of conforming is a property of the clip [NOT VERIFIED against the primary source] |
| DaVinci Resolve | 21 | Project Settings → Mixed Frame Rate Format; Retime Process (Nearest / Frame Blend / Optical Flow) on the project and on the clip | the rule is on the PROJECT: "DaVinci will create extra frames for the 23.97 fps clips using the frame interpolation settings of the retiming process (nearest, frame blend, or optical flow, as set in the project settings), and it will drop every second frame of the 60 fps clips" |
| Final Cut Pro | 12.3 | Rate Conform (Video inspector): Fast (Floor) / Fast (Nearest Frame) / Good (Frame Blending) / Better (Optical Flow) / Best (Machine Learning) | the rule is on the CLIP; "If the selected clip has the same frame rate as the project, the Rate Conform section doesn't appear in the Video inspector"; "Fast (Floor) is the default setting. Final Cut Pro duplicates frames or rounds down to the nearest whole frame to match the clip's frame rate to the project's frame rate" |
| After Effects | 26 | Interpret Footage → Conform to frame rate; the Frame Blending switch on the layer (Frame Mix / Pixel Motion) | the rate is an INTERPRETATION of the FOOTAGE, the blending is a layer switch; the composition computes at its own fps [NOT VERIFIED against the primary source] |
| Kdenlive | 26.08 | the MLT project profile | the clip is conformed to the profile by the nearest frame; the clip has no rule of its own; hence the requests to "change the project to fit the clip" — the same as for F-MED-004 |

## The trick behind it

**1. In FCP the section appears only on a mismatch — and this is the same trick as with Spatial Conform.** The control takes no space and at the same time REPORTS a fact: when the section is visible, the rates diverge. In Resolve, on the contrary, the rule is on the project, and the person learns of the mismatch from the judder.

**2. In Resolve the project frame rate is LOCKED by the first clip.** While the timeline is empty the fps can be changed; after the first clip the field is grey, and the only way out is a new project. This is the answer to "the first clip sets the project", carried to the extreme: not a hint, but a lock.

**3. "Floor" and "nearest" are different answers, and FCP's default is floor.** Floor duplicates the frame backwards and never shows a frame from the future; Nearest rounds in both directions and in places runs half a frame ahead of the sound. Our `clip_frame_keys` sets floor on the file's grid — exactly FCP's default, without a name and without a choice.

## Pros

- A rule on the clip (FCP) — 60p footage going into slow motion gets Optical Flow, while a 25→30 interview gets floor; one project, different answers.
- A rule on the project (Resolve) — switching after the fact for the whole edit.
- A section-by-fact (FCP) — the control takes no space while there is nothing to decide.

## Cons

- The frame-rate lock (Resolve) — the mistake of the first clip costs a new project.
- Blending and optical flow cost a full second decode and are not deterministic between versions (see F-SPD-003).
- Footage interpretation (Premiere/AE) changes the clip's DURATION and desynchronises it from its own sound if the latter has not been reinterpreted.

## What users say

> DaVinci will create extra frames for the 23.97 fps clips using the frame
> interpolation settings of the retiming process (nearest, frame blend, or optical
> flow, as set in the project settings), and it will drop every second frame of the
> 60 fps clips.
> — Frame.io blog, "Mixing Frame Rates in DaVinci Resolve – Part 2", 07.10.2019,
> https://blog.frame.io/2019/10/07/mixed-rates-resolve-part-2/

> If the selected clip has the same frame rate as the project, the Rate Conform
> section doesn't appear in the Video inspector.
> — Final Cut Pro User Guide 12.3, "Conform frame sizes and rates",
> https://support.apple.com/guide/final-cut-pro/conform-frame-sizes-and-rates-ver3363b44e/mac
> (accessed 2026-09-23)

## How it fits Kinotrain

CAPABILITY: openspec/specs/video-plan/

### What already exists

- Floor on the file's grid — `clip_frame_keys` (`src/libs/kt-engine/src/video.rs`), one
  function for both the order and the read (invariant 4); the procedural source is computed on
  the continuous tick (R.56).
- Frame blending on the event ("Frames: blending", R.37) — `blend_frames` there, the
  kernel `dissolve_into`; the pair is resolved by the same function.
- Synthetics with their own frame grid — `SyntheticSource::with_video_fps`
  (`src/libs/kt-media/src/synthetic.rs`): on it floor and nearest are distinguishable.
- The project fps — a whole number dividing 90 000 (`ProjectSettings.fps: u32`, `TICK_HZ % fps == 0`). 29.97 is whole in
  ticks (30000/1001 = 3003 ticks a frame) and is refused only by the whole number's type; 23.976 and 59.94 are not whole.

### What is missing

- The rule itself as a choice: the floor is hard-wired; "nearest" and "blending of neighbours by the fractional position" are not selectable; "optical flow" — F-SPD-003.
- The place of the rule: for a project with an exception on the event — the same pair as the frame-conform rule (F-MED-004, R.62).
- A message about the mismatch at placement — R.62 reports about proportions; the frame rate is the neighbouring line of the same hint.

### What gets in the way

- The frame key in the cache is the source's pts (invariant 4): "nearest" changes the tick→frame map, and the order must be computed by the same function as the read.
- Invariant 11: changing the default would shift GOLDEN_VIDEO on the 30p fixtures in a 25p project — the default must stay floor.

## The project's own rate: the question to the owner (Q81, 2026-11-25)

Read on 3f1f9e6b (found-defects 823; the muxer half is done, t3601). Not one of his claims: no line of `docs/ktprompts` asks for
it; the first-clip notice (`first_clip_fps_kept`) is what a person sees today.

**The arithmetic** (90 000 ticks a second):

| Rate | Ticks a frame | Whole |
|---|---|---|
| 24, 25, 30, 50, 60 | 3750, 3600, 3000, 1800, 1500 | yes |
| 30000/1001 (29.97) | 3003 | **yes** |
| 24000/1001 (23.976) | 3753.75 | every 4 frames (15015) |
| 60000/1001 (59.94) | 1501.5 | every 2 frames (3003) |
| 120000/1001 | 750.75 | every 4 frames |

A tick of 1/360000 s is the least that holds 23.976, 29.97, 59.94 and 119.88 whole (15015, 12012, 6006, 3003).

**What happens today** with such footage: the first clip leaves the project's rate alone and says so; frames land by the
floor on the project grid. 23.976 in a 24 project: one frame shown twice every 41.7 s; in a 25 project about one a second;
29.97 in 30: one every 33.4 s; 59.94 in 60: one every 16.7 s. Sound is not touched.

**What the two ways cost in the code** (counted in `src/*/src`): the frame step is asked in 86 places of 23 files; the number
90000 is written in 434 places of 55 files (687 more in tests) and the 15/8 of the sound in about a hundred. Effects seed
their grain by the burst's TICK (`burst_index`: noise, VHS Tape, Datamosh, the generators), so another tick changes what
every project with them looks like.

| | a: a fraction as the rate, the tick stays | b: the tick becomes 1/360000 s | c: nothing but a slowed delivery | d: as today |
|---|---|---|---|---|
| The invariant "time in ticks; a frame is a whole number of them" | whole for 29.97; for 23.976 and 59.94 it reads: frame n starts at floor(n · 90000 · den / num), an exact function of n, back on the tick every 2 or 4 frames; at most 1 tick (11 µs) off, never adding up | unchanged in words, another number | unchanged | unchanged |
| `.kt` | `fps` of a project or a reel may be a fraction; only a file that holds one takes a higher version, older builds refuse it by number; existing files: no byte changes | EVERY time number is ×4: every project is rewritten at its first save, older builds refuse all of them, the git history of a project is one full rewrite, a converter at read for the old ones | nothing | nothing |
| Pictures of existing projects | the same | noise, VHS, Datamosh, generators change unless each divides by 4; all stored frames again | the same | the same |
| `.otio` | the rate is a number there already; loses nothing | the same, tick constant in `metadata["kt"]` | — | — |
| The render | 23.976 as itself (t3601) | the same | a 24 project is written with the 23.976 clock: the same frames, 3.6 s longer an hour, the sound resampled with it (1.7 cents lower) | — |
| Size | L in two stages: 1 — the fraction in the project, 29.97 exact, the settings' list (29.97), the first clip sets it; 2 — the uneven rates, `FpsGrid` by function in those 86 places, 23.976 and 59.94 | XL, touches every crate, nothing beside it | M | 0 |

With a or b the timecode of 29.97 is a label matter (drop-frame): `timecode-is-text`'s `count_fps` grows to the fraction.

**Recommended: a, stage 1 now, stage 2 when he has footage that needs it.** Stage 1 alone makes 29.97 exact with no new rule.

**His answer** (2026-11-30, `kkt-26.11.30.txt` line 16): "point 1. fractional rate. I am for breaking changes if it is simpler." — the design of
the means is spec-engine's (row G11; its D1 compares the fraction with a 360 kHz tick). The text as it was put (Q81):

> The project's rate. Now a project can only have whole fps (24, 25, 30, 60…). Video at 23.976, 29.97 and 59.94 (cameras,
> phones, TV) falls onto a whole grid: in a 24 fps project 23.976 video repeats one frame every 42 s, 29.97 in 30 — every 33 s,
> 59.94 in 60 — every 17 s; sound is not touched. At the first such file dropped in the program says «the fps stays…». This is not your
> request, I found it myself (found-defects 823).
>
> a) The project learns fractional rates, files and everything old do not change. 29.97 comes out exact; 23.976 and 59.94 — with the frame's
> start rounded to 1/90000 s (it does not accumulate, ear and eye will not notice). Done in two steps, the first only 29.97. (recommended)
> b) We refine the unit of time 4-fold. All rates exact, but all your .kt are rewritten, old builds will not open them, and noise, VHS and
> Datamosh in old projects will look different.
> c) The project's rate stays whole, but the render can "slow" 24 to 23.976: +3.6 s an hour, sound 1.7 cents lower.
> d) Leave as is.
>
> And a question for you: do you have footage at such rates (camera, phone), or are your sources only 24/25/30/60?

## Estimate

| What | Answer |
|---|---|
| Scope | L: the rule on the project and the event, a tick→frame map with three answers, a hint |
| Where the main work is | kt-engine (`clip_frame_keys`), kt-model (fields), kt-app (hint, project window) |
| Project format | a rule field on the project and the event, a round version |
| Tests | floor/nearest/blending on synthetics with a grid; GOLDEN does not move on the default |
| Depends on | F-MED-004 (the place of the rule), F-SPD-003 (optical flow) |
| Breaks compatibility | no, with the default "floor" |

## Verdict

**Deferred (R.62).** The owner named "different fps" in one complaint together with the aspect
ratio, but frame-rate conforming is a different stage of the pipeline (the tick→frame map, not geometry),
and the R.62 round decided not to mix them. The default "floor" in our case matches FCP; a name and a choice are missing. Take it after F-MED-004, in the same pair "project + exception on the event"
and with the same hint at placement.

## Sources

- Final Cut Pro User Guide 12.3, "Conform frame sizes and rates":
  https://support.apple.com/guide/final-cut-pro/conform-frame-sizes-and-rates-ver3363b44e/mac
  (accessed 2026-09-23)
- Frame.io, "Mixing Frame Rates in DaVinci Resolve" (parts 1–5, 2019):
  https://blog.frame.io/2019/09/30/mixed-rates-resolve-part-1/ ,
  https://blog.frame.io/2019/10/07/mixed-rates-resolve-part-2/
- DaVinci Resolve 18.6 manual, "Mixed Frame Rates" (the page did not open from this environment, 404): https://www.steakunderwater.com/VFXPedia/__man/Resolve18-6/DaVinciResolve18_Manual_files/part1321.htm
- The frame-rate lock after the first clip: https://beginnersapproach.com/davinci-resolve-frame-rate-issues-fixes/
  (accessed 2026-09-23)
- Vegas / Premiere / After Effects — from memory of the interface, primary sources not opened
  [NOT VERIFIED]

## The owner's answer (2026-11-30, Q81 → G11)

"point 1. fractional rate. I am for breaking changes if it is simpler." Change `fractional-frame-rate` (design D1) compares the two
ways again by cost and by what breaks, and recommends the finer tick (b, 1/360000 s): frames stay whole for every rate,
the file's break is shared with `project-scale`'s version 12, and the grain keeps its look by seeding from the former tick
(`grain_tick`). Option a's stage 1 (29.97 only) is the fallback if b cannot be released with `project-scale`.
