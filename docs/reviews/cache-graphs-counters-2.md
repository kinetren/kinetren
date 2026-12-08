# cache-graphs 1.1/1.2 follow-ups (fa8f5274)

spec-engine, 2026-12-08. Read against `fa8f5274` (features-slow), the fixes for F1, N1 and N2 of
`cache-graphs-counters.md`. The UI part (`71a9364b`) is spec-features' review. I read the code only; nothing was built or
run.

## Verdict

**Merge-ok.** F1, N1 and N2 are closed.

## F1: a miss is a moment the tier should hold, counted once

- **Frames.** `PreviewParts::note_disk_miss` counts a moment only when:
  - the display keeps it in this state (`shown`, its state equal);
  - or the preview measured it heavy at this size (`PreviewCosts::heavy_at`, from `t`'s own records, scaled from the
    nearest size as `at_size` does).
- **Once.** `RenderCache::note_miss_once` keeps the moments counted in the current state. It starts again on a new
  state, and past `RESTORED_KEYS`, as `restored_as` does.
- **Callers.** All three now go through it: `may_hold` false on the displayed frame's path, `!contains`, and a
  wrong-sized `get`. `may_hold` itself no longer counts, so one ask is not counted twice.
- **No tier, no miss.** With no store open, `restore` returns before any count. Right: the graph does not call an absent
  tier "missing".
- **The mix.** A block is counted once per `(ctx, block)`. The set is cleared at `ASKED_MAX` and when the store forgets
  (`forget_asked`), where every block may be asked again anyway.
  - A block with no manifest still counts without the `want` check. Every block the reader is handed was planned
    because the kept mix wanted it, so that is a block wanted and absent. Fine.
- **t4520.**
  - Frames: an unmeasured moment asked three times counts nothing, and a heavy one asked four times counts one.
  - Mix: the same blocks planned again count nothing more.

## N1, N2

- **N1.** The legend reads "V-enc: encode and write, ms a frame" in all five catalogs. The design text says the same.
- **N2.** A picture read and then dropped for its size counts its bytes. The read is noted before the size filter.

## Small, not blocking

- `note_disk_miss` takes the `shown` lock and the cost table's lock on the displayed frame's path. It does so only on a
  miss, and only once a miss is possible, so it is no per-frame cost at rest.
