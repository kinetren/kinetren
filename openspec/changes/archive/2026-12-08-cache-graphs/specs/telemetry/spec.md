## ADDED Requirements

### Requirement: Diagnostics graphs the disk caches
Diagnostics SHALL draw a Disk cache graph with frames restored and missed per second, the prerender's encode time per
frame (V-enc), mix bursts restored and missed per second, and the bytes read from and written to the cache folder per
second; its text SHALL give the occupancy of each tenant against the folder's cap, the drops since the open and the
frames tier's state. The counters it reads SHALL exist in the engine: an encode timer around the prerender's encoding,
a miss count at the disk tiers' lookups, and byte counts of their reads and writes. It SHALL sample only while the panel is
open.
Why: the owner, kkt-26.12.05 z3 (H9) — "where is v-enc in the diagnostics graphs? … there are no graphs for the new caches". cache-graphs D2.

#### Scenario: The counters move with the work
- **WHEN** the prerender keeps five heavy moments with a test encoder, they are restored, an absent moment is looked up, and the mix tier restores a block and misses another
- **THEN** stores, V-enc time and written bytes rise with the keeping; hits and read bytes with the restore; one miss for the absent moment; the mix's restore and miss counts move the same way
- **TEST** t4520 (`src/libs/kt-engine/tests/render_cache.rs`: the frames; `src/libs/kt-engine/tests/mix_durable.rs`: the mix)

#### Scenario: The graph is there and quiet when closed
- **WHEN** Diagnostics is opened while a heavy loop plays and the tier writes, then closed
- **THEN** the Disk cache graph shows its five series and its text with the MB/s read and written; with the panel closed nothing samples and nothing repaints
- **TEST** t4521 (`src/apps/kt-app/src/layout_tests.rs`)
