# Design: durable-history-and-mix

> Revision 2026-11-24: the owner's D6 ("Только финальные кадры", kkt-26.11.22 line 9) withdrew the history tier
> (former D3, D4, D9 and the LZ4 codec). What stands: the restart line (D1), the mix tier (D2, D5, D6), the class
> walk (D7), the stages (D8), the tree facts (D10). The withdrawn part is recorded in "Withdrawn".

## Context

- render-cache-disk (video-plan design, "Slow moments are prerendered to disk at rest"): the final composites of
  slow moments on disk under a durable key, written at rest by the player (1.5 s with no input, never while
  playing or under an export's vote); `project-cache-folder` moves them beside the project as
  `results/v<FORMAT>/<device class>/frames/`. The export never reads them.
- The kept mix (`mix.rs`, cached-range-plays, kept-mix-settle, loop-keeps-its-lap): units of one burst
  keyed by `(MixCtx, burst index)` holding `[lo, hi)`, the `scene_hash` and the samples; owned by the
  audio render thread alone, no lock (invariant 2); the scene hash = `scene_base` + the fingerprints of
  the events heard (model text via `hash_debug`, source address, gain, the nest's content) — no file identity
  and no build. Exports never read it.
- The stream memo (Datamosh's history) stays a per-process memo (the owner's D6): a moment with a final frame
  on disk needs no history, any other walks from its cut.

## Goals / Non-Goals

Goals: after a restart, the mix already computed by an earlier run on this machine comes back from disk; nothing
restored can be stale; no byte changes; the render thread never waits on a disk; the trace shows what a restart
cost.

Non-goals: storing the stream history (D6); carrying the mix across devices or decoder majors; the export
reading the mix.

## D1. What a restart costs (the trace)

The trace gains a `Restart` summary over the first minute after a project opens:
- the history positions walked from their cut (`kt_plugin_api::stream::walked` already counts them per walk),
  with their device time — the price of D6, shown so the owner sees it on his projects;
- the covered audio bursts rendered live again, and the bursts the mix tier restored.

`kt-cli trace summary` prints "after the start: N history positions walked (M ms of device), K covered audio
bursts rendered again, R restored".

## D2. One tenant of the project's cache folder

The mix runs are `mix/v<FORMAT>/` in the project's cache folder (`project-cache-folder`, kkt-26.11.20 line 19).
They share its rules:
- the entry header and the atomic write (`project-cache-folder` D1);
- an entry of another salt is a miss, removed when met (no sweep at open);
- the folder's cycle (`project-cache-folder` D3, the owner's B2): one order by value per byte across the final
  frames, the copies and the mix runs, never what this process used in the last minute; a notice once per
  session.

## D5. The kept mix on disk

(Revised 2026-11-25 against orch `fc60a5d9`.)

- **Key**: `(MixCtx, burst index, durable scene)`, durable scene = `mix(scene_hash, salt)`. The salt has three parts:
  1. the decoder's major (the decoders' float output may move between majors);
  2. **what makes the sound**: `AUDIO_PATH_VERSION`, the hash of the files named in a new `kt-engine/audio-path.txt` (built by the same `build.rs` as `composite-path.txt`: `audio.rs`,
     `fxstore.rs`, `mix.rs`' render path, kt-fx `audio/`, the resampler, `kt-media`'s audio decode, `kt_plugin_api::{math, dsp}`), and `kernel_version` of every audio plugin the project's chains name.
     `Made` knows picture kernels only;
  3. the identities of the sounds heard in the burst's widened range. **The sound's identity is the ORIGINAL file's**: `persistent-cache` swaps a source's picture for its copy's, and the
     cache then names the source by the copy (`CopySource::identity`) while its sound goes on being the original's. So `MediaSource::sound_identity()` (default: `identity()`; `CopySource`: the original's),
     kept per media by `MediaParts` at the raise, and NOT `BurstCache::ident`: with that the kept mix of a heavy clip would be a miss whenever its copy came or went. A media without one is
     never written.
