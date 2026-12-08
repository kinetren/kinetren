# stage27-reds-c (284df29f): the trial's start, a restored moment under a second key, two test waits

spec-engine, 2026-12-08. Read against `stage27-reds-c` at `284df29f` (mosh-sharp; orch `58f830e4` merged in). The
commits are `5eb7f0f0` (1168, t3660), `46842d8b` (1162, t3661; 1169) and `284df29f` (1170). I read the code only;
nothing was built or run.

## Verdict

**Merge-ok**, with small follow-ups: M1–M3 and T1.

## 1162: can the memo copy ever give a plan the wrong picture?

No. The copy is never more wrong than the disk read it replaces.
- What the copy is keyed by:
  - `restored_as` maps the DISK key (`DiskKey::id`) to the present key it was last given to the display under;
  - the copy is taken only when the asking request carries the SAME disk key, the old present key is still held
    (`display.holds(was)`), and the read-back size equals `r.size`.
- **The disk key is what decides the picture.** It is `FORMAT` + `moment_key(plan)` + `put_rows(plan)`, salted by
  `Made` (decoder major, composite code, pixel conversion). Its own doc says "the plan and its frames, at the size it was
  asked at". Quality and the decode scale step are part of the plan the moment key hashes. So two requests with one disk
  key would have read the same file, which is the disk tier's own claim (invariant 4). The copy reuses that claim and
  adds no new one.
- **The picture under `was` stays that picture.** A present key is a plan key. Whatever later replaces the memo under
  `was` is a complete composite of the same plan, and a composite is kept only when complete. The size check covers a
  scale that the key would also have covered.
- **The real fix is still `durable-moment-key`.** 1162's row says so: the class is 965, where the present key depends
  on what the cache holds, and one key per moment removes the copy. Fine as a bridge.
- **M1.** The field's doc says "the oldest half goes past `RESTORED_KEYS`", but `note_restored` clears the whole map.
  Either is harmless, since a forgotten entry only costs one disk read. Make the comment say what the code does.
- **T1.** t3661 tests only the map. The copy path itself has no headless test. The live `render_cache` covers it (26
  restores of 26 moments), but a red there costs a live run. Add a `PreviewParts` case:
  - one moment asked under two present keys with one disk key gives one restore, and the second is served by the copy;
  - a size that differs falls through to the read.

## 1168: is the trial change the whole class?

Yes for the code. The class is "a bound that counts a library load or a process start against what it measures".
- `serve_with` is the one entry of the throwaway process. The encoder, device, decode-verdict and surface trials all
  pass through it, so they all now say `started` after `crate::init()`. The load counts against `START_TIMEOUT`
  (120 s), and the driver bounds (20 s and 5 s) count the driver alone. It is not a raised limit. Right.
- A walk of the other bounds in kt-ffmpeg, kt-gpu, kt-media and kt-app's FFmpeg setup:
  - `hw_trial` is the only place that spawns a process and bounds its answer;
  - the GPU waits (the present waits, the arbiter, `EXIT_WAIT`) bound device work on a device already open;
  - the FFmpeg download's `timeout_connect` is a network bound;
  - the cache folder's intervals are periods, not bounds.
  None of them counts a load.
- The test side of the class is t1671's list. A wall-clock limit there that includes spawning `kt-cli`/`kinetren` is
  the same mechanism. Say in 1168's row that t1671's list was walked, or walk it.
- `let _ = crate::init();` drops a failed load. The trial then answers "FFmpeg is not loaded" from the device or the
  encoder: a clear `fail`, not a timeout. Fine.

## 1169: the two waits are right; one product gap is left only in prose

- The `start.json` wait reads a consequence (`app.until` on the file). That is the test-stability rule.
- **M2.** The first half of the row describes a product behaviour: a Delete pressed while media are being indexed is
  refilled by the jobs that finish after it. The person sees the folder's size grow back after they emptied it, and the
  scenario now waits for rest so it no longer sees this.
  - The row leaves "a clear generation that drops such late results" open, in prose.
  - Make it a found-defects item with its own state, or a task in the persistent-cache change, so that it is not lost
    behind a green scenario. The fix it names (a generation that the jobs' writes check) is the usual one.
- **M3.** "a kill within seconds of a change on a busy disk loses the change" (`start.json`) is a soft-write decision.
  It belongs in the durability spec's design, not only in a found-defects row.

## 1170

- Right. A quiet with no input before it counted as rest already reached, so a prerender pass could begin just before
  the Play. Noting an input together with the quiet is the test's own setup, not a weakened check. The product's gates
  (the Play abandons; the quiet) are unchanged.
- The walk (t4526, t2984, the live scenarios) is enough.
- This does not touch S1 of `stage26-queue-followups.md` (latch the raise of `writing`), which is still open.

## Summary

| # | Where | What | When |
|---|---|---|---|
| M1 | `render_cache.rs` `restored_as` doc | the map is cleared whole, not by half; say so | any time |
| T1 | kt-engine `PreviewParts` | a headless test of the copy: one restore for two present keys; a size mismatch reads | next stage |
| M2 | found-defects 1169 | Delete refilled by late indexing results: its own open item or a persistent-cache task | before persistent-cache is archived |
| M3 | durability design | `start.json` is a soft write: a kill soon after a change loses it | any time |
| — | 1168's row | say whether t1671's wall-clock list was walked for spawn-inclusive bounds | any time |
