# Media index and decode — why it is this way

## Read first: passages later changes superseded (spec-health audit, 2026-11-20)

The sections below keep the reasons as they were written. These passages describe a state the code
no longer has; the spec's requirements and the code are what hold now.

- **The burst cache holds pre-FX data only**: "post-FX video is a separate kind" is gone; the
  executor's present memo and the stream memo keep results (video-plan).
- **Caching post-FX audio** was reversed: the render thread keeps the final mix (kept-mix-settle).
- **Decode threads**: `threads=auto` for every codec (`kt-ffmpeg/src/source_impl.rs`); "threads=1 for
  VP9/AV1" is history.
- **FFmpeg majors 6–9** are vendored, and the download is pinned to 9.0.2 (`kt-dirs`), not 8.1.2.
- **The decoder lives in `src/libs/kt-ffmpeg/src/source_impl.rs`** (two demuxers, the audio seek,
  `unsafe impl Send`), not `kt-media/src/ffmpeg.rs`, which is a bridge.
- **Hardware decode is used** by the prerender's segment decoder (hw-segment-decode); "not taken up"
  is history.
- **Thumbnails open their own sources** on a scheduler lane (the offline-path rule), not requests at
  `Thumbnail` priority.
- **The order of value** in the memory ledger puts the kept mix first (spec).
- **The sidecar (`<project>.ktindex.db`, SQLite)** — every passage about its schema, its `-wal`/`-shm`, its
  locks and its openings (t872, t1171, t1460 below) is history since project-cache-folder (2026-11-24): the
  media index and the reel previews are files of the project's cache folder. The last section says why.

## What hurt and for whom

The old engine shared one decoder between prefetch and playback through a mutex and drove it with
seeks (needReset/reopen cycles); one puller thread drew both audio and video, and the slow
video decode starved the sound. Coverage lived in separate ms buckets, not tied to the
cache, and lied in four ways. Audio seek kept a coarse byte index, rebuilt
on every launch, with reopening of the decoder and the resampler on every jump. Scrolling and zooming
the timeline produced a storm of decodes for thumbnails and waveforms, and in the finished Rust version the same
class returned in a negative form: without negative caches for thumbnails, FFmpeg opens reached
1.6k/s while the mouse moved.

The owner set a cross-cutting requirement: "no own FFmpeg build and no
plugins" — only the system FFmpeg. Linking with libav* gave a binary tied to the
major version of the build machine (`libavcodec.so.60: cannot open shared object file` on a system
with FFmpeg 7).

Later another thing hurt: the index service started a new thread for every call and kept silent about
errors (a person saw placeholders without a word about the cause); auto-ducking was computed in the
UI thread and froze the window for tens of seconds; a vanished file dropped the clip from the
composition, and the preview hung in "Loading" forever.

## Decisions and why

- **FFmpeg through dlopen, types by version modules.** Bindgen generates only the types and
  constants from the vendored headers of 6/7/8, the functions are resolved via `dlsym`, the decoder
  implementation is included in each version module — the layout of the structures always matches
  the loaded library. One binary for all majors with all hardware accelerations of the
  system FFmpeg; the build does not require the libav* dev packages.
- **One thread owns the decoder.** Live playback goes only through the `MediaWorker` queue
  with priorities and generation cancellation; playback does not wait for the decode. The offline path
  (index, analysis, export, kt-cli) opens its own source under three conditions — it is not
  shared, it does not promise a pace, it is finite and cancellable. An honest formulation instead of "all clients
  through the queue", which had been untrue.
- **The cache is the only truth about coverage.** An interval set inside the cache, quality in the key,
  post-FX video is a separate kind, invisible to the bars: the invariant "bar = pre-FX data"
  is kept, and yet expensive chains are memoized.
- **Prefetch is stateless and follows the playback grid.** wanted − coverage → submit, and
  wanted is computed by the same code that the render reads (the warp window, the raw reverse window). If they diverge — an eternal miss.
- **The sidecar DB as a cache.** Batch index, peaks, thumbnails, analysis — next to the project; a loss
  is not an error. The file identity is size/mtime/xxhash, and only the affected part is rebuilt.
  New tables are additive, because a schema bump wipes everything for all media of the project.
- **The stub is an ordinary source.** `PlaceholderSource` lives in the ordinary worker: the edit does not
  break when a file vanishes, the render goes on, and the return of the file is a substitution on the fly.
- **A job and a service are different types.** `BgJob` (progress, pause, cancel, `Drop` stops the thread)
  and `IndexService` (one thread, a queue, errors go outward). Analysis is a gate "one task",
  deduplication, a negative cache, and display does not order it.
- **Loudness is computed on the pyramid's pass.** The observer sees every burst that indexing
  reads anyway; a second full decode for the sake of LUFS would be minutes on a one-hour file.
- **Synchronization is by the pyramid, not by the file.** Transients are common to different microphones,
  and the pyramid is already in memory; therefore it is not in the background subsystem — instant work
  does not need a progress window.

## Rejected and why

- Linking with libav*, our own FFmpeg build, plugins — rejected by the owner; a binary on
  someone else's major simply did not run.
- A shared decoder under a mutex — rejected: a ping-pong of seeks between prefetch and playback (a defect
  of the old engine h).
- A separate coverage bookkeeping — rejected: the ms buckets diverged from the cache keys and the
  eviction (defect g).
- Caching audio post-FX — rejected: FX is cheaper than decode, and the state of FX belongs
  only to the audio-render thread.
- Reconfiguring a source as a `RequestKind` — rejected: a seek in the middle of a parameter drag
  would silently cancel it by generation cancellation; it travels as a separate field of the queue.
- A stub when media is added to the project — rejected: a typo in the path would silently become
  a stub; "error = error" is kept there, and a separate helper substitutes the stub.
- A bump of `schema_version` for the new tables — rejected: it wipes the batch index, peaks and
  thumbnails of all media of the project.
- f64 in the analysis tables — rejected: the round trip through the DB must be byte-exact, otherwise
  "recomputed" is indistinguishable from "changed".
- Synchronization inside the background analysis subsystem — rejected: it is computed over the pyramid in
  milliseconds without a decode; a progress window would be a ceremony.
- "Shift 0" on uncertainty and a clamp to zero on alignment — rejected: both look like
  success, while the materials stay out of step; synchronization also does not trim or link —
  these are separate decisions of the editor.
- MT decode of VP9/AV1 — rejected: unstable under frequent seeks; `threads=1`.
- Automatic retry of a failed analysis task — rejected: the program would hammer
  an unavailable file forever.

## Non-obvious details