- **Form**: runs of consecutive bursts of one context, raw interleaved f32, a manifest per run (the context, the
  first burst, each burst's durable scene). Only WHOLE bursts (`lo = 0, hi = UNIT`). Raw: 23 MB a minute, and a read is a copy. `Tenant::Mix` of the cache folder exists and has its place in the one
  order (`by_value`); the entry's value is its render time, measured as the chunk was rendered.
- **No thread of a picture or of the sound calls the disk** (gpu-waits-named, found-defects 835: work for a picture called the disk while it held what the next frame needed). Reads and writes run
  on a lane of their own, `Lane::open("mix-disk", Class::Background)`, one job a run.
- **Writing**: the render thread publishes, through `MixCoverage`, an immutable snapshot of the whole units not yet written (an `Arc` of the samples it keeps: no copy on the render thread). A whole unit is never
  written to again (first recordings stay), so the shared `Arc` is never cloned for writing and the warm render allocates nothing (t2684). The `render-cache` thread posts the writes: a step at the top of its loop, after its
  play/export check and BEFORE it asks whether an encoder opens (a machine with no hardware encoder keeps its mix too), under the same quiet. What is in hand when the process ends is left
  (`kt_time::shutdown::ending`, as the open segment, row 972); a file without its manifest goes at the next open.
- **Restoring**: the prefetch thread (beside its `mix.budget.ask`) asks the lane for the runs whose scenes match, ahead of the playhead and of the loop region, at most one run in hand; the lane's job sends the
  units over a bounded lock-free ring (`rtrb`); the render thread drains it at the top of a pass into its store as first recordings (a burst already held is not overwritten). Invariant 2 holds: the store
  is touched by the render thread alone, and it never reads a file. Invariant 6: the callback is not involved. A disk that stands stands the lane: the sound is rendered live as today.
- **The program stage** (loudness-norms) is after the store: its gain is in neither the scene nor the salt, so a stored run plays through any stage.
- **Settle**: a restored burst behaves as a kept one: leaving it, the effects are brought back to the continuous
  play (kept-mix-settle).
- **Exports never read it**: the audio export stays a live render, byte for byte (invariant 11).

## D6. Coverage bars (invariant 4)

The bars' kept-mix band adds the bursts of restorable runs for the current scene, by the composites' scan at
rest; a burst shown bright is handed out with no decode and no effect run once loaded. Video is unchanged: a
moment is covered when its final frame is kept or on disk.

## D7. Class walk: every per-process result that a restart recomputes

| Result | Survives a restart after this change | Note |
|---|---|---|
| Final composites of slow moments | yes (render-cache-disk, `project-cache-folder`) | unchanged |
| Final composites of light moments | no | cheap to compose by definition |
| Stream memo: checkpoints, broken pictures | **no** (the owner's D6) | recomputed from the cut; a moment on disk needs none |
| Stream memo: live device tier, front memo | no | per process |
| Kept final mix | yes (D5) | preview only |
| FX state of audio effects | no | state, not a result; settle covers it |
| Decoded frames (burst cache) | no | the sources are on disk already |
| Peak pyramid, thumbnails, reel strips, packet index | yes (the media index) | unchanged |
| Pass-time measurements, compiled pipelines | yes (shader cache) | unchanged |

## D8. Stages

1. D1: the restart line and the mix tier's records in the trace. t3336, t3337.
2. D2 + D5 + D6: the mix runs, the handoff, the bars. t3346–t3352.

## D10. What the tree has today (checked at orch `fc60a5d9`; names decide, not lines)

- `mix.rs` `Unit.data` is `Box<[f32]>` with `[lo, hi)`: it becomes `Arc<[f32]>`; `MixStore::write` fills a partial unit in place, so the snapshot takes whole units only (D5).
- `player.rs`: `RenderCtx` has no channel in; `audio_render_loop` drains the new ring at the top of a pass; `prefetch_loop` asks `mix.budget.ask(mix_want(region))`, where the lane is asked too.
- `render_cache.rs` `run_prerender`: the play/export check, then `display_exec`, the store, the build, the scan, `full || unavailable` → parks. The mix step goes before `display_exec`. `RenderCache` already has two lanes
  (`render-cache-restore`, `render-cache-close`) as the model of a disk call off a frame's path.
- `scene_hash` (`audio.rs`) walks the widened range's active clips: `sound_key(range)` beside it walks the same for the identities. A reel's inner sources count: the nest's clips recursively (its `content` is in `fp`, its files are not).
- `kt_time::trace::render_cache` holds the record kinds; `trace cache` and `trace summary` are in `kt-cli/src/trace_query.rs`.

## Withdrawn (the owner's D6, kkt-26.11.22 line 9)

The previous revision stored the stream history: an `EntryCodec` on `StreamKernel`, the memo's backing behind
`put_entry`/`holds`/`get`, a thread-local scope carrying the stage's salt, Datamosh's codec of `Planes`, LZ4
(`lz4_flex`) in kt-engine, a readback of device-held checkpoints at rest (t4105), the `history/` kind of the
persistent cache. The cache audit (`docs/cache-audit.md`, cut 5) asked him whether to keep the disk history or
keep only the final frames and recompute the history from the cut on a miss; he answered "Только финальные
кадры". What it costs is the walk from the cut after a restart, for a moment not held final; D1's line shows it.

## Risks

- A restored run slower to read than the live render it replaces (a spinning disk): the trace shows restore time
  against render time per run, and `KT_RENDER_CACHE=off` turns it off.

## D11. What the implementation decided (2026-11-30, branch `durable-mix`)

- **Blocks, not runs.** A file is a grid-aligned block of 64 bursts of one context: `<block>.blk` the samples (a
  whole burst per slot), `<block>.man` the durable scene per slot (0 — empty), written last; one entry of the folder
  by their common stem. A restore reads the manifest, then the samples only when a slot matches. A write merges
  into the block it lands in.
- **Two lanes.** Writes go on `mix-disk` (class background, at rest anyway); reads on `mix-restore`, class NEAR:
  a background lane waits out playback, and the restore is the look-ahead of a play.
- **A reel's salt is all its sources**: `sound_salt` takes every medium and audio plugin of a nested reel, not the
  ones heard in the burst (the reel's own time would have to be mapped); a superset only makes more misses.
- **A retuned generator loses its sound identity** for the rest of the process (its sound moved with values its
  raise did not name): its bursts are not written until it is raised again.
- **The bars show what is restored**: the planner reads 8 s ahead of the playhead and the loop region as soon as the
  prefetch passes, at rest too (the folder's opening is in the pass state), so the kept band is the store's runs; runs
  elsewhere on disk show once the playhead nears them. No separate "restorable" layer.
- **The restart line (section 1)** came after the tier, on `restart-line`: `trace summary`'s "after the start" over the
  run's first minute — the positions the prefetch's advances walked and their wall time (the device's share is inside it;
  a per-walk device time is not recorded), the live mix chunks in bursts, the `MIX_RESTORE` bursts; `trace cache` names
  the kept mix's bursts written and restored with their bytes (t3336, t3337).

### D11, after spec-engine's review (e7837754)

- **B1** A sounding generator's key carries its kind's plugin version (`MediaParts::sound_key`), and the host's
  generator helpers (`kt-plugin-api/src/generator.rs`) are in `audio-path.txt`: a tone's code update is a miss (t3347b).
- **B2** The loader WAITS for room in the ring (it wakes the render thread and polls every 4 ms, stopping on
  cancellation or the process's end); nothing read is thrown away (t3350).
- **B3** The bursts handed for writing are bounded by the store's base in bursts (64 MB, 2.9 minutes): the samples
  are the store's own `Arc`s, so the bound holds no copy while the store keeps them; past it the oldest go. A play
  longer than that between two rests keeps its last 2.9 minutes on disk.
- **B4** `audio-path.txt` names the external crates that make samples (`crate:rubato`, `crate:realfft`,
  `crate:rustfft`): their `Cargo.lock` entries are hashed. rustfft picks its SIMD path at run time; a folder carried to
  a machine with another path restores the first machine's render — another rounding of the same sound, which the
  owner's relaxed determinism (G17, kkt-26.11.30) accepts; the salt does not name the CPU.
- **M1** A nested reel's salt is computed once per pass of the writer or the planner (`sound_salt`'s `reels` memo), not per burst.
- **M2** A mix entry is written with no render cost (`cost_us` 0): in the folder's one order by value it goes before
  the frames and the copies. Known, left: the render time is not carried in a `Whole`.
- **L1** A read checks the manifest again after the samples: a block rewritten between them is skipped. **L2** The
  manifest's removal is told to the folder (`gone`). **L3** The asked set starts again past 4096 blocks.
- **L4** A restored burst goes through the same admission as a kept one (`drop_one(Some(key))`): a lap burst past the
  kept prefix is not admitted. **L5** The decoder is named by its major only, as the frames' salt. **L6** The drain
  inserts into the store's maps (as a kept burst does): "allocates nothing" is not claimed for it.
- **The idle check** ran as the live `idle` and `edit_drag` on the heavy project: every rest check ran nothing, with
  the tier writing during `edit_drag`.

### D11, after spec-engine's second reading (747ee7e2)

- **R1** The block's manifest is never removed: `.man` and `.blk` are one entry of the folder, and the removal told
  to it took the samples' bytes out of its count. A rewrite writes the manifest with the changing slots emptied,
  then the samples, then the full manifest — a torn write still names none of what was being replaced. Found with it:
  the write's `folder.wrote(rel, 0, cost)` set the entry's bytes to nothing (it takes the bytes the file holds); it is
  gone until a render cost is carried (M2). t3346b: after rewrites of one block the bytes the folder counts for the mix
  are the bytes on disk (red on 747ee7e2).
- **R2** `build.rs` and t4145 hash every `Cargo.lock` entry of a named crate (two versions of one crate both make samples).
