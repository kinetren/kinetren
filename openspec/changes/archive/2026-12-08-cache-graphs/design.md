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
| Disk frames tier | on, off, which encoder, stores/restores | one text line in Diagnostics | **this change** (D2, D3) |
| Disk mix tier | written, restored | nowhere | **this change** (D2) |
| Copies (proxies) | sizes, reads | Diagnostics text | fine; the graph adds their bytes |
| Media index (thumbs, peaks) | built, missing | the bin card and the strips show them | fine |
| Memory cache | hits, misses, evictions | three graphs | fine |
| cached-final-render | not built | the render window says nothing, correctly | the build queue's |
| Material analysis waiting for play | paused by the scheduler | not said (H28) | program-loudness-levels D5 |

## Decisions

### D1. What is stored (the owner's question)

- Frames: H.264, every frame a key frame, no B-frames, quality 16, MKV, at the PREVIEW's size, through a hardware encoder (and, by disk-cache-during-play, the processor's where none opens). Measured
  at about 95 KB per frame at 360p (render-cache-codec).
- Mix: raw interleaved f32, 512 KiB per 1.37 s block.
- No raw frames. So an encode graph is meaningful, and it is missing.

### D2. The Disk cache graph

**The fourth graph** in Diagnostics, sampled every 0.5 s by `sample_perf` like the others, while the panel is open:

| Series | Source |
|---|---|
| F-hit | frames restored from disk per second (`RenderCache.restores` delta) |
| F-miss | moments the tier should hold — kept by the display, or measured heavy at the preview's size — asked and not found, once per moment and state (spec-engine's F1: every frame and every moment ahead is asked each lap, and a light one never was the tier's) |
| V-enc | ms per frame of the prerender's encode AND write: a timer around `push`, plus the commit (the encoder's `finish`, the segment's file, the lowered writer waiting under load) spread over the segment's frames (new; spec-engine's N1: named so, not "encode" alone) |
| M-hit | mix bursts restored per second (`mix_disk.restored`) |
| M-miss | blocks the planner wanted and the disk does not hold, once per context and block until the store forgets (new, at the reads) |
| Read / Write | MB/s read from and written to the folder (new byte counters in the frames reader and `mix_disk`; writes from `wrote`) |

The five counts are the graph's series; Read and Write are the graph's LINE ("read 1.2 MB/s, written 3.4 MB/s"): seven
pinned legends do not fit a graph at its floor (`graphs.rs` holds five, the v1 bound), and the live `diagnostics` screenshot showed
three of them drawn over each other.

The counts (/s) and V-enc (ms a frame) share the graph's one auto axis; the title names both units. A long encode would
flatten the counts under it (spec-features' A2, 1.2 review): if that shows on a real machine, V-enc moves to the line as
Read and Write did. Not done ahead of that.

**Its text:**
- occupancy per tenant against the cap (`known_sizes`);
- drops since open (`counts`);
- the frames tier's state (D3).

**At rest:** the series are flat zeros, and the graph repaints only while the panel is open, as today's graphs do (invariant 12).

### D3. The tier's state where the person looks

- **The Persistent cache control** (beside the preview quality) carries a short state after its label:
  - "kept 340 MB";
  - "writing" (while the writer has moments to write: during play too, disk-cache-during-play);
  - "kept N MB" is the folder's count when the state was last remade (a write, a restore, a change of writing or of
    the encoder): a shared folder's cycle dropping this project's frames for another, or a lower cap, shows on the next
    of those, not at once. The folder keeps no generation of its sizes to key it by (spec-engine's M1 on 2.x); Delete
    reopens the store, which remakes it.
  - nothing when the switch is Off or the tier is not running: the switch's own value says Off, and a state "Off" beside "Auto" would contradict it (spec-features' B1 on 2.x, checklist 33);
  - the encoder in its hover, "processor encoder" said in the control where no hardware one opens (the owner's I2: the
    preview is always encoded).
  - The control obeys the window form rules: it is not lengthened past its row. The owner's z4 complained of an over-long control
    here, so the state shortens to an icon plus the hover when the row is narrow.
- **The rendered-run bar.** It draws moments kept on disk in a darker band of the same colour as moments kept in memory. Both play
  without work (invariant 4), but the person can see what survives a restart.
- **The guide** (`getting-started.md`) gains three sentences:
  - what the disk tier keeps (the moments worth keeping, at the preview's size, written while playing and at rest);
  - that an export does not fill it;
  - that reusing earlier renders is not built yet.

### D4. No hardware encoder: answered — the processor encodes, always

- Asked as Q92 on 2026-12-06 with three options (stay off; a software encoder at rest; the same behind a setting).
- **The owner (kkt-26.12.06 line 7, I2):** "encode the preview always. and what does at rest have to do with it? … we do caching even NOT AT
  REST! that is the very point!!! otherwise in the region loop it will never build the cache at all until the user stops".
- So none of the three: the tier writes while playing as well as at rest, and a machine with no hardware encoder writes with the
  processor's. That is the change `disk-cache-during-play` (D1, D2). This change only says it: the control names the processor
  encoder, and V-enc graphs its cost.

### D5. The folder name

- `results/` reads as "the results of renders" (he looked there after rendering regions).
- The tier moves to `preview/` in the same step as cache-blob-store's migration, which drops `results/` and rebuilds it anyway.
  Stage 2 of that change puts the segments in blobs and the name goes away.
- Until then the name stays, because renaming it alone costs a rebuild of the tier for nothing.

## Rejected

- **A graph per tenant.** Six graphs for one subject. One graph with five series, plus the text, is enough to answer "is it
  working".
- **Counting the prerender's compose time as V-enc.** `SegmentBuild.cost` is the device compose time. The owner asked for the encode.

## Tests (reserved t4520–t4525)

- **t4520.** The counters:
  - a prerender of five heavy moments with a test encoder adds stores, V-enc time and written bytes;
  - a restore adds hits and read bytes;
  - a lookup of an absent moment adds a miss;
  - the mix's restore and miss counters move the same way.
- **t4521.** The Disk cache graph appears in Diagnostics with its five series and its text; with the panel closed nothing samples
  (layout harness).
- **t4522.** The Persistent cache control shows its states, from the processor encoder writing during a play, the fake driver's, off, and a kept
  store. A narrow row shows the icon and the hover.
- **t4523.** The rendered-run bar draws a disk-kept moment in the darker band, and a memory-kept one in the plain band.
- **t4524.** Spare (the folder rename lands with cache-blob-store t4516).
- **t4525.** Spare.