- `src/libs/kt-media/src/ffmpeg.rs`: two INDEPENDENT demuxers per file (audio and video do not
  fight over seek) plus a scan pass of the batch index without decode. Audio seek — a container
  BACKWARD seek to the indexed packet with a margin of 3 packets and a FULL recreation of the decoder and
  swr; a FIFO with an absolute anchor by the pts of the first frame after the seek — this is how
  sample accuracy is reached (FLAC exact, AAC — zero phase shift). Video: backward seek = seek +
  recreation of the decoder ALWAYS (cheaper than catching artefacts of MT H.264); forward ≤4 s —
  a continuous decode without seek.
- `src/libs/kt-media/src/ffmpeg.rs`: `unsafe impl Send` is correct only because the instance is owned by exactly one worker (`&mut self`); `Sync` is deliberately not implemented.
- `src/libs/kt-ffmpeg/src/source_impl.rs`: the choice of frame when the grids do not match is floor
  and only floor (t112). Previously the forward path took ceil (the previous frame was already released), and
  the export went `f0, f1, f0, f2…` — the user saw backward steps.
- `src/libs/kt-ffmpeg/src/lib.rs` (`iostats`): the counters opens/packet_reads are global
  monotonic atomics, the UI differentiates them by time; t37 prevents the panel from again showing
  dead series.
- `src/libs/kt-engine/src/worker.rs` (`pick_next`): at equal priority — requests
  FORWARD from the cursor, the nearest first; backward — only when forward is empty. The playback key
  becomes the START of the span, and the span top-up runs over the priorities — otherwise Playback singletons
  degenerated spans into "one frame at a time" and the coverage stopped growing (t27). Keys beyond EOF —
  the worker's negative cache.
- `src/libs/kt-engine/src/worker.rs` (`worker_loop`): the retune of the source lies in a
  separate field of the queue, is processed FIRST, before `pick_next`, and the source's cache is cleaned there too —
  the race "the old frame was written back after the cleanup" is removed by construction (t501).
  `content_version` is separated from `project_version`: prefetch wakes up, the renderers are not
  rebuilt.
- `src/libs/kt-engine/src/player.rs` (`replace_media`): the order is mandatory — shut down the
  worker → `invalidate_source` → raise the new one; otherwise the old worker writes the placeholder frame
  after the invalidation. A change of the set of sources rebuilds the player's renderer too, because the
  natives are known only to the OPENED source (`probe_json` is not filled in the sidecar): without this
  a returned file did not change the decode step until the first edit of the timeline (t316).
- `src/libs/kt-cache/src/lib.rs`: quality is part of the key, and the decode step enters THROUGH the quality (a frame at step 2 lies under the key 2×Quality). The consequence for the UI: the bars
  must ask the coverage by the DECODE quality of the clip (`clip_decode_quality` in
  `src/libs/kt-engine/src/video.rs`), otherwise a warmed clip looks cold.
- `src/libs/kt-cache/src/lib.rs`: `contains` does not touch the LRU and the epoch (t27) — a probe without
  a read that refreshed the recency evicted what had been honestly read. `unused_evictions` counts
  records without `had_hit`, evicted OR overwritten (t37). `invalidate_source` goes by the
  `by_source` index, not linearly over the cache — it is called on every keystroke in the generator
  window (t497). Pin excludes from eviction, but not from coverage.
- `src/libs/kt-engine/src/audio.rs` (`merge_burst_ranges`): the ranges of one media are collapsed;
  in meaning this is the same set of bursts, so no test moved, and
  885 coverage requests under the mutex became one (t287). The pre-roll does not pull the micro-event:
  `hard_seek` clamps it by the local position.
- `src/libs/kt-engine/src/audio.rs` (`wanted_audio_bursts_raw`): the raw reverse path plays
  the events dry and linearly, it does not know the warp; the Playback prefetch at `dir < 0` must compute
  the window by this code — a warp window over a slowed event covers another pass of the source,
  and the miss was eternal, up to 1024 frames per skipped burst (t285).
- `src/libs/kt-media/src/ffmpeg.rs` (`open_indexed`): the batch index is written by ANY `open_indexed` after a fresh scan, so already the second opening of the same file (the player, thumbnails, a restart) goes without a scan pass. DB errors are cache errors: a silent fallback
  to the ordinary `open`.
- `src/libs/kt-media/src/index.rs`: the connections are short-lived, WAL + busy_timeout 5 s
  cover the competition of threads; the UI thread does not touch the DB. Additive tables are created
  with `IF NOT EXISTS` at every opening and appear in already existing DBs.
- `src/libs/kt-media/src/index.rs` (`purge_media`): `sync_offset` is keyed by a PAIR, and
  a uniform `DELETE WHERE media_id` does not see the record where the replaced file is the second one —
  the synchronization computed from different sound would remain (t402). The `reel_*` tables this
  purge does not touch: the replacement of a file is caught by the media fingerprint in their key (capability `compositions`).
- `src/libs/kt-media/src/lib.rs` (`PEAK_BLOCK_FRAMES = 256`): a block of the peak pyramid —
  256 frames of 48 kHz (5.3 ms); this is both the limit of the waveform's resolution at any zoom, and
  the step by which the sync by waveform is computed. Changing the block means recomputing the peaks of
  all projects and the sync goldens (t413–t415).
- `src/libs/kt-media/src/index.rs` (`build_observed`): the observer of the pyramid does not change
  the pyramid itself (t401b); the true peak is computed by polyphase only around samples comparable
  with the largest — without the gate an hour-long file hit this sum on every opening of the project.
- `src/libs/kt-media/src/sync.rs` (`offset_from_pyramids`): `a[i]` is compared with
  `b[i+lag]`, a positive lag = "B later" (t414); the first block is compared with itself, and not with zero —
  otherwise every record had a false "onset" at zero, and the correlation of two noises at
  zero shift jumped to 0.98 (t415); the starting level is chosen BY LENGTH, not "the topmost" — at the top there are one or two blocks, and a full search would not have happened at all.
  The confidence threshold 0.30 — below it there is no answer.
- `src/libs/kt-model/src/ops.rs` (`sync_by_audio_commands`): the translation "material →
  timeline" only through `clip_timeline_at`/`clip_material_at` — one's own arithmetic on `source_in` would drift on reverse and on a trimmed start (t417); beyond the start of the project —
  `OutOfRange`, not a clamp (t417b).
