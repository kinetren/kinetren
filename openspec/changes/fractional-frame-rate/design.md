# Design: fractional-frame-rate

> DESIGN ONLY, revision 1 (spec-engine, 2026-11-30, base orch `de970e81`). The owner's G11. The counts are from the tree at
> `de970e81`, product code only (tests apart). Note F-SPD-005 counted 86 frame-step sites and 434 literals; the narrower
> count (no tests, no comments) is used here.

## Context

- **kt-time** (`src/libs/kt-time/src/lib.rs`):
  - `TICK_HZ = 90_000`, `AUDIO_BURST_TICKS = 1920`, `Tick(i64)` serialised bare.
  - `FpsGrid { fps: u32 }` asserts `TICK_HZ % fps == 0`.
  - `frame_step`, `frame_index`, `frame_start` and `align_floor` assume one whole step.
- **Rationals already exist at the edges:** `kt_ffmpeg::Rate { num, den }` (the muxer writes 24000/1001 as itself, t3601),
  `MediaInfo.fps: Option<(u32, u32)>`, and the plugin `Placement { fps_num, fps_den }`.
- **Where the integer rate lives:**
  - `ProjectSettings.fps: u32` (`project.rs:3865`), a reel's `fps: Option<u32>` (`:1094`), `validate` → `BadFps`;
  - `export.rs` `video_frames_in(fps: u32)`, `Rate::whole`;
  - `render_cache.rs` (manifest `fps: u32`), `segment.rs`, `gop_frames`;
  - timecode (`util.rs:418`, `genmedia.rs:322`), the settings list (`settings_window.rs:17`, "29.97 does not fall here by
    construction"), the first clip (`app.rs:7628-7650`, `first_clip_fps_kept`);
  - OTIO `grid_fps` rounds 29.97 to 30.
- **Time values persisted:**
  - about 35 `Tick` fields of the model in the project file;
  - the media index (thumbnails by `t_ticks`, the sync offset, the reel previews);
  - the render cache's `DiskKey` (`moment_key` hashes `plan.t` and `inner_t` as ticks);
  - OTIO `RationalTime` at rate 90 000.
- **Values derived from a tick:**
  - `noise_seed(burst_index)` hashes the burst's tick as `u32` (`kt-plugin-api/src/barrier.rs:28`). It is used by VHS Tape
    (`deck.rs:180-191`, also `t = burst / 90000.0`), stylize/noise, the camera sensor and the noise generator
    (`lowbias32(pts as u32 ^ …)`).
  - Datamosh keys by packet index, and the LFOs by sample position: neither depends on the unit.

## D1. The two ways

| | a: a fraction, the tick stays (29.97 first) | b: tick = 1/360000 s |
|---|---|---|
| 29.97 | 3003 ticks, whole: stage 1 changes only the type | 12012 |
| 23.976, 59.94, 119.88 | 3753.75 / 1501.5 / 750.75: frames of unequal length (stage 2) | 15015 / 6006 / 3003, whole |
| The grid code | Stage 2: every frame-step use (59 sites, 20 files) and every `align_floor; t += step` loop (about 25: `video.rs:1963`, `prefetch.rs:127,181,379`, `render_ahead.rs:312,320`, `render_cache.rs:1557`, `export.rs:335`…) becomes a frame function. `clip_frame_keys` blends by `(m − a)·4096/step`, and reverse playback subtracts one step (`project.rs:4969`). | Unchanged: the step is whole for every rate the list offers |
| The kind of defect it invites | Silent: a loop that drifts by a tick every four frames, a step used as a duration, a cache span off by one | Loud: a literal 90 000 left behind is a 4× error that the first test of its path shows. The scan (D2) finds them beforehand. |
| Literals and ratios | Untouched | 206 product lines with 90 000 in 48 files (964 in tests); `TICK_HZ` in 76 lines; the 15/8 of the sound in about a hundred places |
| Files | Only a file holding a fraction takes a new version | Every time value ×4: a breaking version, read through the import |
| Caches | Untouched | The prerender, the render cache and the media index go cold once (salt, FORMAT, index version) |
| Pictures of existing projects | The same | The same, if seeds read `tick / 4` (D3) |
| Sound of existing projects | The same | The same: ticks → samples is exact both ways (`t·48000/90000 = 4t·48000/360000`) |
| Plugin ABI | Unchanged | The time unit changes: the ABI version rises (the in-tree plugins only; `wasm-plugin-host` is not built) |
| Size | Stage 1: S. Stage 2: L, spread through the engine's hot loops | L, mechanical, in four steps (D2), the first mergeable piecemeal |

**Recommended: b.** The owner allowed breaking changes "if it is simpler". In the long run b is the simpler program: a frame
stays a whole number of ticks for every rate anyone shoots, and no hot loop learns frames of unequal length. Its costs are
one-time, and two of them are paid anyway:

- the file breaks once together with `project-scale` (version 12, D4);
- `determinism-relaxed` no longer asks the pictures to keep their bits, though D3 keeps the grain where it was at no cost.

Option a's stage 1 alone (29.97) is cheaper today. It is the fallback if b cannot be scheduled with `project-scale`, but
then 23.976 either waits or brings stage 2.

## D2. Four steps

1. **One constant.**
   - Every product use of 90 000 and of the 15/8 goes through kt-time: `TICK_HZ`, `ticks_to_samples`, `samples_to_ticks`,
     `secs_f64` helpers.
   - A scanner, t4190, refuses a literal `90000`/`90_000`, a `/ 90000.0` or a bare 15/8 outside `kt-time` in product code.
   - Tests use the helpers too, or name the constant.
   - No behaviour changes, so this merges in pieces while other branches run, and conflicts stay small.
2. **The flip.**
   - `TICK_HZ = 360_000`; `AUDIO_BURST_TICKS = 7680`; tick↔sample = 2/15.
   - An audio frame count is exact both ways for multiples of 2, not 8.
   - The seeds of D3.
   - The render cache's FORMAT, the media index's version and the moment-key salt rise.
   - One commit, after step 1's scan is green.
3. **The fraction.**
   - `Rate { num, den }` moves into kt-time (kt-ffmpeg's becomes a re-export).
   - `FpsGrid::new(Rate)` asserts `TICK_HZ · den % num == 0`.
   - `ProjectSettings.fps` and the reel's `fps` become `Rate`, and `validate` names a rate whose frame is not whole.
   - The lists offer 23.976, 24, 25, 29.97, 30, 48, 50, 59.94, 60, 119.88 and 120, and the custom field takes `30000/1001` or
     `29.97`, mapping 23.976, 29.97, 59.94 and 119.88 to their exact fractions.
   - The first clip sets any rate whose frame is whole: `first_clip_fps_kept` remains for the others.
   - The export's `video_frames_in`, segments, `gop_frames` and the manifest take `Rate`.
   - OTIO's `grid_fps` keeps the fraction.
4. **The file.** Version 12 with `project-scale` (D4).

## D3. The grain keeps its look

`noise_seed` and every seed taken from a tick read `tick.div_euclid(4)`, the time at the former grain. This is
`kt_time::grain_tick(t)`, the only door.

- An existing project's ticks are ×4, so each seed is the former one bit for bit, and the wrap period of the `u32` stays
  13.2 h (at 360 kHz a raw `u32` would wrap every 3.3 h).
- A 23.976 frame at `n · 15015` has a grain tick of `floor(n · 3753.75)`. Neighbouring frames are distinct (the step exceeds
  1), so the grain stays per frame.
- VHS Tape's `t = burst / 90000.0` becomes `burst / TICK_HZ`, the same seconds.
- Synthetic test sources that colour by tick take the grain tick too.

## D4. The file and its import

- **Version 12 is `project-scale`'s record stream.** Time values in it are 360 kHz ticks, and `settings.fps` is `[num, den]`.
- **One import for a person.** A person meets one breaking version, not two: both changes are released together (`project-scale`
  D7). The one that merges first writes 12; the other completes it before a release.
- **The import of ≤ 11** (the moved JSON reader) deserialises `Tick` under a scale context of ×4 (a serde seed used only in
  the import door) and maps `fps: u32` to `Rate { fps, 1 }`.
- **Parameters whose unit is ticks.** Plugin parameters are `f64` values with a unit in the passport. Every passport row whose
  unit is a tick count (if any; task 4.2 walks the registry) is scaled ×4 by the same import; a seconds or frames row is not
  touched.
- **Recovery and autosave files** of version ≤ 11 open through the same import (`project-scale` D6).
- **OTIO** writes `RationalTime` at rate `TICK_HZ` (any reader converts) and `KtSettings.fps` as a fraction. An older `.otio`
  of ours (rate 90 000, `fps: u32`) imports as any foreign rate does.

## D5. Timecode

- **29.97 and 59.94** count drop-frame by default: frames 0 and 1 (0–3 at 59.94) are skipped at each minute not divisible by
  10, and the separator before the frames is `;`. A project setting chooses non-drop. This follows Vegas and Premiere: their
  default for 29.97 is drop-frame.
- **23.976 and 119.88** count at 24 and 120, non-drop (no drop-frame standard exists).
- **Shared code.** Display (`format_timecode`), parsing (`parse_timecode`), the generators' timecode (`generators-test`) and
  the title text's `count_fps` (`genmedia.rs`) use one kt-time function.
- **Pinned values.** `01:00:00;00` is frame 107 892 at 29.97 DF.

## D6. Class walk: "a rate taken as a whole number" and "a time in another unit"

| Place | Today | After |
|---|---|---|
| `FpsGrid`, `frame_step`, the step loops | Whole step, `u32` rate | Whole step for every offered `Rate` (unchanged code) |
| `ProjectSettings.fps`, reel `fps`, templates (`user_store.rs:631,819`) | `u32` | `Rate` |
| Settings, welcome, render dialog lists, `parse_fps` | Divisors of 90 000 | The list of D2 step 3 |
| First clip | Keeps the rate only if whole | Sets any whole-frame rate |
| Export: `video_frames_in`, `Rate::whole`, segments, `gop_frames`, the render cache's manifest | `u32` | `Rate` |
| Timecode: display, parsing, generators, titles | `90000 / fps` | One function, drop-frame (D5) |
| OTIO: `RationalTime`, `grid_fps`, `KtSettings` | 90 000, rounded to 30 | `TICK_HZ`, the fraction |
| Seeds from ticks: `noise_seed`, VHS `t`, the noise generator, synthetic sources | Raw tick | `grain_tick` (D3) |
| Persisted ticks: the project file, recovery | 90 kHz | 360 kHz in version 12; the import scales |
| The media index (`t_ticks`, sync offset, reel previews), the old SQLite sidecar | 90 kHz | Index version raised; regenerated on use. The old sidecar is read through its importer, ×4. |
| Disk render cache, prerender (`moment_key`) | Ticks in keys | FORMAT and salt raised: cold once |
| In-memory caches (`video.rs:808` pts idx, `kt-cache` span) | Ticks | Ticks (nothing persisted) |
| Audio: bursts, the warp, the kept mix | 1920 ticks, 15/8 | 7680 ticks, 2/15; sample positions identical |
| `Tick::from_ms`, `from_secs_f64` | Round at 90 kHz | Round at 360 kHz (finer, never coarser) |
| Plugin API: `burst_index`, `TapCtx` time | 90 kHz ticks | 360 kHz; `kt_plugin_api` re-exports `TICK_HZ`; the ABI version rises |

## D7. With the other changes

- **`project-scale`:** one version 12 (D4).
- **`determinism-relaxed`:** independent. The flip keeps audio bytes (an exact ratio) and the grain (D3); the stored video
  references hold.
- **`timecode-is-text`, `title-word-effects`:** they read `count_fps`, which becomes D5's function.
- **Every running executor:** step 1 touches many files lightly. It is scheduled in pieces, by crate, each after the
  crate's running branch merges (the build queue says which).

## Rejected

- **Option a's stage 2 (frames of unequal length).** It spreads a subtle rule through every hot loop forever, to avoid a
  one-time mechanical change the owner has allowed.
- **A tick of 720 000 or more.** 360 000 is the least that makes the whole 1001 family whole (F-SPD-005's table), and 48 kHz
  stays a ratio of small numbers.
- **f64 or rational time.** Rejected in `time-model` for good: error accumulates, and the format holds integers.
- **Option c (slowing a 24 project to 23.976 at render).** The owner chose (a), a real fractional rate.
- **Seeds from the raw new tick.** That would change the look of every project with grain, and shorten the seed's wrap to
  3.3 h, at no gain.
