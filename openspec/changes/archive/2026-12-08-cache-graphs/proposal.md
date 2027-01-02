# Proposal: cache-graphs

> DESIGN (spec-engine, 2026-12-05, orch `bca9f4ce`). The owner's z3 (kkt-26.12.05 H9, H13). Tests reserved: t4520–t4525.

## Why

The owner (z3):

> "if we have a project cache - then where is v-enc in the diagnostics graphs? or are we storing raw frames? and anyway there are no graphs for the
> new caches, probably we should make them in them/it"
> "I do not quite understand how results cache works … in the results cache folder there is v3/<hash>/frames and it is empty, I rendered a couple more
> regions and even the subfolders have not been created yet and in the ui I found no traces of render cache anywhere at all."

What the code does:

**`results/v3/<device hash>/frames` is the PREVIEW's disk tier** (render-cache-disk, render-cache-codec). It is not a cache of
renders.
- Its one writer is the player's `render-cache` thread. Other conditions apply:
  - it writes only at rest, after 1.5 s with no input (the owner's I2 of 2026-12-06 overturns this: `disk-cache-during-play`);
  - it writes only moments measured heavier than half a frame period;
  - it writes only through a hardware H.264 encoder (all-intra, quality 16, at the preview size).
- With no hardware encoder the probe fails and nothing is written. The folder exists and stays empty: exactly his finding.
- An export never writes or reads it (render-cache-disk D5; found-defects 773 open).
- Reusing an earlier render is `cached-final-render`, whose sections 1.2–5.1 are not built.

**Raw frames are not stored.** Frames are H.264, and the mix tier is raw f32.

**Diagnostics graphs cover only the memory cache** (FPS, V-fps, A-hit, V-hit; the FFmpeg activity; evict, miss, no-read).
- The disk tier shows one text line, and its "off: no encoder" reason appears only there.
- No counter times the encode, counts a disk miss, or counts bytes read.
- The mix tier's counters reach no window.

## What Changes

- **A "Disk cache" graph in Diagnostics**, with these series:
  - frames restored and missed per second;
  - **V-enc** (the prerender's encode time per frame);
  - mix restored and missed per second;
  - MB/s read and written.
  - Its text gives occupancy per tenant against the cap, and drops.
  - The counters it needs are added: encode timer, disk misses, bytes read.
- **The tier's state is said where the person looks.**
  - **The Persistent cache control.** It names its state: what it keeps; writing; off; and which encoder writes (the processor's
    where no hardware one opens).
  - **The timeline's rendered bar.** It tells moments kept on disk from moments kept in memory.
  - **The guide.** It says what the tier is and that an export does not fill it.
- **The folder name `results/` stops misleading.** The tier moves to `preview/` with cache-blob-store's migration: that drops and
  rebuilds it in any case.
- No hardware encoder (design D4): answered by the owner on 2026-12-06 (I2), the processor encodes, during play too.

## Capabilities

- `telemetry`: the Disk cache graph and its counters.
- `media-index`: the tier's state in the interface, and the folder name.

## Impact

- kt-engine (`render_cache.rs`: encode timer, misses, bytes; `mix_disk.rs`: misses and bytes exposed).
- kt-media (`cache_folder.rs` counts reach the panel).
- kt-app (the graph in `PerfState`, the control's state, the bar's band).
- `docs/guide/getting-started.md`.
- Invariant 12: the graph samples only while Diagnostics is open, as the others do.