- `src/apps/kt-app/src/thumbs.rs`: the keys of `thumbnails` are an exact PK (media, t); "nearest"
  only through `thumbnail_near` with the tolerance as a queue parameter; `ThumbKey` must not be extended —
  a shared cache bin↔timeline (t62). `SourceLru` with capacity 4 instead of `clear()` at >2 — with ≥4
  media the thumbnails reopened the file for every key (t71). Everything that may fail for the
  worker must publish the failure (t69) — otherwise there is a re-order on every UI frame, and
  the counter of FFmpeg opens grows in proportion to the FPS of the interface. The map "event tick → source
  frame" is one (`material_at`) for the filmstrip, the waveform and the miniatures — it knows about reverse.
- `src/apps/kt-app/src/util.rs`: `open_source_indexed` is left strict ("error = error") for adding media and polling permissions in the render menu; the stub is substituted
  only by `open_source_or_placeholder`. `IndexService` reopens the DB only when the path changes.
  In t399 the deadline is deliberately generous: the `synth:` source lasts an hour (`SYNTH_DURATION` in
  `src/libs/kt-media/src/factory.rs`), the test asserts "the queue does not lose work", and not
  "the service is fast" — speed is judged by the release build.
- `src/libs/kt-media/src/placeholder.rs`: the duration of the stub is 1000 hours (it does not know
  how long the file lasted, and must not cut the edit); `fps: None` — the project's grid plans it;
  the frame is built once per quality and cached, it does not depend on time; non-ASCII →
  "?", so that the frame does not depend on the system fonts (t208).
- `src/libs/kt-media/src/generator.rs`: "no sound" = `has_audio:false` AND `Ok(silence)`;
  an `Err` would have landed in the worker's negative cache as a false underrun.
- `src/libs/kt-media/src/factory.rs`: parsing of pseudo-paths only here and
  case-insensitively; before the factory `synth:Ramp` in live scenarios was taken as a missing
  file, and the stub made this silent breakage visible. `can_retune` must match
  `MediaSource::retune` exactly (t499).
- `src/apps/kt-app/src/analysis.rs`: `is_running` is held by a live task, not by "the window is open" — otherwise the window after the finish would heat the system (a repeat of defect t38);
  the stale guard in `src/apps/kt-app/src/app.rs` (`on_analysis_done`) — by revision AND by the presence of the media (t421).
- `src/apps/kt-app/src/bg.rs`: the progress sender OWNS the body of the task, rather than borrowing it — consumers such as export require `Fn + Send + Sync + 'static`, and a reference cannot give such a promise. Cancellation releases the pause (t398b), otherwise a task cancelled on pause would hang forever together with the progress window.
- `src/libs/kt-engine/tests/offline_sources.rs` (t422): the TEXT of invariant 5 and the feasibility of its conditions (`Drop` of the task and of the service) are guarded, not the code — a relative of "catalog keys nobody uses".

## R.67: single image and the truth about alpha

- **A still is recognized by the DEMUXER** (`image2`, `*_pipe`), not by duration: `image2`
  honestly reports 0.04 s, and by length a picture is indistinguishable from a very short video.
- **No seek is made on a still.** It was precisely the attempt at seek that left the stream without a single frame —
  "out of range" at any tick, that same eternal "Loading…". A picture has one frame: it is given
  at any requested tick, the duration is "practically infinite", as for the stub.
- **`has_alpha` is asked of the format descriptor.** It had been nailed to `false`, and the composite,
  which can handle alpha, did not know about it: a PNG was laid down as an opaque rectangle (the defect
  F-MED-003, measured back in R.52).
- **The path of the added media is made absolute.** Relativity is a property of the RECORD and
  is computed from the project file; the writer took a path relative to the launch directory for one relative to the project, and `sources/logo.jpg` turned into `sources/sources/logo.jpg`.

## Deferred

- Relinking of sources and collecting the project into a folder (`docs/features/media/organization/
  relink-and-consolidate.md`, candidate): there is no command in the model for editing a path, `RemoveMedia`
  is closed by the guard "media in use", and a new `AddMedia` gives a new id — a pair of commands with the effect
  of relinking does not exist. Material for relinking BY CONTENT already lies in the DB
  (xxh3-128 in `ensure_media`).
- Found along the way and not fixed: `warp_prefetch.rs` (t17) fills the legacy field
  `automation` when `fx_auto` is empty, and the migration is not called in the tests — it has no curve
  at all, and it under-tests after the move of automation.

## Windows: the user's FFmpeg is found, or downloaded on a click (windows-build, 2026-10-26)

- **What hurt.** The loader knew only Linux SONAMEs and the unix `dlopen`; Windows has no
  "system FFmpeg" that `LoadLibrary` would find. The owner kept the rule "no FFmpeg build of
  our own" and asked for a download of gyan.dev's shared build (2026-10-22).
