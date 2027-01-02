# Proposal: memory-pools-research

> RESEARCH (2026-12-25, agent-mem-1 at orch tip `7f179cd8`). The owner's three questions, verbatim:
> z2 "I see in Diagnostics in the caches line there is a device item and it for example can be around 1000 and jump for example in 789 — what are these devices? is it some heavy handles-contexts that it shuffles back and forth during playback and does not reuse?"; z3 "And what about our memory allocation? do we go to the system allocator for every sneeze and have no light memory pools of our own?"; z4 "and maybe jemalloc should be the default too".
> This is a RESEARCH document: findings with numbers and a proposal, nothing applied. No behaviour is changed.

## Why

The owner reads the Diagnostics "Caches" line, sees `device` around 1000 and jumping (789), suspects heavy
device contexts churned without reuse, asks whether playback hits the system allocator "for every little
thing", and asks whether jemalloc should be the default.

## Part 1 — what the "device" figure is (z2)

The Diagnostics line is the memory ledger's row
(`src/apps/kt-app/src/app.rs:13120-13144`, catalog `memory_ledger = "Caches: kept · history · frames · mix ·
device · room MB"`, `i18n/en.toml:1268`, `ru.toml:1268`). It is **megabytes, not a count of devices**.
`device` is the SUM of five ledger tenants (`app.rs:13125-13128`):

| Tenant | What holds it | Keeper | Bound |
|---|---|---|---|
| `Upload` | uploaded source frames on the device (LRU) | `kt-gpu/src/pool.rs:162` `UploadCache` | `UPLOAD_BUDGET` 256 MB (`engine.rs:32`); export devices keep only the frames in flight (D7) |
| `Readback` | read-back composites (HOST bytes, `Vec<u8>`) and the readback ring of MAP_READ buffers | `pool.rs:499`, `engine.rs:2906` | `READBACK_BUDGET` 64 MB (`engine.rs:34`) + ring slots |
| `Transient` | free ping-pong textures of the pass graph | `pool.rs:89` `TexturePool` | `TRANSIENT_BUDGET` 128 MB (`engine.rs:33`), released within a single execute |
| `Compute` | the compute host's free buffers and the stream-front spares | `compute.rs:322` (`POOL_BYTES` 1 GB base), `held.rs:20` (`SPARE_BYTES` 192 MB) | fixed bases |
| `Surfaces` | device decoders' video memory (hw decode), export-into-surface pools | `kt-ffmpeg/src/lib.rs:904`, `kt-engine/src/surface.rs:197` | `surfaces_bound_of`: min(available/4, 1 GB) (`kt-time/src/mem.rs:159`) |

**Why it moves.** Each keeper reports its held bytes to the ledger with `Account::set` on every
acquire/evict/release (`pool.rs:102,114,179,248,499`; `held.rs:31,51,60`). The figure is live accounting, so
it changes when a keeper crosses a bound and gives bytes back: the upload LRU evicts past 256 MB
(`pool.rs:242-247`), the transient pool drops textures over its budget (`pool.rs:110-112`), a device decoder
that closes gives its surfaces back (`kt-ffmpeg/src/lib.rs:928-933`, and a seek that re-opens a decoder does
close one), an export's end drops its engine's accounts. A jump of ~200 MB (1000 → 789) is one keeper giving
a chunk back at once — most plausibly a device decoder's surface pool closing on a source re-open, or the
upload LRU's eviction burst — not contexts being thrown around.

**Are these heavy handles? No.** A `wgpu::Device` is opened a handful of times per process and kept for its
life: the display's device comes from eframe (`context.rs:146`), offline/side/wand/front engines open once
into `OnceLock`s (`kt-gpu/src/lib.rs:198-254`), the compute host opens one device (`compute.rs:285`), an
export opens one per export. wgpu instances are one per backend set and never dropped (`context.rs:39-54`,
segv-crashes row 131). Playback does not create or destroy devices; the textures and buffers inside the
pools above are reused by design. The churn the owner suspects is not happening; what he sees is the memory
accounting of bounded caches going up and down.

