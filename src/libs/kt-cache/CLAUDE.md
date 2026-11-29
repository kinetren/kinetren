# kt-cache

> The crate's contracts and mandatory tests — `openspec/specs/{media-index}/spec.md`; the reasons for the decisions — `design.md` next to it.

Cache of bursts + coverage. Without FFmpeg/audio hardware.

## Invariants
- The cache is the ONLY truth about coverage (invariant No. 4 of the root CLAUDE.md). No parallel "warmth" structures — the old ms buckets (defect g) lied in four ways.
- Quality is part of the key; the audio key has no quality. The decode scale step (R.46) changes NOTHING here: it enters through the quality itself (a clip frame at step 2 lies under the key 2×Quality). The consequence for the UI: the bars MUST ask for coverage by the clip's DECODE QUALITY, otherwise a warmed clip looks cold (t317).
- Coverage is an interval set, updated on insert/evict; a query is O(log n), without sampling.
- Pin (a loop region) excludes records from eviction, but not from coverage.
- **The content serial is unique in the process, not per cache** (t1607): a GPU engine outlives a
  cache and keys its textures and its frames by the serial alone. Never take it from a per-cache count.
- **An entry evicted and decoded again takes back its serial** (structured-telemetry, t2152): an
  unchanged source gives the same bytes for the same key (invariant 11), and the executor's kept
  composites are keyed by the serial. `Inner::past` remembers evicted serials (bounded, each by its LAST eviction, t4162);
  `invalidate_source` forgets a source's, and an overwrite of a present entry gets a new serial. A path
  that puts NEW bytes at an old address must invalidate the source first.
- **A live source has an identity, and every entry of it was decoded from it** (durable-moment-key D1,
  t4110): `adopt` sets it and drops the entries of another in one step, a worker's insert names it and is
  refused once it is another's, `invalidate_source` drops bytes and keeps it, `forget` drops both. `adopt_picture` is `adopt` for the
  pictures alone (a copy of a heavy source, persistent-cache D3): the decoded sound stays (t3612). A frame
  and its identity are read in one look (`get_video_leaf`). A private cache has none: its frames are named
  by their serials.
- Evictions go into the trace with the key's parts and the insert that pushed them out (`trace_evict`).
- **The cache reports to the memory ledger** (memory-ledger): two `Frames` accounts (video, audio) with
  the configured budgets as bases; every path that changes `video_bytes`/`audio_bytes` ends in
  `report`. Holds stay stronger than any cap.
- **The player's cache grows by the ledger** (frames-cache-growth, t2390–t2392): `want_video(total)` asks
  the `Frames` want; the bound is `max_video_bytes()` = base + min(the kind's grant, its own want), READ AT
  USE — the ledger tells a keeper only of a shrink, so a cached cap never saw a claim's growth come back.
  The shrink hook (set at the first want, a `Weak`) evicts at once; the asker evicts for its own lower
  want. A cache that never asks keeps its base. Every reader of the budget calls `max_video_bytes()` (or
  `video_cap_reader()` when it outlives the call), never the config.
- **A hold is a counted pin for a job that reads ahead of its use** (export-pipeline-determinism):
  `hold_video` answers "present" and holds in one step, `insert_video_held` holds with the insert, each
  hold needs its `release_video`. LRU's order is not the order of need: a read refreshes an entry that
  will never be needed again, and it outlives one decoded and not yet read. Never make a job's
  correctness rest on the budget being large enough.
- **A loop longer than a pool keeps a part of it** (loop-keeps-its-lap, t2604–t2606): told of the player's
  loop (`keep_loop`) and its laps (`lap`), an entry carries the lap of its last use (read, refresh,
  insert); a new entry in a full pool with no entry unused for two laps goes to the WINDOW. The victim:
  past half the pool's bound, the window's oldest READ entry (the unread rest is the look-ahead, up to the
  same half: dropping it is thrash); then the oldest kept entry (stale first: a use stamps lap and recency
  together); then the window's oldest. Both pools; holds and pins stay stronger. An LRU over a cycle
  longer than itself evicts exactly what the next lap reads first.
- `refresh(keys)` marks present keys recent in the given order WITHOUT a read (no `had_hit`, no hit, no epoch): the prefetch passes its window far → near so the nearest frame outlives the rest (video-prefetch-thrash). `contains` stays a pure probe — refreshing in ascending order is exactly what inverted the LRU in item 19.
- **Thrash = dropped unread while STILL WANTED.** `refresh` numbers the passes; an entry carries the last pass that wanted it (or the one current at its insertion). Dropped unread at the current pass → `unused_evictions` (the panel's "prefetch thrash"); older → `abandoned_evictions` (a seek left it, the picture skipped it — waste, printed by `kt-cli probe`). Audio and a never-refreshed cache keep the old count (t37).
- The cache holds PRE-FX data; coverage bars are built ONLY from it. Audio post-FX is not in this cache: the final mix is kept by the audio render thread (`kt_engine::mix`, cached-range-plays), and the bars learn it from there. VIDEO post-FX is not here either: `BurstKind` is `Audio` and `Video { quality }` only (the former `PostFxVideo` kind and its test 65 are gone); kept composites live on the GPU executor (kt-gpu's present memo, cached-range-plays) and in the render cache's disk tier, and reach the bars through the player.

## Tests
- Test 8: eviction shrinks coverage by exactly the evicted records; quality does not cross-satisfy.
- Test 14 (jointly with kt-engine): the pin of the head of a loop region.
- Test 1417: `refresh` keeps the window ahead of what was read. Test 1417b: an abandoned entry is not thrash.
- Test 37: no-read drops (`unused_evictions`) — eviction/overwriting of a record BEFORE its first read; records that were read (had_hit) do not get into the counter.