- **A pure search plan** (`src/libs/kt-ffmpeg/src/search.rs`) over an injected `Env`, with the
  planned OS's string rules, so the Windows plan is tested on Linux (t844, t845). On Windows
  FOLDERS are searched in a fixed order (chosen folder, `KINETREN_FFMPEG_DIR`, next to the exe,
  the download folder, `PATH` with winget's `Links` followed, scoop/winget/`C:\ffmpeg`); the
  order of folders beats the order of majors — the person's choice wins over a newer FFmpeg
  someone else put on `PATH`. Every rejected folder keeps its reason: a static build
  (`winget install Gyan.FFmpeg` is one), FFmpeg 9, a missing sibling DLL.
- **One folder, dependency order** (avutil → swresample → swscale → avcodec → avformat), by
  full path with `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS`, and
  `GetModuleFileNameW` must place every module in that folder: Windows binds an import by base
  name to whatever namesake is already loaded (t846, the real 8.1.2 build under wine with a
  decoy on PATH).
- **A failure is not cached, a success is** (t847): a person who just installed or located
  FFmpeg must not have to restart; opening media never re-walks PATH (only `rescan()` does).
- **The download is pinned** to `ffmpeg-8.1.2-full_build-shared.7z` with a SHA-256 in our
  source (t848): gyan.dev's "latest" was already FFmpeg 9, and the `.sha256` next to the
  archive on the same server proves nothing. The GitHub mirror is byte-identical. Only the DLLs
  and the licence are extracted, the folder appears whole (`.partial-<pid>` → rename).
- **Rejected:** shipping FFmpeg DLLs in the zip (the owner's rule; GPL duties);
  `SetDllDirectoryW` or editing the process `PATH` (process-global, changes how wgpu and cpal
  load their DLLs); the "latest" link; shelling out to curl/7-Zip.
- **Invariant 10 on Windows** is the PE import table: only Windows system DLLs, no `av*`/`sw*`,
  no mingw runtime (the guard in `release-build.sh`).

## FFmpeg 9 (ffmpeg-9, 2026-10-27)

- **What hurt.** FFmpeg 9.0 "Lei" (2026-08; 9.0.2 on 2026-09-18) bumped every library major
  (avutil 61, swresample 7, swscale 10, avcodec 63, avformat 63). A Linux system that moved to it
  opened no media; on Windows the folder winget and gyan.dev's "latest" give was refused.
- **Headers from the signed tarball, by a script** (`src/scripts/vendor-ffmpeg-headers.sh`,
  `vendor/ffmpeg-9/SOURCE`): the same tarball and hash the `ffmpeg-test` stage builds (distribution),
  so the types that compile `v9` and the libraries that test it are one file. 6–8 were copied by
  hand and have no record; not re-vendored (working modules).
- **One row, one module, an exhaustive dispatch.** `rescan_with` matched `_ => V6`: a major in the
  table without a module would have bound FFmpeg-6 layouts to another major's libraries — memory
  corruption, not an error. Now every major is named and anything else is an error; t862 compares
  each row of `search::MAJORS` with its module's `LIB*_VERSION_MAJOR`. The shared source compiled
  against 9 unchanged; a removed field would be handled in the version module, never by a runtime
  branch on the major.
- **The download is a ROOT** (`kt_dirs::ffmpeg_download_root`): every version folder in it is a
  candidate, newest first by numeric order (t864) — moving the pin to 9.0.2 must not take away the
  8.1.2 a person already downloaded; `.partial-<pid>` entries are never candidates, nothing is
  deleted. The FFmpeg window offers Download while the pin's folder is absent, whatever is loaded
  (t867), and a download over a loaded FFmpeg says "after a restart".
- **The pin moved to gyan.dev 9.0.2** (owner, 2026-10-26: "9.0.2, CI tests 9 only"): both URLs
  byte-identical, SHA-256 `4d2060a8…`; dist-check keeps the version and hash equal in
  `ffmpeg_setup.rs`, `kt-dirs`, `fetch-ffmpeg-win.sh` and `ci.yml` (t860).
- **Rejected:** migrating (renaming) an old download folder — a lie about its content; deleting
  it after a new download — its DLLs may be loaded, and nobody asked; a `dispatch!` macro over the
  enums — four majors are still readable as arms, and it would touch every call site; a generic
  "newest types for any major ≥ 6" — layouts differ between majors, that is why the modules exist.

## A locked sidecar is not a broken one (t872, 2026-10-27)

- **What hurt.** t640 died now and then with SIGBUS (signal 7) inside SQLite —
  `walIndexRecover` on the `reopen-media` thread, in `MediaIndexDb::open` — under load and on
  base code alike. The sidecar is open in several threads of one process at once (index worker,
  thumbnails, the reopen of a returned file, reel previews). Under load an opening outwaited its
  5 s busy timeout and got `database is locked`; `open` took ANY error for "broken" and deleted
  the main file under the live connections. The next opening created a new main file next to
  the OLD `-shm`; POSIX locks of one process do not conflict, so SQLite believed it was the
  first user and truncated that `-shm` — and a connection that still had it mapped read past its
  end. With the busy timeout cut to 1 ms the same chain showed as "disk I/O error" and lost
  records.
- **The rule.** Only a file that is not a database, is corrupt or has a foreign schema
  (`SQLITE_NOTADB`, `SQLITE_CORRUPT`, `SQLITE_ERROR` from our own statements) is recreated, and
  then with its `-wal` and `-shm` (a stale `-wal` would be replayed into the new file, a stale
  `-shm` is what gets truncated). Busy/locked, I/O and "cannot open" are returned to the caller
  as a cache miss — every caller already treats a DB error that way (rule "DB errors are cache
  errors"); the index worker tries to open again on its next task.
- **Rejected:** a longer busy timeout (only moves the threshold, and the delete-on-error path
  stays a loaded gun); one shared connection for the process (the threads are independent by
  design — a decoder per thread, invariant 5 — and a shared connection would serialise them).
- **Open end.** After the fix, one `finish.sh` run (whole workspace plus live scenarios on 32
  cores) still saw t640 and t795 re-render the reel on the second opening — a plain assertion,
  no SIGBUS; two further whole-workspace runs and three kt-app runs did not repeat it. The
  reel-preview job opened the sidecar with `.ok()` and lost its disk tier SILENTLY; it now logs
  the opening error (`reel preview: sidecar open failed: …`), so the next occurrence names its
  cause. The busy timeout is also set before the `journal_mode` pragma (hygiene: no statement
  runs without a busy handler — not shown to be the cause).

## Simultaneous openings of one sidecar (worktree-version-and-thumb-lock, 2026-11-01)

The "open end" of the section above closed. t640 went red on a QUIET machine (load ~7) with
`reel preview: sidecar open failed: sqlite: database is locked`.

- **Cause, measured** (a debug line in `MediaIndexDb::open`, the whole kt-app suite and a 12-thread
  test): every opening WROTE — `PRAGMA journal_mode=WAL` and the schema. The journal switch came back
  `SQLITE_BUSY` (extended code 5) in 204 µs, without the busy handler (SQLite refuses to wait where a
  wait could deadlock); on a NEW file twelve simultaneous openers had one to three fail after 5.7–6.2 s
  — the writers starved each other past the busy timeout. A project opening starts exactly such a
  crowd: the index worker, the thumbnail worker, the reel-preview job, the sources. The reel job's
  failure is a silent re-render (t640's "second open rendered the reel again").
- **The rule.** The SETUP of an opening is taken in turn per sidecar path inside the process
  (`open_gate`); WAL is read before it is set (it is a property of the file, only the creator writes
  it); the schema is created under `BEGIN IMMEDIATE` (the write lock up front, under the busy handler).
  An opening of a ready sidecar writes nothing; the returned connection is still the thread's own.
- **The lock is necessary:** with only read-before-set and IMMEDIATE, t1171 stayed red 4 of 4 — two
  first openers of a new file both switch it to WAL. Another process (kt-cli on the same project)
  is not covered by the lock and, on a ready sidecar, meets only reads.
- **Rejected:** a longer busy timeout (the journal BUSY does not wait at all); retrying on BUSY (hides
  the collision, still loses on a slow disk); one shared connection (rejected above — it serialises
  every thread's DB work).

## No sidecar lock across an fsync (sidecar-fsync-stall, 2026-11-03)

t1171, t640, t411 and t1413 went red only in the whole-workspace `finish.sh` run, and were green
alone in seconds.

- **Cause, measured.** The build machine's disks are rotational, and `/tmp` is on one of them.
  Under fsync write load, one opening round of a new sidecar took 137 s. Gate waiters do not fail;
  a SQLite lock held across the fsync does. Two such locks:
  - a WAL commit synced under the write lock (`synchronous=FULL`);
  - the LAST close checkpointed and synced under the EXCLUSIVE database lock every opening needs.

  The connection returned by `open` is dropped outside `open_gate`, so the next opener met the
  previous one's close. The waiters outwaited the 5 s busy timeout, and the cache missed:
  - t1171 `DatabaseBusy`;
  - t640 a re-rendered reel;
  - t411 a loudness measured again, unrounded, instead of read back at 1/100.
- **The rule.** Every opening sets `synchronous=NORMAL` and `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE`.
  The passive auto-checkpoint, which blocks nobody, folds the WAL in, and `-wal`/`-shm` stay after
  exit. What still syncs under a lock:
  - a new sidecar's first WAL header, inside the gate, so in-process openers wait, not fail;
  - the header of a WAL restarted after a full checkpoint, roughly once per 4 MB of writes. Only
    another writer waits on it, and a lost write is a cache miss.
- **The check (t1460).** A VFS shim stalls every fsync. Two threads open, write, read and close a
  ready sidecar. Results:
  - old code: the finish.sh `DatabaseBusy`;
  - either setting alone: red;
  - both: green with zero stalled syncs.
- **Rejected:**
  - a longer busy timeout (it does not outlast a 137 s fsync);
  - `synchronous=OFF` (checkpoints unsynced, so an OS crash can corrupt the file, and corruption
    found later than the opening would mean lasting misses);
  - moving the tests' temp files to tmpfs (it hides a stall a person's spinning disk has too).

## The download tells everything (ffmpeg-download-window-info, 2026-10-29)

The owner (kkt 2026-10-27): the download window showed too little — where from, how fast, how
long, where to. Two decisions on the downloader's side:

- **A step is a SNAPSHOT, not an event.** The background job keeps only its latest progress value
  (`BgJob` drops the rest by design, and it is shared with export and analysis), so each
  `DownloadProgress` carries everything: the mirror in use and its number, the bytes, the announced
  and the expected size, the unpacking count and the mirrors that already failed with their
  reasons. An event-style step would have needed an accumulating job for every background task.
- **A wrong announced size skips the mirror BEFORE its body.** A file of another length cannot have
  the pinned hash; the size is pinned next to the hash (`PINNED_SIZE`), so a mirror announcing
  another Content-Length fails at once with "announced A bytes, expected B" instead of after up to
  57 MB. Without Content-Length the hash stays the only test. t949.

## The video look-ahead fits the cache until it is read (video-prefetch-thrash, 2026-11-03)

The README diagnostics shot showed the 512 MB video cache full and a stream of "dropped before the
first read" on the showcase edit. Four causes, each found by measuring, not guessing (the full record
is the archived change `2026-11-03-video-prefetch-thrash`):

- **The window counted one frame per tick.** Half the budget divided by one frame of the largest
  decode quality ignored the stack of layers: one pass asked for 604 MB. The window is now walked
  frame by frame, nearest first, and cut at a whole frame within half the budget, every layer at
  its own decode size (`video_prefetch_wants`).
- **LRU ranked a prefetched frame by its insertion,** so the window's nearest frame — decoded
  first — went first. Each pass refreshes the window far → near (`BurstCache::refresh`).
- **Requests outlived the frames they were for.** Look-ahead the playhead passed and Playback
  requests for frames the preview had left stayed queued; Playback outranks the look-ahead, so a
  lagging decoder decoded frames nobody would read before the window ahead. Both are withdrawn; the
  window starts at the frame on screen (playhead minus latency) so the withdrawal never drops what
  the latency still has to show.
- **The counter called waste thrash.** Once nothing wanted was dropped, an eviction log during the
  shot showed every remaining unread drop was an entry the prefetch had stopped asking for (the
  window a seek left, frames the picture skipped). Thrash is now "dropped unread while the latest
  pass still wanted it"; the rest is `abandoned_evictions`, printed by `kt-cli probe`.

`kt-cli probe` plays the range with an infinitely fast decoder (`simulate_video_playback`, the same
pass the player runs) and prints the window against the cache: the first thing to run when the
panel reports thrash again.

## The decoder reads what it is asked, once (export-throughput, 2026-11-03)

Found by measuring the slow final render (export design, "The final render is pipelined"); the
showcase project reads seven VP8/VP9 files up to 3840×2160.

- **The RGBA conversion overruns the frame.** `sws_scale` of a 1080×1080 YUV420P picture to RGBA
  at its size wrote 32 bytes past the exact-size `Vec` — FFmpeg 6.1's x86 yuv2rgb converts in pixel
  blocks and its stride guard holds for every row but the last — into the next heap chunk's header:
  the showcase export died in three seconds with `malloc(): corrupted top size`, and any width off
  the block could corrupt the preview's heap the same way. The conversion now writes into
  `RGBA_TAIL_PAD` (256) spare bytes, cut off after it (`sws_to_rgba`); t1450 sweeps the widths
  (worst 56 bytes). Rejected: an aligned stride and a copy — a second pass over every frame.
- **A far forward read was decoded linearly.** `prepare_for` returned "the answer is already held"
  when the held frame was before the target and a deferred frame existed — without asking whether
  the target was before THAT frame. Past it, nothing sought: a two-minute jump in 4K decoded 3,733
  pictures for one event, and the preview did the same after a click far ahead. The exit now needs
  `target < pending_pts`, and every key of a span is decided (two events of one file can stand
  minutes apart in one span). t1453.
- **A span at several qualities decodes once** (`read_video_span_qualities`/`read_video_span_sizes`,
  a few `SwsContext`s per size): the showcase's sharp layer and its blurred backdrop read the same
  footage at two decode sizes. t1454.
- **One file read at two places gets two decoders in the export** (`FfmpegSource` cursors, at most
  two): a picture-in-picture of the same footage 7 s earlier, a reel 47 s apart — one decoder sought
  back and decoded a GOP of 4K for every frame (238 reopens). A run of keys (keys more than 2 s
  apart start a new one) goes to the decoder that reaches it by decoding on, else a fresh one, else
  the least recently used — a function of the requests. Decoded pictures for the showcase: 101,009
  → 9,190 (for 5,644 used). t1455. Not done: the preview's `MediaWorker` keeps one decoder per media
  and has the same ping-pong on such a project (a follow-up; its queue is its own design).
  **Superseded by decode-waste (2026-11-17)**: the 2 s gap and the fixed two decoders are gone (below).

## Every read of a file chooses its decoder per key (decode-waste, 2026-11-17)

Found-defects 712: the heavy showcase's 20–30 s decoded 12,289 pictures for 1,924 used (157 reopens),
the preview as many. Two causes. Most of it is each cut's lead-in from its keyframe (2.6–4.9 s GOPs
against 0.3–0.5 s cuts; every seek landed on the keyframe right before its target), which no decoder
order removes inside a stretch (the union of the walks: 8,609). The rest was decoders fighting over
places of one file: keys closer than 2 s were one run, so one decoder walked between two places and
sought back every chunk; three places thrashed two decoders; the least recently used decoder sent away
was often the next run's; a one-size span (strip, effect thumbnails, stream history, the export's
retry) sought only before its first key, and a frame always used the first decoder.

- `read_runs` is the one body of `read_video_frame`, `read_video_span` and `read_video_span_qualities`;
  a run goes on while its decoder, standing at the run's last key, is the nearest that reaches the next
  (`video_reach_from`). Rejected: a smaller gap (wrong for some speed); "seek whenever a keyframe lies
  between" (−2.5 % pictures, +20 % decoder rebuilds on the model).
- A fresh decoder only when none is free to go (each ahead of the key, read by this request, or wanted
  by a later key of it); else the least recently used free one, so a forward sweep keeps one decoder.
- Decoders per file by picture: two 4K pictures' pixels, 2..=4 (a third decoder for every file saved a
  little more and cost +0.8 GB on the showcase export, the size rule +0.3 GB).