## Part 2 — where playback's allocations go (z3)

**Method.** No profiler (heaptrack/valgrind) is on the machine, so a counting allocator shim
(`LD_PRELOAD`, `malloc/calloc/realloc/memalign` wrapped, per-call-site aggregation keyed by up to 16
`_Unwind_Backtrace` frames, resolved with `addr2line`; snapshots every 4 s so the steady window can be
diffed) was run against the real player: `kt-cli preview` on a heavy showcase project
(`kt-cli showcase --sources <dir> --heavy`, 3 synthetic ffmpeg sources, 1338 events; and its plain variant,
82 events), release build, 4–20 s range at 720p, on this box's software GL (llvmpipe). Clean run: V-fps 22.0
of 25/30 target, 492 RGBA decodes, 766 audio bursts, 466 composites in 16 s of play. The measured run shows
the same mix. Tool overhead (the dumper's own stdio/unwinder allocations) is named and excluded below.

**The audio render path already allocates nothing when warm** — the house test t2684 proves 0 allocations in
4 s of linear play and 4 s of looped play through warps, graphs, keyed stages and a nested reel
(`kt-engine/tests/mixdown_alloc.rs`), by the `FxStateStore` buffer pool (`fxstore.rs:60-100`, buffers taken
and given back within one render call). The cpal callback takes from a preallocated `rtrb` ring
(`player.rs:597`); invariant 6 forbids allocations there. So the per-quantum audio path is NOT part of the
answer.

**Steady window (t = 12→16 s of the process, mid-play, 4 s):**

| # | Site | calls/s | MB/s | What it is |
|---|---|---|---|---|
| 1 | decoded RGBA frames — `kt-media/src/ffmpeg.rs` (`read_video_span_qualities`) → `kt-ffmpeg/src/source_impl.rs:2303` `vec![0u8; line*h + RGBA_TAIL_PAD]` | ~14–72 (bursty) | **40–52** | a fresh, zeroed heap block per decoded frame at decode scale (cumulative: 641 MB in 16 s = 40 MB/s; the frame bytes are 3.7 MB at full 720p, ~1.2 MB at the decode scale the preview chose) |
| 2 | naga/wgpu pipeline machinery — `naga` parse/spv `Result` churn, `wgpu-core` `device_create_shader_module`, `ash` `create_graphics_pipelines` (438–1577/s), entered from `kt_gpu::compiled::render_pipe` (859/s) | **~10 000–20 000** | ~25–40 cumulative 70 MB | shader module and pipeline creation: the warm worker and per-variant compiles run DURING play, each creation allocates dozens of times (naga IR, spirv, error paths, ash `Vec`s) |
| 3 | the ledger's memory probe — `kt_gpu::memory.rs:59 available()`: `read_to_string("/proc/meminfo")` + `/proc/self/cgroup` + a walk of every cgroup level (6+ `String`s and ~10 syscalls per call) | **1065** | 3.5 | every ledger sizing calls it; sizing happens hundreds of times per second of playback |
| 4 | scheduler job boxes — `kt-time/src/sched.rs:859` | 2566 | 3.6 | per-job boxing/answers of the sched lanes |
| 5 | audio decode on cache-miss fills — attributed to `kt_engine::player::audio_render_loop` (`player.rs:3776`) and `kt-ffmpeg` `read_audio_burst` (`lib.rs:1406`, 70/s) | 1216 + 70 | 1.6–2.3 | the warm render is zero-alloc (t2684); this is the DECODE filling the cache: burst `Vec<f32>` + libav packet buffers |
| 6 | read-back copy — `kt-gpu/src/engine.rs:2114` `Vec::with_capacity(w*h*4)` + row-by-row `extend_from_slice` | per kept/read frame | ~3.7 MB each | a fresh host Vec per read-back composite (bytes-preview, export, readback memo) |
| 7 | render-ahead pump — `kt-engine/src/render_ahead.rs` (`pump`) | 421 | 1.3 | in-flight composite bookkeeping |
| 8 | prefetch loop — `kt-engine/src/player.rs:4850` | 206 | 1.2 | request bookkeeping |
| 9 | **audio decoder opens** — `kt-ffmpeg/src/source_impl.rs:1295` (`open_decoder`), reached from `reopen_decoder` (line 949) after every backward audio seek | **32.5/s cumulative** | 0.8 | 520 decoder opens in one 16 s play of 2 audio sources: `avcodec_open2` + swr per open. FLAGGED: whether this is the anti-ping-pong path misbehaving for audio or a bench artifact needs kt-ffmpeg's look (`iostats::OPENS` at `source_impl.rs:1254` counts it; one `--trace` run settles it) |
| 10 | plan/chain Vecs per composite — `kt-engine/src/video.rs:193-373` (`slots`, masks, transitions clones), `kt-gpu` `ahead_tex`/`resolve_chain`/`errors::scoped` | 300–1160 | ~2.5 | the per-frame plan building allocates fresh `Vec`s (invariant 12 forbids allocations in DRAW paths, not in the engine's compose path) |

Program-side totals, steady play: **~18 000–49 000 calls/s and ~75–106 MB/s** (the two runs agree on the
shape; the range covers what the unwind attributed to our crates vs dependency frames). Of that:
- own crates ≈ 12 000 calls/s, **67 MB/s** — dominated by site 1;
- dependencies (wgpu/naga pipeline work) ≈ 36 000 calls/s, **40 MB/s** — dominated by site 2;
- warmup adds a one-time storm (the first composites and llvmpipe's LLVM JIT shader compilation; on a real
  GPU driver this part is driver-internal VRAM suballocation, not `malloc`).

**So: is every little thing hitting the system allocator? Partly, and the honest ranking is:**
1. The audio graph — no (pooled, proven).
2. The bytes that actually move — the decoded frame buffers (site 1) — are fresh per frame and zeroed per
   frame. This is the single biggest malloc+memset+free flow in playback (~40 MB/s at 720p decode scale,
   scaling with sources × fps × pixels).
3. The biggest CALLS source is not ours but wgpu/naga's pipeline creation running during play (site 2) —
   that is a variant-discipline question for kt-gpu (its disk pipeline cache already exists:
   `kt-gpu/src/pipeline_cache.rs`), not an allocator question.
4. Small own churn (scheduler boxes, ledger probe, plan Vecs, prefetch) — real but ~10 MB/s together; the
   ledger probe (site 3) is the cheapest to fix and the most embarrassing per call (syscalls).

## Part 3 — pools: what already reuses, what does not, and the proposal

**Already pooled/bounded (no work needed):**
- `FxStateStore::Pool` — audio render buffers, proven zero-alloc warm (`fxstore.rs:60`, t2684, t3292).
- `BurstCache` — decoded frames `Arc`-shared, ledger-bound (`kt-cache/src/lib.rs:410,469`).
- `TexturePool` — transient pass textures, bounded 128 MB, returned within an execute (`pool.rs:75`).
- `UploadCache` — uploaded frames LRU + 4 spares per size so an export re-writes instead of re-allocating
  (`pool.rs:127-151`, export-throughput D5).
- `PresentMemo`/`ReadbackCache` — kept composites on device/host, ledger-granted (`pool.rs:262,454`).
- Compute `Spares` (192 MB) and the compute buffer pool (1 GB base) (`held.rs:13`, `compute.rs:322`).
- The uniforms arena: ONE buffer, 256 slots, sub-allocated per pass (`engine.rs:1919-1925`).
- The readback ring: RING_MAX fixed MAP_READ buffers (`engine.rs:2890-2910`).
- The kept final mix store and mix rings (`mix.rs`), the rtrb audio ring (`player.rs:597`).
- Disk tiers: render cache and copies (`render_cache.rs`, `copies.rs`).

**Not reused (the measured churn), and the proposal:**

1. **A decoded-frame buffer pool** (site 1). The decode bridge allocates a fresh zeroed `Vec<u8>` per frame
   (`source_impl.rs:2303`), the cache `Arc`s it, and on eviction the whole buffer dies. A size-keyed
   free-list of frame buffers (per (w, h), a handful per size), with buffers returned when the last
   `Arc<VideoFrame>` dies (a drop hook carrying the pool handle), lets the decoder take a buffer without
   zeroing it — the decoder overwrites every pixel, and the tail-pad contract (`RGBA_TAIL_PAD`, t1450)
   is per-buffer metadata. Expected by the numbers: removes ~40 MB/s of malloc+calloc+free flow at the
   720p decode scale of ONE source stream and the ~150 µs of zeroing+fault cost per frame
   (`allocbench`: calloc+touch of 3.7 MB = 150 µs on this box) — per decoding stream; two streams playing
   ≈ 8–10 ms/s of processor and ~80 MB/s of allocator traffic gone. It also removes the allocator's
   mmap-threshold dance for the biggest blocks.
2. **A read-back accumulator pool** (site 6). `engine.rs:2114` builds a fresh 3.7 MB Vec per frame by rows.
   The device-side accumulator texture already goes back to `pool.release` (engine.rs:2958); the host Vec
   does not. A small pool on `Inner` (one spare per size, taken/returned around the copy) removes a
   per-frame 3.7 MB allocation on the bytes-preview, the readback memo and the export path.
3. **The ledger probe's memo** (site 3). `available()` walks /proc and the cgroup tree per call, ~1000
   times per second of play. A 250–500 ms memo (a `Mutex<Option<(Instant, u64)>>` in `kt_gpu::memory`)
   keeps the ledger's semantics (it sizes on want/claim changes, not on a clock) while cutting ~1000
   syscall+allocation rounds per second to ~4. One-hour sessions of the current code burn ~4 s of
   processor on this probe alone.

Deliberately NOT proposed: a quantum buffer ring for audio (exists: `FxStateStore::Pool`), a keys arena
(automation keys compile once per revision — `kt-model/tests/compiled_curves.rs` guards it; per-frame key
sampling allocates nothing measured above), pooling the scheduler's job boxes (the whole flow is 3.6 MB/s —
below the noise floor of the win from 1–3), and pooling plan Vecs (same). The class rule: the mechanism
behind the owner's question — "fresh heap block per frame" — was examined in audio (pooled), video decode
(site 1), readback (site 6), upload (pooled, spares), compute (pooled), the scheduler (below threshold).

## Part 4 — jemalloc/mimalloc by default? (z4)

**Verdict: not a default flip; worth a behind-a-feature experiment only if the pools above land and a
measured residual remains.**

The numbers:
- glibc on this machine (microbench, `allocbench`, warm paths): 64 B — 18 ns/alloc; 4 KB — 178 ns; 8 KB
  audio burst — 139 ns; a 3.7 MB frame calloc+touch — **150 µs**, of which ~99 % is the zeroing/page-touch
  the program's `vec![0u8; …]` demands — a cost a different allocator does not remove (jemalloc cannot skip
  the program's own memset).
- Steady playback makes ~18 000–49 000 allocator calls/s. At glibc's measured costs that is **~1.5–3 ms of
  processor per second of playback (~0.2–0.3 % of one core)**. A replacement allocator improves malloc's
  share by perhaps a third: under 1 ms/s — invisible against V-fps.
- The dominant bytes (sites 1 and 6) are size-class-stable large blocks whose cost is the memset, not the
  allocator call. Pools (Part 3) remove them; no allocator does.
- What jemalloc/mimalloc WOULD buy: some fragmentation resistance for very long sessions with many size
  classes (ours is a few stable classes) and slightly better locality. Real but small here.
- The machine has no jemalloc/mimalloc to try (`ldconfig`: none), and neither is in the cargo cache; the
  honest expected gain above is derived from measured glibc costs and published allocator deltas, not from
  an A/B on this box.

**The experiment, if wanted (named, with commands):**
1. Add a never-default feature, e.g. `kt-alloc-jemalloc` (tikv-jemallocator) on kt-app/kt-cli only, with
   `#[cfg(feature)] #[global_allocator]` next to a doc comment naming this document.
2. Measure three pairs (feature off/on), same machine, release build:
   - `kt-cli preview proj 4 20 --size 1280x720` → V-fps, V-skipped, process CPU (the bench prints both);
   - `kt-cli probe proj 8 12 --time` → the audio render's real-time margin;
   - the LD_PRELOAD counting shim of this research → calls/s, bytes/s, and peak live bytes
     (the shim's slot table already knows the live set).
3. Adopt a default flip ONLY if the wall/CPU delta is ≥ 2 % on both preview and probe AND peak RSS drops
   ≥ 5 % on the long-session case; otherwise leave glibc and land the pools.

## Impact

- No code changes in this change (research). The proposal's three pools are sized by measurement: the frame
  pool and the readback pool remove the top byte flows (~40 MB/s and ~3.7 MB/frame), the probe memo removes
  the top silly call flow (1000/s). The jemalloc question is answered: no default flip; the experiment
  above is the door if a residual remains after the pools.
- The "device" row is answered: megabytes of five bounded keepers, live accounting, not device churn. If the
  owner wants the row to be less jumpy, the follow-up is to name the five tenants in the hover (the ledger
  knows them; the UI sums them today) — a UI decision for him, not part of this research.

## Runs made (evidence)

- `heavy.sh cargo build --release -p kt-cli` (plain and with `-C force-frame-pointers=yes`) — 2 m 29 s / 1 m 32 s.
- `kt-cli showcase proj.ktren --sources /dev/shm/ktmemprobe/sources --heavy` → 1338 events; plain variant → 82 events.
- Baseline previews (no shim): heavy 1080p (thrash on llvmpipe, V-fps 0.1), plain 720p ×3 (V-fps 21.8–22.0).
- Shim v1 (calls/bytes per return address) — full-run table, resolved (this exposed the warmup storm and the
  driver split; superseded by v3 for attribution).
- Shim v3 (libunwind backtraces, 8/16 frames, snapshots every 4 s): plain 720p ×2 runs (V-fps 21.7/22.0),
  steady-window diffs t = 12→16 s and cumulative t = 4→20 s, resolved with batched `addr2line`
  (`/tmp/ktmemprobe/{resolve.py,resolve2.py,shim.c,shim3.c}`, results in
  `/tmp/ktmemprobe/result_{window,window16,cumul}.txt`).
- `allocbench` (glibc costs by size) and `unwindbench` (unwind cost 0.34 µs) on this machine.
- Crashes met and fixed in the shim only (the program never crashed under measurement after the shim was
  corrected: TLS recursion, init race, dump deadlock; the program's `_exit`-before-destructors path
  (`kt-time shutdown::end_before_libraries`) is why the shim dumps from a thread).

## Addendum (2026-12-26, the owner's answer, kkt-26.12.25 z4 late: "still I would like to try jemalloc by default")

The recommendation above is OVERRIDDEN by the owner's order: the default is flipped first and the
A/B decided the numbers after. Implemented as `src/libs/kt-alloc` (jemalloc default, Windows keeps
the system allocator, `KINETREN_ALLOC=system` the kill-switch; commit `2e77dd400`). The A/B on this
machine, heavy showcase, plain 720p, three runs per allocator on ONE binary:

| | V-fps | process CPU over 16 s of play |
|---|---|---|
| jemalloc (default) | 21.9 / 22.0 / 21.9 | 27.6 / 26.8 / 26.5 s |
| system (kill-switch) | 21.7 / 21.8 / 21.9 | 27.6 / 26.1 / 28.0 s |

Parity; jemalloc marginally ahead (~0.5 % V-fps, ~1 % CPU), inside run-to-run noise. `probe --time`:
0 % of real time both, underruns 0. The research's expectation (≤1–2 %) held. The pool proposal
(Part 3) stands unchanged: it is where the measurable win is.
