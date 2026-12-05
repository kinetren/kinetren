# Design: cache-graphs

## Context

- The disk tiers came in three changes: render-cache-disk (2026-11-18), render-cache-codec, durable-history-and-mix (D11).
- Their counters were written for tests and the trace, not for the person:
  - `RenderCache.stores` and `restores`, and the trace's `Ev::RenderCache` STORE/RESTORE/STOPPED records;
  - `mix_disk` `written` and `restored`;
  - the folder's per-tenant hits, misses and drops.
- The Diagnostics panel (`PerfState::new`, `app.rs:10962`) draws three graphs, all of the memory cache.

## The class

**The mechanism: a subsystem whose state is known only to the trace and the tests, so a person looking at the program sees nothing
and concludes it does nothing.** Places walked:

| Place | State known to the program | Said to the person? | Verdict |
|---|---|---|---|
| Disk frames tier | on, off, no encoder, waiting for rest, stores/restores | one text line in Diagnostics | **this change** (D2, D3) |
| Disk mix tier | written, restored | nowhere | **this change** (D2) |
| Copies (proxies) | sizes, reads | Diagnostics text | fine; the graph adds their bytes |
| Media index (thumbs, peaks) | built, missing | the bin card and the strips show them | fine |
| Memory cache | hits, misses, evictions | three graphs | fine |
| cached-final-render | not built | the render window says nothing, correctly | the build queue's |
| Material analysis waiting for play | paused by the scheduler | not said (H28) | program-loudness-levels D5 |

## Decisions

### D1. What is stored (the owner's question)

- Frames: H.264, every frame a key frame, no B-frames, quality 16, MKV, at the PREVIEW's size, through a hardware encoder. Measured
  at about 95 KB per frame at 360p (render-cache-codec).
- Mix: raw interleaved f32, 512 KiB per 1.37 s block.
- No raw frames. So an encode graph is meaningful, and it is missing.

### D2. The Disk cache graph

**The fourth graph** in Diagnostics, sampled every 0.5 s by `sample_perf` like the others, while the panel is open:

| Series | Source |
|---|---|
| F-hit | frames restored from disk per second (`RenderCache.restores` delta) |
| F-miss | moments asked of the disk tier and not found (new counter at `may_hold`/`get`) |
| V-enc | ms per frame of the prerender's encode: a timer around `push`, plus `finish` spread over the segment's frames (new) |
| M-hit | mix bursts restored per second (`mix_disk.restored`) |
| M-miss | blocks asked and not on disk (new, at `plan`) |
| Read / Write | MB/s read from and written to the folder (new byte counters in the frames reader and `mix_disk`; writes from `wrote`) |

**Its text:**
- occupancy per tenant against the cap (`known_sizes`);
- drops since open (`counts`);
- the frames tier's state (D3).

**At rest:** the series are flat zeros, and the graph repaints only while the panel is open, as today's graphs do (invariant 12).

### D3. The tier's state where the person looks

- **The Persistent cache control** (beside the preview quality) carries a short state after its label:
  - "kept 340 MB";
  - "waiting for a rest";
  - "off";
  - "not available — no hardware encoder". Its hover gives the reason line `RENDER_CACHE_OFF` has today.
  - The control obeys the window form rules: it is not lengthened past its row. The owner's з4 complained of an over-long control
    here, so the state shortens to an icon plus the hover when the row is narrow.
- **The rendered-run bar.** It draws moments kept on disk in a darker band of the same colour as moments kept in memory. Both play
  without work (invariant 4), but the person can see what survives a restart.
- **The guide** (`getting-started.md`) gains three sentences:
  - what the disk tier keeps (heavy moments, at the preview's size, at rest);
  - that an export does not fill it;
  - that reusing earlier renders is not built yet.

### D4. A question for the owner: no hardware encoder

- On a machine with no VAAPI/NVENC/QSV/AMF encoder the tier never writes. That is his machine, if Diagnostics shows the
  "no encoder" line.
- The choice:
  - **a)** leave it: no disk frames there, and say so (D3);
  - **b)** offer a software intra encoder (x264 ultrafast, all-intra) at rest on a lowered leaf thread (deadline-thread-priority).
    It costs processor time at rest, which the owner's rest rule normally forbids, but only while the person asked for the cache
    and is idle.
- **Until he answers: a).** The control says "not available — no hardware encoder". The question is Q92 in `docs/owner-checks.md`
  and `docs/owner-questions.md`, with what each option means (and a third: b behind a setting, off by default).

### D5. The folder name

- `results/` reads as "the results of renders" (he looked there after rendering regions).
- The tier moves to `preview/` in the same step as cache-blob-store's migration, which drops `results/` and rebuilds it anyway.
  Stage 2 of that change puts the segments in blobs and the name goes away.
- Until then the name stays, because renaming it alone costs a rebuild of the tier for nothing.

## Rejected

- **A graph per tenant.** Six graphs for one subject. One graph with six series, plus the text, is enough to answer "is it
  working".
- **Counting the prerender's compose time as V-enc.** `SegmentBuild.cost` is the device compose time. The owner asked for the encode.

## Tests (reserved t4520–t4525)

- **t4520.** The counters:
  - a prerender of five heavy moments with a test encoder adds stores, V-enc time and written bytes;
  - a restore adds hits and read bytes;
  - a lookup of an absent moment adds a miss;
  - the mix's restore and miss counters move the same way.
- **t4521.** The Disk cache graph appears in Diagnostics with its six series and its text; with the panel closed nothing samples
  (layout harness).
- **t4522.** The Persistent cache control shows each of the four states, from a forced "no encoder" probe, a play, a rest and a kept
  store. A narrow row shows the icon and the hover.
- **t4523.** The rendered-run bar draws a disk-kept moment in the darker band, and a memory-kept one in the plain band.
- **t4524.** Spare (the folder rename lands with cache-blob-store t4516).
- **t4525.** Spare.