- Measured: export 12,289 → 10,214 pictures, 157 → 120 reopens; preview ~10,300 → ~9,430; whole
  project 117,679 → 105,115; the export's bytes unchanged. t2880–t2884.
- Left (found-defects 720): the same GOPs are walked again by cuts far apart on the timeline (whole
  project: 31,469 would do); only kept lead-in pictures or proxies remove it.

## The live decoder (preview-throughput, 2026-11-04)

The measurements and the reasons are in `openspec/specs/video-plan/design.md`, "The preview keeps up".
What belongs here: `MediaWorker` serves a moment once at every size (D1), which took 3,844–5,413
pictures to about 756 on 12 s of the showcase; the look-ahead asks the first frame of a cut past its
bytes (D3); audio is read between the chunks of a span; while the CPU workers serve, the display
orders no decode (D5). Software decode is not the limit, so hardware decode was not taken up.

## Hardware functions are optional, the report outlives the driver (hw-encode-context)

`declare_api!` fails the whole load on one missing name, so the hardware context functions have a
second table: a trimmed FFmpeg still opens media and only loses the device candidates. The report
and the render window's list open each render node through `hw_trial`, in a throwaway process: the
tool that diagnoses a driver that faults must not fault with it, and the editor must not die because
a window was opened. Why, and what it does not cover: `openspec/specs/export/design.md`.

## A content serial is unique in the process (2026-11-06)

t1457 went red on the merged tree, 7 runs of 7, in a crate the change had not touched. On a clean third
engine the ring gave all six frames right; the engine that had already done an export gave five wrong,
and the first right. The ring was innocent. `UploadCache` keys a texture by the serial and the size,
and `plan_key` hashes the serial, while the serial restarted with every `BurstCache`. `hold_video` had
replaced a `get_video` whose misses advanced the shared counter, so the export's cache numbered
its frames exactly as the test's second cache did, and serial 2 named two pictures; before, the
numbers only happened to differ. Frame 0 stayed right because it is the same picture in both.

## A source with no end in the peak queue (test-stability, 2026-11-06)

A hung `cargo test` showed two `index-service` threads at 100 % of a core for 1 h 49 min, long after
their tests had ended.

- **Cause, proved by t1740 hanging on the old code.** A still says 1000 hours (R.67: an event of any
  length shows it) and answers every read at once with silence, and the pass reads as long as the source
  says: 168 million bursts. The tests of stills (t796c, t939) left it running. A person met the same:
  **one picture in a project held a core for hours, grew memory, and every file queued behind it never
  got its waveform.** A placeholder says the same, and a generator kind this build lacks is one.
- **The rule.** `kt_media::placeholder::NO_END` names that length. A source with no sound or with no end
  has an empty envelope, unread. The pass asks `stop` before every burst, and a stopped pass stores
  nothing, because a damaged header can promise hours of what is not there.


## One scheduler for background work (one-scheduler, 2026-11-09)

The services had a thread each, ten queue disciplines and seven timers at rest (the engine audit of 2026-11-08
§2b). They are lanes of `kt_time::sched` now: a producer's FIFO, one job at a time, so each keeps the
order its thread gave it; a pool of a quarter of the cores (3 to 6) keeps one worker for the person's
answers; a playing player and an export vote the visible and background classes paused (the owner's
"Yes", kkt-26.11.08 H15). Rejected: one priority queue of individual jobs — a service's own queue
already knows its order (thumbs LIFO, posters replaced by file, effect cells by generation).
Invariant 5: decoder owners stay threads; the thumbnail pump drops its open sources at the end of
each run, because the next run may land on another worker. A ready LRU stamps what each UI frame
drew and never evicts it (row 114). The class walk of every thread and timed wait, with each one's
new home, is in `openspec/changes/archive/2026-11-09-one-scheduler/design.md`.

## One memory ledger over the caches (memory-ledger, 2026-11-09)

- **Why one ledger:** ten keepers each picked a constant (decoded frames 512 + 64 MB, present memo 512,
  stream memo 256 or a quarter of the free memory, mix 64, per device upload 256, transient 128,
  readback 64, compute 1 GiB) and nobody saw the sum. `kt_time::mem` keeps per tenant kind the bytes
  held (atomics, any thread may report), the bases, the wants and the grants; growth comes from half
  of (available + growth held) — adding back what the ledger already holds keeps the budget from
  shrinking as the memos fill. The other half covers what is not counted: frames inside FFmpeg, the
  driver, an export's devices started later, other programs.
- **Order of value:** kept composites (a hit is one display pass), stream history (saves the codec,
  the rest of the chain runs), decoded frames (saves a decode). Taking back goes the other way, through
  hooks called after the lock and never for the asker (a keeper asks under its own lock).
- **Claims:** an export grants nothing above the bases while it runs, so it counts its devices on the
  room the preview gave back; holds are never touched.
- **The preview's decoders** were opened with libavcodec's automatic thread count, a thread per core;
  each frame thread keeps its own pictures, and the heavy showcase held 4.4 GB in 160 decoder threads
  six seconds in. They now take a render's rule (`memory::decode_threads`). Heavy showcase preview:
  peak 9.9 → 6.3 GB, 15.3 → 11.7 cores, 23 247 → 0 underrun frames, the same decode time a picture;
  his region: V-fps 38.1 (auto) against 39.4 (four).
- **Left:** the bases themselves (found-defects 330), the kept mix's cycle (331), `Inner::past`
  duplicates (335).

## The decoded-frame cache grows by the ledger (frames-cache-growth, 2026-11-10)

The owner's run (kkt-26.11.10 J4, found-defects 396): the frames cap stood at 576 MB for a whole run
while ~21 GB of growth budget was free, a loop evicted on every lap, and the preview quality changed
nothing — memory-ledger had given the kind a slot but no want, and every reader of the budget read the
configured constant.

- **The player's cache asks** (`BurstCache::want_video`): twice its look-ahead window (the window takes
  half the cap), or the loop region's frames plus an eighth plus the window, at the preview quality and
  decode step, rounded to 64 MiB, asked by the prefetch thread only when that moves
  (`size_frames_cache`). A cache that never asks keeps its base: the ledger has one want per kind.
- **The bound is read at use**: base + min(the kind's grant, its own want), from the ledger's atomics.
  The ledger tells keepers only of a shrink; a cap kept in the cache never saw a claim's growth come
  back (the first draft, caught by t2390). The shrink hook evicts at once; the asker evicts for its own
  lower want; holds and pins stay stronger.
- **Every reader reads the cap**: the look-ahead's half, the span room's half, the stream pacing's
  quarter (through `video_cap_reader`, a renderer build outliving the cap it was made with).
- Measured (release, 12 GB cgroup): his region's evictions 3.5–3.7 k → 0.85–1.3 k per 120 s; the heavy
  showcase loop at 640×360 OOM-killed on the base twice, kept whole from its fourth lap with the change.
  The class walk (MixStore row 331, bases row 330, the probe tool row 440) is in the archived change.

## The preview converts on a render's threads (gpu-throughput, archived 2026-11-14)

render-speed-no-card D2 left the preview's sources converting a span on the decoder's own thread only
because the count is read when a source opens. The split is by pictures, so the bytes do not move (t1765);
the preview now takes the render's count by the memory measured when the project opens (t2440), part of the
owner's "and the processor too" (kkt-26.11.11 L4).

## A replaced source: what the old one left (2026-11-15, t211 red at load ~25)

- **t211 was the test's, not the player's.** `replace_media` joins the old worker before it evicts the
  source's bursts, so the old source cannot write after the eviction. But the check read "burst 0 is
  absent" right after the call, while the new source's worker (woken by the same call) had already
  decoded burst 0 with ITS value: 2 of 30 red beside a busy run, every time holding 0.25 (the new
  source). The check is now "no burst holds the former value" over the whole range; 60 of 60 green
  under load, red when the eviction is taken out.
- **The class, walked**: every place a source is replaced or relinked goes through
  `MediaParts::replace_media` (the media-path sync, a returned file, a generator recreated); a value
  retune clears its cache on the worker itself (t663). Two holes were found:
  - the audio render thread took "a source changed" from the COUNT of material lengths, which a
    replacement keeps: the kept final mix of the former file went on replaying, and its material edges
    stayed (`SourceFacts::epoch` now, t2540 — audio-render);
  - the index asks every media once, at opening: a file away then never got its waveform after it
    came back. The return now asks the index again and makes the thumbnails forget their probe (t2541).
  The thumbnails themselves were not a hole: the filmstrip asks nothing of a file the watchdog has
  offline. Proxies do not exist in the program; there is no separate relink dialog (the media-path
  edit is the sync above).

## The decode reads the source's colour (source-colour-matrix, archived 2026-11-17)

Found-defects 697: every source was converted with swscale's default BT.601 limited, so a BT.709 HD
file (most cameras and phones) came back 12–14 levels off in reds and greens. The picture's tags,
else the stream's, else the players' rule (≥ 1280 wide or > 576 lines → BT.709, else BT.601; range
full only for `yuvj*`) now pick the matrix and range (`kt_ffmpeg::colour`). Swscale's own default
leaves the context untouched, so untagged SD and JPEG keep their former bytes (invariant 11); the
colour is part of the context key. The class walk (decode, stills, thumbnails, reel strips, posters,
GPU upload, export, generators, effects' own round trips) is in the change's design D4: the disk
tiers of decoded pixels move a version (`THUMB_PIXELS_VERSION` in the sidecar, `STRIP_ROW_VERSION`
3). Rejected: tags read once at open — a picture's own tag wins. Left open: primaries and transfer
are read, not converted (found-defects 724: BT.2020/HDR without gamut or tone mapping).

## The caches are files of one folder (project-cache-folder, 2026-11-24)

The owner, kkt-26.11.20 A14: "we will not have everything stored in one sqlite base but a subfolder in the project
folder with different caches, with the same preview cache". One folder per project folder, cyclic writing with a notice
(kkt-26.11.20b B2).

- **Why not SQLite.** Three defects were SQLite's locks, not ours: a lock taken for a broken file and deleted
  under another connection (SIGBUS, t872), the journal switch that answers BUSY at once (t1171), an fsync held
  under a lock for 137 s (t1460). Every one of them cost the WHOLE cache of a project. A file per entry that
  appears by a rename has no lock to wait for, and a broken one costs itself. What a database gave — rows found
  by a key — is the file system's own.
- **Why the content id and not the path.** Rows were keyed by the path string: a renamed project folder made
  every row a miss. The hash was computed anyway.
- **Why the folder drops and not each cache its own.** Four caches with four bounds each throw away their own
  oldest while another holds junk. One room, one order by value.
- **What must not come back:** a schema bump that wipes every media; a lock a lane waits for; a scan at open or at
  rest; a key that names the program's build.

**The class walk** (every file the program writes) is the change's D7. What was found by it and what the
implementation settled is its D10: the salt beside the key, the source hashes of the plugins' crates, reel
previews named per project because reel ids of two projects collide, room asked before an encoder's bytes.

**Found on the way:** a test binary that opens a folder wrote the registry into the user's data folder. The
library writes no row now; the program that shows the list does. A prerender whose segment is larger than the
folder's room lost its moments silently (the old 2 GiB store too): they are taken again in shorter segments.

## Copies of heavy sources (persistent-cache, archived 2026-11-25)

Why a copy holds the picture only, lies in QuickTime and is swapped by `adopt_picture`: the change's design, "Found while
building", with the class walk of found-defects 974 and the measurement (a dense edit of the heavy showcase 0.4–1.3 →
9–10 V-fps, resident 4.3–4.6 → 3.8 GB peak, on a software rasterizer and decoder).

## Sources decode on the card, with the processor's picture (device-decode-sources, 2026-11-25)

The full record is the archived change (D1–D11, the class walk, what was found while building). In short: H.264, HEVC, VP9 and
AV1 define their samples exactly, so a device's picture is copied into the layout the processor's decoder gives for this stream,
and no key names the decoder. A file is proven by its first keyframe on both, once per (identity, device) and process; a
driver that deviates later is found by `kt-cli probe … --decode-check`, not by the proof. The device is asked at the first
picture read. One device per process; a decoder's surfaces are a FIXED ledger kind under a bound of their own (a growing one is
granted nothing while a render lives). After spec-engine's review: the first file of a flavour is proven in a throwaway process
(a driver that faults would end the editor at every opening of the project), on Windows a mark on the disk stands for it; a
render's surfaces have a bound of their own and resting previews give theirs back on a refusal; a device that fails right after a
jump hands over at the jump (`sought`), a part that does not open never fails a read; a damaged picture is the processor's, because
it conceals and a device does what its driver does; the disk tier's segments share a proof by their coding. Refused: NV12 through swscale with the kind in the key (two frames per key), a device per
decoder, the surface straight into wgpu (the caches hold host frames), the device's own scaling (another filter).

## Background work goes on during play (background-during-play, archived 2026-12-09)

The owner (2026-12-06, kkt-26.12.05 H28): "we are caching even NOT AT REST". One-scheduler's playing vote paused
the visible and background classes for every play, so an analysis never finished until Stop. Now a play pauses nothing:
the play's PRESSURE does (`why::PRESSED`). The player raises it on its own signs of being short of time: a ring below a
third, an audio pass over 75 % of the time it covers (both judged per burst), and a skipped preview frame raised by the
app. It holds `PRESS_HOLD` (1 s) after the last sign and drops at a pause. The two classes run on a lowered pool
(`sched-low-*`: a quarter of the cores, 1 to 3; nice +10 and idle I/O, Windows' background mode). Every lane's long job
checks in between its steps (`checkpoint_here`, counted per lane), so a vote stops it within a step: a decoder between
packets, a thumbnail between open, decode and encode, a render between frames and blocks, an analysis per chunk. Copies
are held by the pressure and make on a lowered leaf. A lowered worker taking a play-path lock is recorded
(`note_play_lock`, t4535). Refused: a priority alone with no vote (a lowered thread still takes memory bandwidth and a
GL gate from a play short of time); pausing per lane (the pressure is the play's, not a lane's). The measurement
(release, plain and heavy showcase, `src/scripts/bg-play-measure.py`, `KT_BG_DURING_PLAY=0` as the "before") and its
verdict are D5 of `openspec/changes/archive/2026-12-09-background-during-play/design.md`: a play that keeps up finishes
the pending work within a second of play at no cost; a play short of time keeps the pressure up and its work waits, as
before.

## A folder the program removes is let go first (win-paths-folders, archived 2026-12-15)

Why: found-defects 1044 — Windows removes no file while a handle of the process holds it, Linux unlinks it. The cache
folder of an untitled project survived its first save until the next start's sweep: `carry` removed it while its owner
lock was open. In the program other lanes hold that folder at the moment of the first save (the disk tier, the heard
mix, a copy's source, the index's stores), so letting the lock go had to be the carry's own act, not the dropping of
one reference. The walk of every removal and of every rename over a file outside tests — where the handle already went
first, what is left to the system's answer, and found-defects 1047 found by it — is the archived change's design (D1 and
the class walks); the requirement is in the spec, its test t3838. The same change closed the Windows job's other reds of
paths and folders (found-defects 1042, 1043, 1045, 1046), all of the tests.

## Downloading the pinned FFmpeg build from inside the program (Windows) (ffmpeg-download-keep-first, archived 2026-12-20)

Why: found-defects 1047 — a Download that ended after the folder of its own version appeared in the download folder
removed that folder before it renamed the new one there. On Windows the removal is refused while another copy of the
program has the DLLs of that folder loaded, and it may already have taken the files no process loads; the rename then
failed on what stayed, and the window said only the system's words. The class of found-defects 1044, a removal that meets
a handle. The download removes no version folder now: one that is there when the unpacking ends stays whole, the
temporary folder goes, nothing is installed and the download answers "kept". The same change closed the class's second
member, found-defects 1250 — `remove_stale` took the files of another copy's download that stood still: a download holds
an owner lock from its first byte to its end, and a sweep takes a leftover only when that lock is free. Why "install
beside and take at the next start" was rejected, the words of the window, and the walk of the class are the archived
change's design (D1–D5); the requirement is in the spec, its tests t4802 and t4803.

## A folder the program removes is let go first (forgotten-cache-folder, archived 2026-12-20)

Why: found-defects 1049, left by the fix of 1044 — a lane that still held the untitled folder after the first save made
it again without an `owner`, and no sweep ever took it; and a removal the system still refused was met in silence. A
folder the program lets go makes nothing under its old name now — a write through it keeps nothing, an owner that would
write its own files is refused — the refusal is one record of the trace, and an untitled folder without an owner whose
name is an hour old is taken by the next start's sweep (found-defects 1251, found by the class walk). The walk of "a
folder forgotten while a lane still holds it" is the archived change's design (D1–D3); the requirement is in the spec,
its tests t4804–t4806.

## A probe's names are the caller's own (found-defects 1460, 2026-12-25)

Why: `Folder::open`'s write probe made its second name with `with_extension("ok")`, which REPLACES the
unique suffix — every process probed the same `.write-test.ok` in the folder. Two opens of one folder at
once (t3826's two writer children are the only test with two processes on one folder) could interleave:
the second `remove_file` found the file the first had taken, and the open of an EXISTING folder answered
`Os { code: 2, NotFound }` for a neighbour's probe — red once per about a hundred parallel runs
(CI 51679849054, and the row 1357 red of 2026-12-23 in the FFmpeg 9 job; row 1185's red under load was
probably the same meeting by another door). The first name carried the pid and a sequence; the second now
carries them too, and the probe touches only its own pair. t4842 makes the two children forget and open
one folder in a loop, so the probes meet hundreds of times: 5/5 red on the old probe, 5/5 green after.
The class walk of "a temporary name two callers may share" (`write`, `append`, `save_stamps`, `carry`,
`registry::edit`, `mark_unsynced`, kt-gpu's pipeline cache and seeds, kt-engine's still) found no second
member: every other temporary name already carries the pid, or the shared name is a lock or a final path
an atomic rename is meant to replace.
