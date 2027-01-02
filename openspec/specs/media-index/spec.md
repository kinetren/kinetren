# Media index and decode

## Purpose

Media sources and all their upkeep: the system FFmpeg through dlopen, ownership of the decoder by
one thread, the cache of bursts as the only truth about coverage, prefetch along the playback grid,
the media index (peaks, thumbnails, batch index, analysis) and the project's cache folder, and offline analysis of the material — so that
not a single UI gesture generates a decode on demand.

## Requirements

### Requirement: FFmpeg — system copy, loaded at runtime, the binary is not linked with libav*
Decoding and muxing SHALL go through libavcodec/libavformat of FFmpeg majors 6/7/8/9, INSTALLED on the
user's machine and loaded at runtime on first use: the major is determined by
`avcodec_version()`, the struct types are taken from the version module (bindgen over the
vendored headers, generated for the target platform). The table of library majors per release
MUST equal the `LIB*_VERSION_MAJOR` constants of that release's vendored headers. The binary MUST NOT link against libav* and
MUST NOT bring its own FFmpeg build, plugins or an external `ffmpeg` binary at runtime. One
executable works on systems with any of the supported majors and uses all
hardware acceleration of the FFmpeg installed on the machine.

On Linux the libraries SHALL be opened by SONAME (`libavcodec.so.63/62/61/60` …) from the newer
majors to the older ones; the consistency of the set is ensured by `ld.so` via NEEDED. If
`KINETREN_FFMPEG_DIR` is set, its directory is tried FIRST on both OSes: the set is loaded from there by
full paths in dependency order (below), and if the directory lacks a complete set, it is listed in the report as
rejected, and the search goes on by the usual path.

On Windows there is no system FFmpeg, so the loader SHALL search for a DIRECTORY with a complete set of
`avutil-N.dll`, `swresample-N.dll`, `swscale-N.dll`, `avcodec-N.dll`, `avformat-N.dll`
of one major (9: 61/7/10/63/63; 8: 60/6/9/62/62; 7: 59/5/8/61/61; 6: 58/4/7/60/60) in a fixed order:
(1) the directory chosen by the user (saved in the settings); (2) `KINETREN_FFMPEG_DIR`;
(3) `ffmpeg\` and `ffmpeg\bin\` next to the executable; (4) Kinetren's own download directory
(the folder of the current pin first, then the folders of earlier pins, newest version first);
(5) the `PATH` directories where such a set lies — and if a `PATH` directory holds only an `ffmpeg.exe`
that is a link (winget `Links`), the directory of its target; (6) known install locations
(scoop `ffmpeg-shared`, winget packages `Gyan.FFmpeg.Shared` and
`BtbN.FFmpeg.*Shared*`, `C:\ffmpeg\bin`, `%ProgramFiles%\ffmpeg\bin`). The order of directories
matters more than the major: the user's choice beats a newer major elsewhere. Inside a
directory the majors are tried from 9 down to 6. All five libraries MUST be loaded by the FULL path from ONE
directory in dependency order (avutil → swresample → swscale → avcodec → avformat),
so that the imports bind to the modules already loaded from this directory, and not to a same-named
DLL from another place on `PATH`; after loading, each module MUST be found in the chosen
directory, otherwise the set is rejected.

A failed load MUST NOT be remembered until the end of the process: the next attempt after an
explicit "rescan" (or after an installation/download) searches again; a successful load
is remembered forever. A directory holding only a major newer than the table (FFmpeg 10 =
avcodec 64) is rejected with that release named as not supported yet.
Why: a direct requirement of the owner ("no FFmpeg build of its own and no plugins");
linking tied the binary to the major of the build machine (`libavcodec.so.60: cannot open shared
object file` on a system with FFmpeg 7). On Windows `LoadLibrary` by a bare name will not find a
system FFmpeg — there is none there, and DLLs of different programs on `PATH` are easily mixed
("DLL hell"): the Windows loader matches dependencies by base name, so `avcodec`
from one directory would bind to the `avutil` of the same major version but a foreign minor one from
another. winget puts into `PATH` not the package directory but a link to `ffmpeg.exe`, and without
resolving it the DLLs next to it cannot be found. A remembered error would require a restart after
installing FFmpeg — exactly at the moment when the user has just done what they were asked to do.
FFmpeg 9 (2026-08) bumped every library major, so a loader without its row opened no media
on a system that had moved to it, and refused what gyan.dev's "latest" and winget give (ffmpeg-9).

#### Scenario: Source conformance on real fixtures
- **WHEN** a FLAC/AAC/H.264/VP9/muxed file is opened
- **THEN** a burst after seek equals the decode from zero byte-for-byte (lossless), 44.1 kHz gives the correct length at 48 kHz, backward seek of H.264 and seek of VP9 are deterministic, the keyframe index and the quality ladder work
- **TEST** t10 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: Span decode equals per-frame decode and does not recreate the decoder
- **WHEN** the key grid is read by one forward pass
- **THEN** each key is closed by a frame, the frames are byte-for-byte equal to frame-by-frame reading, reopens ≤ 1, each frame is decoded once; frame choice with mismatched grids is floor and only floor
- **TEST** t21, t112 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: I/O counters are live
- **WHEN** a file is opened and read
- **THEN** opens/packet_reads grow — the performance panel shows no dead zeros
- **TEST** t37 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: The muxer does not drop frames (container: capability `export`)
- **WHEN** 60 frames are exported through libx264 with send-retry on EAGAIN
- **THEN** the file ACTUALLY contains 60 frames, counted by our own decoder
- **TEST** t33 (`src/libs/kt-engine/tests/export_options.rs`)

#### Scenario: The release binary is not linked with libav*
- **WHEN** the release tarball (Linux) or zip (Windows) is built
- **THEN** on Linux `ldd … | grep -c libav` gives 0; on Windows the PE import table of `kinetren.exe` and `kt-cli.exe` names no `av*`/`sw*` DLL and no mingw runtime DLL (`libgcc_s*`, `libstdc++*`, `libwinpthread*`); otherwise the build is rejected
- **TEST** guard in `src/scripts/release-build.sh` (the rule of invariant 10 of the root AGENTS.md)

#### Scenario: The search order on Windows and the DLL names by major
- **WHEN** the search plan is built over substituted environment and file system: the chosen directory, the variable, the directory next to the exe, the download directory, a `PATH` of three directories, known locations; a complete set 9 lies in a known location, a complete set 7 — in the chosen directory
- **THEN** the user's directory with major 7 is chosen; the names of the five DLLs of each major (9, 8, 7, 6) match the table of the requirement; the loading order inside the set is avutil, swresample, swscale, avcodec, avformat; the plan function is pure and checked on any OS
- **TEST** t844 (`src/libs/kt-ffmpeg/tests/loader_plan.rs`)

#### Scenario: Rejected directories are named with a reason; a winget link is resolved
- **WHEN** `PATH` contains: a directory with a static `ffmpeg.exe` without DLLs; the `WinGet\Links` directory with an `ffmpeg.exe` link to a package where a complete set 8 lies; a directory with `avcodec-64.dll` (FFmpeg 10); a directory where `avcodec-63.dll` is present but `avutil-61.dll` is not
- **THEN** the directory of the link's target is chosen; the report lists each rejected directory with a reason ("static build — no DLLs", "FFmpeg 10 (avcodec 64) is not supported yet", "FFmpeg 9: no avutil-61.dll")
- **TEST** t845 (`src/libs/kt-ffmpeg/tests/loader_plan.rs`)

#### Scenario: The set is loaded from one directory (Windows)
- **WHEN** on Windows (or under wine) the pinned gyan.dev 9.0.2 build is loaded from a directory, and a directory with a different `avutil-61.dll` stands earlier in `PATH`
- **THEN** the load succeeds, `avcodec_version()` gives major 63, and the path of each of the five modules lies in the chosen directory; without the pinned build on the machine the test is skipped with a named reason
- **TEST** t846 (`src/libs/kt-ffmpeg/tests/loader_windows.rs`)

#### Scenario: A failure is not remembered, success is remembered forever
- **WHEN** the first load runs with an empty list of directories, then a directory with a complete set is added and a rescan is called, then the rescan is called again
- **THEN** the first load is an error with the search report; the second is a success; the third returns the same loaded set, without opening the libraries again
- **TEST** t847 (`src/libs/kt-ffmpeg/tests/loader_plan.rs`)

#### Scenario: The table of majors equals the vendored headers
- **WHEN** the table of library majors is compared with the `LIBAVUTIL/LIBSWRESAMPLE/LIBSWSCALE/LIBAVCODEC/LIBAVFORMAT_VERSION_MAJOR` constants of each version module (6, 7, 8, 9), and the version modules are counted against the table rows
- **THEN** every row equals its module's constants (9: 61/7/10/63/63), there is a module for every row and a row for every module; the check needs no FFmpeg on the machine
- **TEST** t862 (`src/libs/kt-ffmpeg/tests/loader_plan.rs`)

#### Scenario: The Linux plan knows FFmpeg 9
- **WHEN** the Linux plan is built with the system search on and `KINETREN_FFMPEG_DIR` unset; then with `KINETREN_FFMPEG_DIR` naming a directory with `libavutil.so.61`, `libswresample.so.7`, `libswscale.so.10`, `libavcodec.so.63`, `libavformat.so.63`; then a directory holding `libavcodec.so.63` without `libavutil.so.61`
- **THEN** the system candidates are asked by SONAME for 9, 8, 7, 6 in that order (`libavcodec.so.63` first); the directory is the first candidate and is accepted as FFmpeg 9; the incomplete one is rejected as "FFmpeg 9: no libavutil.so.61" and the system candidates follow it
- **TEST** t863 (`src/libs/kt-ffmpeg/tests/loader_plan.rs`)

### Requirement: Source contract — audio 48 kHz/2ch f32 by bursts, frame at exactly the requested quality
Any `MediaSource` SHALL deliver audio only as 48 kHz stereo f32 interleaved in exactly
1024 frames per burst, where the burst idx covers the samples [idx·1024, (idx+1)·1024) from the start of the stream;
the conversion of formats happens INSIDE the source. The video frame SHALL be exactly the requested
Quality (the composite discards someone else's size); the requested Quality is computed by the layer geometry
(capability `video-plan`), and not by the consumer from the raster of the project. `info()` SHALL report
the pixel aspect ratio (SAR, default 1:1) and the frame kind = native × SAR; all conforming,
thumbnails and "Max (by sources)" are computed from the kind. A source without sound SHALL answer
`has_audio: false` AND `Ok(silence)`, and not `Err`. The parsing of pseudo-paths (`synth:`, `gen:`) SHALL
live only in the factory and be case-insensitive; a broken pseudo-path is an honest error, it does not go to
FFmpeg.
Why: no consumer should see the sample rate of a file (a defect of the old engine —
hiss in slowed&reverb); an `Err` "no sound" turned into false underruns through the negative cache of the
worker; two parsings of `synth:` diverged by case; two files with identical pixels and
different SAR gave byte-for-byte one frame — anamorphic was inexpressible.

#### Scenario: Sample-accurate bursts
- **WHEN** the source is read out of order and in sequence
- **THEN** the results match byte-for-byte
- **TEST** t10 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: The pixel aspect ratio reaches the kind of the frame
- **WHEN** two 640×480 files with identical pixels and SAR 1:1 / 2:1; a synthetic source with `sar`
- **THEN** `info()` returns different kinds (4:3 and 8:3), the conform frames differ, the synthetic without FFmpeg carries the same field
- **TEST** t711 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`), t711b (`src/libs/kt-media/src/synthetic.rs`)

#### Scenario: The retune predicate matches the retune itself
- **WHEN** the factory answers whether the source can `retune`
- **THEN** the answer exactly matches the behaviour of `MediaSource::retune` (a file — never, a generator — yes)
- **TEST** t499 (`src/libs/kt-media/src/factory.rs`)

#### Scenario: Test sources are honest about what they measure
- **WHEN** a test asserts "zero decodes" or "zoom sharpness"
- **THEN** "zero decodes" is measured by the counters of `SyntheticSource`, and sharpness — only on `CheckerSource` with a real native size and box minification (the synthetic native is fictitious)
- **TEST** t13 (`src/libs/kt-engine/tests/viewport.rs`), t315 (`src/libs/kt-engine/tests/decode_sharpness.rs`, capability `video-plan`)

### Requirement: Live playback goes through the MediaWorker priority queue
One thread SHALL own the decoder instance (`&mut self`). Playback and prefetch MUST NOT touch the
decoder directly — only by requests into the queue with priorities
Playback > NearPrefetch > FarPrefetch > Thumbnail and generation cancellation; at equal priority
requests FORWARD from the decoder's cursor are served, backward — when forward is empty; a key is served
no more than once per submission; what is already in the cache is not decoded. Playback MUST NOT block
on decode: no data by the deadline → silence/last frame + an underrun flag.
Playback audio MUST NOT starve behind the video of the same worker: after a jump (seek) into
a file of any length, the first audio bursts with Playback priority SHALL be served before the
video requests (Playback video — not before the audio of the same deadline, video prefetch — only
when there are no Playback/NearPrefetch audio requests), and one video frame MUST NOT hold the thread
for longer than one audio burst without checking the queue; after the pre-roll the underruns SHALL be
zero, while the source is read faster than real time.
Why: the old engine shared one decoder between prefetch and playback through a mutex and drove it with
seeks (defect h), and one puller thread drew both audio and video — slow video decode starved the sound (defect l). R.63: by the flight log of paintitblack every jump into a file of 870 s
(H.264 1080p) gave 1–6 s of total silence (u≈48 000 frames/s at a render cost of 2 % of real
time) — that is, defect l came back in other clothes: the sound waited for the video.

#### Scenario: Scheduler — priority, cancellation, deduplication, direction
- **WHEN** the queue is clogged with a distant prefetch and a Playback arrives; the generation is bumped; one key is queued twice; equal priorities on both sides of the cursor
- **THEN** Playback is served within the first three; the stale generation is dropped; the key is served once; requests forward from the cursor come first; the prefetch pass is idempotent
- **TEST** t9 (`src/libs/kt-engine/tests/scheduler.rs`)

#### Scenario: Sequential grid without a decode storm
- **WHEN** 90 grid frames are ordered in a row, then again over a warm cache; audio and video alternate
- **THEN** zero backward reads, each frame is decoded no more than once, the warm repeat — zero decodes, the audio and video cursors do not zigzag past each other
- **TEST** t21 (`src/libs/kt-engine/tests/video_span.rs`)

#### Scenario: The video cache does not stand under a stream of Playback requests
- **WHEN** a "slow 4K" plus constant Playback singletons of the current frame and NearPrefetch passes
- **THEN** the span top-up runs OVER the priorities (the Playback key becomes the start of the span), the coverage grows continuously to the end, each frame is decoded once; a key beyond EOF is decoded at most once (negative cache)
- **TEST** t27 (`src/libs/kt-engine/tests/video_stall.rs`)

#### Scenario: The worker inserts coverage as a strip along the grid step
- **WHEN** 30 frames are ordered along the grid
- **THEN** the coverage is one continuous run [0, n·step)
- **TEST** t28 (`src/libs/kt-engine/tests/video_stall.rs`)

#### Scenario: Retuning a source is not a request
- **WHEN** a source is retuned in the middle of seeks (a drag of a generator parameter)
- **THEN** the retune is not subject to generation cancellation, is applied first, and its source's cache is cleaned by the SAME worker thread — not a single frame of the old parameters remains
- **TEST** t501 (`src/libs/kt-engine/tests/scheduler.rs`)

#### Scenario: A jump into a long file — the sound does not wait for the video
- **WHEN** a source with slow video (a frame costlier than an audio burst) and a length ≥ 300 s; the player jumps to its tail and to the middle several times in a row, the window video prefetch is enabled
- **THEN** the first audio bursts after each jump are served before any video frame, the underruns after the pre-roll are zero (on the former code — thousands of frames), while the video catches up without dropping grid frames; in a live window on `kt-untitled-review-870s.mp4` after a jump to 817 s the flight log contains no SNAP with `u` > 0 after the first second
- **TEST** t758 (`src/libs/kt-engine/tests/video_stall.rs`), live scenario `src/scripts/live/seekjump.py`

### Requirement: The offline path opens its own short-lived source under three conditions
The index service, offline analysis, the thumbnail and effect-cell lanes, export and kt-cli MAY open
THEIR OWN instance of the source,
bypassing the queue, only if all three conditions are met: the source is shared with nobody, the pace
is not promised (nobody waits for real time from it), the task is finite and cancellable. A violation of
any — back to the queue. A finite task SHALL be built on a frame with progress, pause,
cancellation and stopping of the thread by `Drop`; the service SHALL be one thread with a queue, die together
with its owner and publish errors (once per address).
Why: the former formulation "all clients go through the queue" was untrue; the index service
raised a new thread on every call (three per project, writing into orphaned `Arc`s), and four
`let _ =` were silent about the index not being built — a person saw placeholders without a single word.

#### Scenario: The text of the rule and the feasibility of its conditions
- **WHEN** invariant 5 of the root AGENTS.md is read by the guard
- **THEN** it names "Live playback", "Offline path", "is not shared", "does not promise a pace", "finite and cancellable"; the task has a `Drop`, the index service has a `Drop`
- **TEST** t422 (`src/libs/kt-engine/tests/offline_sources.rs`)

#### Scenario: Frame of a finite task
- **WHEN** a task sends progress, it is paused, cancelled, or forgotten
- **THEN** progress and the result arrive, pause holds, cancel stops and releases the pause, `Drop` stops the thread
- **TEST** t398, t398b (`src/apps/kt-app/src/bg.rs`)

#### Scenario: The index service — queue, death with its owner, descriptive errors
- **WHEN** two jobs are queued in a row; a file does not open; the owner drops the service
- **THEN** both are served; an error with the file address is published exactly once; after `Drop` the next job is not served
- **TEST** t399, t400 (`src/apps/kt-app/src/util.rs`)

### Requirement: The burst cache is the only truth about coverage
The warmth bars SHALL be built only from `coverage()` of the cache itself — an interval set,
maintained on insert/evict, without parallel bookkeeping — and, for what plays without work, from
the two stores that hold the final products: the executor's present memo and the audio render
thread's final-mix store (capabilities `video-plan`, `audio-render`). Quality SHALL be part of the
key (the audio key has no quality); a quality with a different size MUST NOT satisfy the request.
The cache stores PRE-FX data only (`BurstKind` is `Audio | Video{quality}`). A composite's result is
kept by the executor's present memo, a stream stage's history by its stream memo (capability
`video-plan`), and the final mix by the audio render thread (`audio-render`); none of them is in the
burst cache.
Pin (the head of the loop region) excludes records from eviction, but not from coverage. The probe `contains`
MUST NOT touch the LRU and the epoch. Records evicted or overwritten before the first read
SHALL be counted by a separate counter (no-read drops).
Why: the old ms buckets of coverage lied in four ways (defect g); a probe-without-read that
refreshed the LRU evicted what had been honestly read; the "dead zeros" of the v1 performance panel.
"FX is cheaper than decode" did not hold for a simulated device on a nested reel (kkt-26.11.07b).

#### Scenario: Eviction shrinks coverage exactly, quality does not cross-satisfy
- **WHEN** records are evicted; another quality is requested; the cache does not mutate
- **THEN** coverage decreases exactly by the dropped records; another quality is a miss; the epoch changes only on mutation
- **TEST** t8 (`src/libs/kt-engine/tests/audio_engine.rs`)

#### Scenario: The head of the loop region is pinned
- **WHEN** a loop region plays with a warm cache
- **THEN** the wrap is sample-continuous, the head of the region is not evicted, there are no misses
- **TEST** t14 (`src/libs/kt-engine/tests/audio_engine.rs`)

#### Scenario: A probe does not touch the LRU and the epoch
- **WHEN** `contains` is called for records, and then an insert evicts
- **THEN** the epoch has not changed, the oldest by the REAL recency is evicted (the honestly read one survives)
- **TEST** t27 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: Video coverage by ranges
- **WHEN** spans [pts, pts+step) are inserted and one is evicted
- **THEN** the strips merge into one; eviction removes exactly its own span; the interval-set operations are correct at the boundaries
- **TEST** t28 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: No-read drops are counted separately
- **WHEN** an unread record is evicted; a read record is evicted; an unread key is overwritten
- **THEN** the counter grows in the first and third cases and does not grow in the second
- **TEST** t37 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: Source invalidation is not linear over the cache
- **WHEN** `invalidate_source` is called on every edit of a parameter
- **THEN** only the index of ITS OWN source is scanned
- **TEST** t497 (`src/libs/kt-cache/src/lib.rs`)

### Requirement: Prefetch is idempotent, computes keys on the playback grid, and order ⊇ read
Prefetch SHALL be a loop without state between ticks: wanted (lookahead from the playhead, the visible
range, the head of the loop region) MINUS coverage → submit. The keys SHALL match the
playback grid. The wanted set SHALL cover everything the render reads in this window,
including the warp path and the raw reverse path; overlapping and touching ranges of one
media SHALL be collapsed into one request.
Why: the old prefetch ran on its own grid of 10/12 fps and filled the cache with keys that
playback did not ask for (defect i); an order that diverged from the read is an eternal cache miss; 885 micro-events
on one frame gave 885 coverage requests under the mutex on every pass.

#### Scenario: Wanted covers consumption on a slowed clip
- **WHEN** random jumps over a slowed clip; the warm-up is strictly by wanted; the end of the clip
- **THEN** each read burst enters wanted; the warm render is byte-for-byte equal to the cold one without misses; the tail does not fall into silence
- **TEST** t17 (`src/libs/kt-engine/tests/warp_prefetch.rs`)

#### Scenario: The raw reverse path warms with its own window
- **WHEN** the transport moves backward and the render reads linearly, without warp
- **THEN** the Playback prefetch computes wanted with the raw window; the warp window does not cover the same bursts (otherwise the test guards nothing)
- **TEST** t285 (`src/libs/kt-engine/tests/warp_prefetch.rs`)

#### Scenario: Micro-events — one order
- **WHEN** 400 events of 90 ticks each, end to end, read one frame of the source
- **THEN** wanted contains exactly one range
- **TEST** t287 (`src/libs/kt-engine/tests/scheduler.rs`)

### Requirement: Timeline scroll/zoom does not generate decode requests
Waveforms SHALL be read from the peak pyramid (memory/DB), thumbnails — from the strip in the media index,
warmth bars — from the coverage of the cache; while there is no index — placeholders. The keys of the thumbnails SHALL
be quantized from the ZERO OF THE FILE (the common cache of the bin and the timeline). Everything the thumbnail worker may "fail to get"
(the duration, decoding of a key) SHALL publish the failure, so that a repeated request is not queued; the thumbnail sources are kept in an LRU, and not reset wholesale.
Why: the scroll/zoom of the old editor produced a storm of decodes (defect m); without negative caches the
storm of FFmpeg opens reached 1.6k/s while the mouse moved; quantization from `source_in` gave a double
decode and a bloated DB.

#### Scenario: The viewport black — zero accesses to the source
- **WHEN** 500 redraws of random viewports over a finished pyramid and a warm cache
- **THEN** the counter of source reads has not moved
- **TEST** t13 (`src/libs/kt-engine/tests/viewport.rs`)

#### Scenario: The peak pyramid is exact and survives reopening
- **WHEN** the pyramid is built and the project is opened again
- **THEN** the levels equal the naive recomputation; the repeated opening reads the entries without decode
- **TEST** t15 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: Peaks without a DB and thumbnails for media added later
- **WHEN** the project is unnamed (no DB); media is added after the service has started
- **THEN** the pyramid is built anyway; the thumbnail of the new media appears
- **TEST** t23 (`src/apps/kt-app/src/util.rs`)

#### Scenario: A source with no sound or no end has no envelope, and holds nothing up
- **WHEN** a still stands in the index queue before a sound file; separately — a placeholder is measured
- **THEN** the file behind it gets its peaks, the still gets an empty envelope, and neither is read: both say "practically infinite", 1000 hours, and answer every read at once
- **TEST** t1740 (`src/apps/kt-app/src/util.rs`), t1742 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: A peak pass stops when it is told to
- **WHEN** the stop is asked before each burst and says yes after ten
- **THEN** ten bursts are read, and nothing of the pass reaches the media index
- **TEST** t1741 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: Negative thumbnail caches
- **WHEN** the duration or the thumbnail of unknown media cannot be obtained
- **THEN** the failure is published once, repeated `request` calls are no-ops; `invalidate_media` resets both caches
- **TEST** t69 (`src/apps/kt-app/src/thumbs.rs`)

#### Scenario: The nearest thumbnail within tolerance
- **WHEN** a bin scrub asks for a moment between the thumbnails of the filmstrip
- **THEN** the nearest within tolerance is returned (an exact one takes priority), outside tolerance — None, someone else's media is not visible
- **TEST** t70 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: The LRU of thumbnail sources and unified keys
- **WHEN** there are more sources than the capacity; the bin and the timeline ask for one moment of a file
- **THEN** exactly the oldest is evicted, an access moves an entry to the tail; the key is one for both
- **TEST** t71, t62 (`src/apps/kt-app/src/thumbs.rs`)

### Requirement: A missing source is a placeholder; returning means swapping on the fly
An unavailable file SHALL get a `PlaceholderSource` — an ordinary `MediaSource` in an ordinary
worker: a dark deterministic frame with the file name, silence, a duration of "practically
infinite", with no frame grid of its own. The project opens and plays, each missing file
is named separately; the render goes on with a warning before and a summary after. A returned file SHALL
be substituted on the fly: shut down the worker → evict its frames from the cache → raise a new one; the position and the cache
of the other sources are not touched; the native size of the new file recomputes the decode step. Adding
media to the project MUST NOT silently turn a typo into a stub.
Why: a file that did not open used to drop out of the list, and the preview hung in "Loading" forever;
invalidation before stopping the worker allowed it to write a stub frame back after the cleanup.

#### Scenario: The stub frame is deterministic and captioned
- **WHEN** the stub is read twice, at different times, with a non-ASCII name
- **THEN** the bytes are identical, do not depend on time, the caption is visible, different names give different frames, non-ASCII → "?", the audio is silence, the duration > 1000 h
- **TEST** t208 (`src/libs/kt-media/src/placeholder.rs`)

#### Scenario: A project with missing sources opens
- **WHEN** two files of the project are absent
- **THEN** the project is open, each is named in the notifications, the preview is filled with stubs
- **TEST** t209 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The render with stubs goes on
- **WHEN** the project has an unavailable source
- **THEN** the settings window warns before the start, the export goes on, the summary says how many stubs and lost layers there are
- **TEST** t210 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A returned file replaces the stub
- **WHEN** the file has appeared on the disk
- **THEN** the source is substituted without reopening the project, no frame of the old source is left in the cache (what is there right after the swap may already be the new source's), the new one fills the cache with its own values
- **TEST** t211 (`src/libs/kt-engine/tests/player_dynamic.rs`, `src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A returned file gets its waveform
- **WHEN** a project opens with an audio file away (it gets a placeholder and the index errs on it), and the file comes back to its place
- **THEN** once the placeholder is replaced the index is asked again and the returned file's waveform is built
- **TEST** t2541 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The return of a file changes the decode step
- **WHEN** a file with a native margin under a zooming chain takes the place of the stub
- **THEN** the decode quality of the clip has grown, the bars and the prefetch already ask for it
- **TEST** t316 (`src/libs/kt-engine/tests/player_dynamic.rs`)

### Requirement: Sync by sound — by peak pyramid, sign is correct, refusal instead of a guess
The offset of two records SHALL be computed on the peak pyramid (without decode) over the positive part of the first
difference of the envelope; a positive lag = "B later", swapping the arguments gives a minus of the same
offset; below the confidence threshold (0.30) — a refusal, not zero. The command SHALL only move (not trim,
not link), compute the material by the single rule "event ↔ material" (reverse), and alignment
that leads beyond the start of the project is to be rejected, not pressed to zero. Refusals are named by
different reasons; the event's menu item and the main menu item share one body.
Why: a lost sign spreads the tracks twice as far apart; "offset 0" is indistinguishable from "they already match";
a value pressed to zero looks synchronized, while the materials are out of step.

#### Scenario: The offset is found for different microphones, the sign is right, the unrelated is rejected
- **WHEN** recordings with different frequency response and noise; the arguments are swapped; the recordings are unrelated or pure noise
- **THEN** the offset is within the tolerance of a pyramid block and on the precision grid; the sign inverts, the tie-break is deterministic; a refusal or low confidence
- **TEST** t413, t414, t415 (`src/libs/kt-media/tests/sync.rs`)

#### Scenario: The command aligns the material, only moves, refuses past zero
- **WHEN** B enters the material from another point; B is reversed; the alignment leads beyond the start
- **THEN** the moment of the real world coincides for A and B, a repeat — "already aligned"; duration/source_in/link/track are untouched; `OutOfRange` instead of a clamp
- **TEST** t416, t417, t417b (`src/libs/kt-model/tests/sync_ops.rs`)

#### Scenario: Refusals aloud and one body
- **WHEN** not exactly two events are selected; there are no pyramids yet; the item is called from the event's menu and from the main menu
- **THEN** the reasons differ and are named; the function body is one for the application
- **TEST** t418, t419 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: Offline loudness and sync analysis — one job, dedup, negative cache
Analysis of the material (loudness, synchronization) SHALL run as no more than one task at a time,
the queue deduplicates requests, a failure is remembered and is NOT reordered by itself (a repeat — only
on a direct request). A hint, a hover, a window MUST NOT queue a request; while it has not been measured, this is
said so. `is_running` is held by a live task, not by an open window. A result for a
stale revision or for vanished media MUST NOT be applied. The loudness of a source SHALL
be computed on a pass of the pyramid and read from the DB on a repeated run.
Why: analysis reads files whole — three at once would take the disk away from playback; eternal
hammering at an unavailable file; running the mouse over the bin would mean decoding dozens of files; a window
left after the finish would heat the system; a second pass for the sake of LUFS — minutes on an hour-long
source. Ducking left the list of tasks together with the snapshot (R.65): the live sidechain does not need offline
analysis at all, it is computed in the audio-render thread as an ordinary node.

#### Scenario: Gate, deduplication, negative cache, cancellation
- **WHEN** a duplicate and a second task are queued; a task fails; everything is cancelled
- **THEN** the duplicate is not in the queue, one is in progress; the refusal is remembered, does not repeat itself, on request — yes; cancellation clears the queue and the current one, `is_running` goes out
- **TEST** t408, t409, t410 (`src/apps/kt-app/src/analysis.rs`)

#### Scenario: Loudness on the pyramid's pass and from the DB
- **WHEN** the file is indexed; the service starts a second time with the same DB
- **THEN** LUFS/dBTP were computed on the same pass; the second start gives the same number without decode; the synthetic is not measured
- **TEST** t411 (`src/apps/kt-app/src/util.rs`)

#### Scenario: The hint shows and does not order
- **WHEN** the mouse moves over the cards of the bin
- **THEN** a known loudness is shown, an unknown one is labelled "not measured", the number of analysis requests is zero
- **TEST** t412 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The ducking task no longer exists
- **WHEN** the list of background analyses and the sources of kt-app are scanned for an order of ducking
- **THEN** no ducking task exists in the queue, the interface frame does not wait for it, and the loudness and sync work as before
- **TEST** t774 (`src/apps/kt-app/src/analysis.rs`)

### Requirement: A single picture — a source with a frame at any duration; a missing one — a placeholder, not "Loading…"
A single image file (JPEG, PNG — including PNG with alpha, as the system FFmpeg reads it) SHALL be a full-fledged source: it has ONE frame, delivered at ANY requested tick
(there is neither a frame grid nor an end of material — an event of any duration shows the picture
in full), audio — silence, duration "practically infinite" (as for the stub), the decode
step — from the native of the picture, PNG alpha — transparency in the composite. The frame SHALL
reach the preview no later than a video frame of the same size: the "Loading…" (a scrim of incompleteness
longer than 180 ms) over an image event MUST NOT hang after the first read of the file.
A missing picture SHALL get the same stub as a video (a dark frame with the
file name), and the stub is a FULL frame — the "Loading…" scrim MUST NOT appear over it at all;
the person sees the name of the missing file in the frame at once, and not when viewing. The picture fixtures
(JPEG, PNG with alpha) SHALL be generated by `fixtures/gen.sh` and cover reading, the plan,
preview and export.
Why: R.67, the owner: "static pictures are not displayed at all.. there is an eternal
Loading... not only does it not work - you also learn about it only at the moment of
viewing". There was not a single fixture with pictures in the project — the path had never been under
test; the note F-MED-003 measured a single PNG by hand in R.52.

#### Scenario: A picture is read, planned, shown and exported
- **WHEN** a 10 s event on the JPEG fixture and an event on a PNG with alpha over a coloured background; the frame is requested at 0, 3.7 and 9.96 s; it is opened in the harness; 1 s is exported
- **THEN** the source is open, at all three ticks it is the same frame with the picture's pixels; the event is in the frame plan; in the harness the preview is filled within 180 ms (there is no "Loading…" scrim); the PNG with alpha gives the background through the transparent pixels; the export contains the frames of the picture (a pixel probe); determinism — byte-for-byte
- **PATH** drag `still.jpg` onto the timeline → the event has appeared → click on it → the picture is at once in the preview, without "Loading…" → pull the edge of the event to 20 s → the picture is in place over the whole length
- **TEST** t796 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`), t796b (`src/libs/kt-engine/tests/stills.rs`), t796c (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/stills.py`

#### Scenario: A missing picture — a stub with the name, without "Loading…"
- **WHEN** the project refers to a nonexistent `logo.jpg`; it is opened in the harness; the cursor is placed on the event; 500 ms pass
- **THEN** the frame has a dark stub with the text `logo.jpg` (a pixel probe of the caption), the notification names the file; there is no "Loading…" scrim in any frame (on the former code — eternal); returning the file to its place replaces the stub with the picture without reopening
- **PATH** open a project without the picture → at once the event shows a dark frame with the file name, a bell with a notification → put the file in its place → the picture has appeared by itself
- **TEST** t796d (`src/apps/kt-app/src/layout_tests.rs`), live scenario `src/scripts/live/stills.py`

### Requirement: Downloading the pinned FFmpeg build from inside the program (Windows)
On Windows the program SHALL offer the download of FFmpeg with one button. Exactly one
PINNED build is downloaded: `ffmpeg-9.0.2-full_build-shared.7z` from
`https://www.gyan.dev/ffmpeg/builds/packages/`. The archive MUST be checked against the SHA-256 recorded in
the program's sources; the "latest release" link (`ffmpeg-release-full-shared.7z`) MUST NOT
be used. From the archive SHALL be extracted only `bin/*.dll` and the license file, into
`%LOCALAPPDATA%\kinetren\ffmpeg\9.0.2\`. The directory MUST appear only whole: the unpacking
goes into a temporary directory, which is renamed to the final one. The final name's folder MUST NOT be removed or replaced by the program: one that is there when the unpacking ends — it appeared after the window looked, from another copy's download or put there — stays whole, the temporary directory goes, nothing is installed, and the window names the folder and what to do (capability `ui-reach`). A download's temporary files MUST be held by an owner lock from its first byte until the download ends: the program of another copy leaves the files of a download that is alive, however long it stands still, and takes the leftovers of a download that was killed only when that lock is free. The download SHALL start
only by the user's press, after the source and the license (GPLv3, gyan.dev build) are shown,
and runs as a background task with progress and cancellation. Cancellation, a break or a hash mismatch MUST
leave the download directory without traces. After a successful installation the loader rescans the
directories, and the media shown as placeholders are restored by the same path as when a
missing file returns. Nothing is downloaded automatically. A folder left by an EARLIER pin
(`…\ffmpeg\8.1.2\`) MUST keep being searched after the current pin's folder, and MUST NOT be
deleted or replaced by the program: an update of Kinetren does not take away the FFmpeg the person
already downloaded.
Why: the owner's decision (2026-10-22): "item 1 + make it possible to download the gyan.dev
shared build". The version is pinned because a button that could download an unsuitable library
is worse than none: on 2026-10-22 gyan.dev's "latest release" was already FFmpeg 9.0.2, which the
loader did not support then. With FFmpeg 9 supported the owner moved the pin to 9.0.2 (2026-10-26);
the next major again needs a new pin, never the "latest" link. The hash is in our own sources, not in an adjacent `.sha256` from the same
server: a check against the same source proves nothing. We do not distribute
FFmpeg ourselves (neither our own build, nor DLLs in the zip): the user gets the build from its author
under its license.

#### Scenario: Check, unpacking and atomic installation
- **WHEN** the loader receives from a local test server a small 7z archive of the same structure (`<root>/bin/*.dll`, `<root>/LICENSE`, `<root>/bin/ffmpeg.exe`, `<root>/include/…`), first with a wrong hash, then with the right one; then the download is cancelled midway; then the server cuts the connection
- **THEN** with a wrong hash the download directory is empty and the error names the expected and the received hash; with the right one `9.0.2\` appears with only the DLLs and the license (without exe and include), and there are no temporary directories; cancellation and a break leave the download directory empty
- **TEST** t848 (`src/apps/kt-app/src/ffmpeg_setup.rs`)

#### Scenario: An earlier download keeps working after the pin moves
- **WHEN** the Windows plan is built with a download root holding `8.1.2\` (a complete set 8) and no `9.0.2\`; then with both folders complete; then with `9.0.2\` and a non-version entry (`.partial-123`)
- **THEN** in the first case `8.1.2\` is the download candidate and is accepted as FFmpeg 8; in the second `9.0.2\` comes before `8.1.2\` and wins; the partial entry is never a candidate; nothing in the root is removed
- **TEST** t864 (`src/libs/kt-ffmpeg/tests/loader_plan.rs`)

#### Scenario: A folder of the pin's name that appeared meanwhile stays whole
- **WHEN** the folder `<root>/9.0.2/` with a file of its own appears in the download root while the download of the same version runs, and the download ends
- **THEN** that folder is still there with its file; the download root holds no temporary folder and no trace of the attempt; the download answers "kept", not "installed"; and it is so on every system, whether or not a process holds a file of that folder (Windows refuses such a removal, Linux would not)
- **TEST** t4802 (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: A download that stands still keeps its files
- **WHEN** two copies of the program download FFmpeg at once and one copy's download stands still for more than ten minutes; then that copy is killed, and a download begins afterwards; then a download of another copy begins a moment before a sweep
- **THEN** while the first copy lives, its archive, its partial folder and its lock file stay, whatever their age; after it is gone the three go together at the next download's sweep; an attempt that began a moment ago loses nothing; this process's own files are never taken; what an earlier Kinetren left, without a lock file, goes by its own age
- **TEST** t4803 (`src/apps/kt-app/src/ffmpeg_setup.rs`)

### Requirement: The FFmpeg search report is visible to the person and to kt-cli
The FFmpeg search result SHALL be available as a report: the chosen directory (or the SONAME on
Linux), the major and the full version of avcodec, and each rejected candidate with a reason. The GUI
shows it in the FFmpeg window; `kt-cli ffmpeg` prints it and exits with a non-zero code
if FFmpeg is not loaded. The error text ""FFmpeg not found"" MUST hint at the way of its OS:
on Linux — the distribution's packages, on Windows — the download button or the installation of a shared build
of a supported major.

When FFmpeg is loaded, the report SHALL also carry a "hardware encoding" section: whether the
hardware context functions are present (or which one is missing), and on Linux each render node
`/dev/dri/renderD128` … `renderD135` that exists, with whether it opens as a VAAPI device and, when it
does, the driver's vendor string. `kt-cli ffmpeg --probe-encoders` SHALL additionally try to open
every hardware candidate of the OS cascade with the export's own opening code at 1280×720 and
print, per candidate, "opens" or the failing part and its code; without the flag nothing is
opened beyond the devices. The section never changes the exit code. Where the binary hosts it, each
device SHALL be opened in a throwaway process (capability `export`), so a driver that faults is a
line of the report and not the end of it.
Why: on Windows there are several causes of failure, and they are not obvious (a static build, FFmpeg 9,
a mixed set). Without a named cause the user sees only placeholders and does not know
what to do. The same holds for hardware encoding: "no hardware encoder" has a device cause (no
render node in the sandbox, no driver, a driver that cannot encode H.264) that only the machine
itself can name, and the Flatpak guide sends people to this report.

#### Scenario: kt-cli prints the report
- **WHEN** `kt-cli ffmpeg` is started with `KINETREN_FFMPEG_DIR` pointing at an empty directory, and with FFmpeg available by the usual path; then without an available FFmpeg
- **THEN** in the first case the output names the empty directory as rejected ("no avcodec-*.dll"), the chosen candidate and its version, exit code 0; in the second — the list of rejected ones and a hint for its OS, a non-zero exit code
- **TEST** t849 (`src/apps/kt-cli/tests/cli.rs`)

#### Scenario: kt-cli names the hardware encoding devices
- **WHEN** `kt-cli ffmpeg` runs with FFmpeg loaded and `KT_DRI_DIR` (the test seam for `/dev/dri`)
  pointing at a temp directory holding a regular file `renderD128`; then with `--probe-encoders`
- **THEN** the output has a "hardware encoding" section saying the hardware context functions are
  present (or naming the missing one), listing `renderD128` as "does not open as a VAAPI device"
  with a reason, and the exit code is 0; with `--probe-encoders` there is one line per hardware
  candidate of the OS cascade, each "opens" or naming the failing part, and the run ends normally
- **TEST** t964 (`src/apps/kt-cli/tests/cli.rs`)

### Requirement: The video look-ahead fits the cache until it is read
One video prefetch pass SHALL ask for the look-ahead window measured by what it asks for: every
layer of every frame at its own decode size, nearest first, cut at a whole frame within half the
video budget and at most 2 s; the playhead's own frame SHALL always be asked. Each pass SHALL
mark the window's cached entries recent from the furthest frame to the nearest, without counting
a read, so the eviction takes what was shown or is no longer wanted first and, among the window,
the frame furthest ahead. Look-ahead requests the window no longer asks for SHALL be withdrawn
from the decoder's queue; the window SHALL start at the frame on screen (the playhead minus the
output latency), not at the audio playhead. A Playback video request SHALL mean the frame on
screen: composing the preview withdraws the Playback requests that are not a layer of the frame
it composes. An entry dropped before its first read
SHALL count as prefetch thrash only while the latest prefetch pass still wanted it (or was the pass
current at its insertion); one the prefetch had stopped asking for SHALL be counted apart as
abandoned. Audio and a cache nobody refreshes keep the old count. `kt-cli probe` SHALL report the
window against the cache and the entries a playback of the range drops before the first read,
thrash and abandoned.
Why: the window was half the budget divided by ONE frame of the largest decode quality, while a
stack of layers asks for several frames per tick — on the README showcase one pass wanted 604 MB
of a 512 MB cache, and the Diagnostics panel reported prefetch thrash on three stretches; LRU
ranked a prefetched frame by its insertion, so the window's nearest frames went first; a request
the playhead had passed was still decoded into an entry nobody read — and the preview queued one
Playback request per frame shown, which outranks the look-ahead, so a lagging decoder decoded the
frames the picture had left before the window ahead; and the panel counted as thrash the window a
seek left behind and the frames the picture skipped, none of which was still wanted.

#### Scenario: A stack of layers plays without dropping unread entries
- **WHEN** three video layers of 1080p frames play for 4 s against a 128 MB cache with an infinitely fast decoder
- **THEN** one pass asks for at most 64 MB, at whole frames, nearest first and past the playhead's frame; the cache evicts, yet no entry is dropped before its first read and every read hits
- **TEST** t1416 (`src/libs/kt-engine/tests/prefetch_budget.rs`)

#### Scenario: A frame larger than the half budget is still asked at the playhead
- **WHEN** the playhead's frame alone is larger than half the video budget
- **THEN** the pass asks for exactly that frame
- **TEST** t1416b (`src/libs/kt-engine/tests/prefetch_budget.rs`)

#### Scenario: The refreshed window outlives what was read
- **WHEN** a window of three frames is decoded, the nearest is read, the next pass refreshes the rest from far to near, and a new frame arrives in a full cache
- **THEN** the frame already read is evicted, not the nearest unread one (plain LRU evicts that one); among the window the furthest goes first; a refresh moves no epoch, counts no hit and does not mark the entry read
- **TEST** t1417 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: Passed look-ahead is not decoded
- **WHEN** the decoder is busy while twenty look-ahead requests and one Playback request are queued, and the look-ahead before the playhead is withdrawn
- **THEN** the decoder serves the Playback frame and the ten requests still ahead, nothing behind
- **TEST** t1418 (`src/libs/kt-engine/tests/prefetch_budget.rs`)

#### Scenario: The preview withdraws the frames it left
- **WHEN** the paused preview pages over ten frames of a file whose every frame takes 60 ms to decode
- **THEN** the decoder decodes the frame it was on and the frame now shown; of the eight in between, at most one
- **TEST** t1418b (`src/libs/kt-engine/tests/prefetch_budget.rs`)

#### Scenario: An abandoned entry is not thrash
- **WHEN** a warmed window is left by a seek and evicted unread; then an entry the latest pass still wants is evicted unread; then an audio burst is evicted unread
- **THEN** the first are counted as abandoned, not as thrash; the second and the audio burst are thrash
- **TEST** t1417b (`src/libs/kt-cache/src/lib.rs`)

### Requirement: The decoder reads what it is asked, once, without corrupting memory
The RGBA conversion of a decoded picture SHALL write into a frame buffer with
`kt_ffmpeg::RGBA_TAIL_PAD` spare bytes after the frame, cut off after the conversion — libswscale's
x86 kernels write past the last row when the width is not a multiple of their block. A read whose
target is past the decoder's deferred frame SHALL decide between decoding on and seeking by the
forward bound, never decode every picture up to it; every key of a span SHALL be decided so.
A span asked at several decode qualities SHALL decode each picture once and convert it to every
quality asked at it. The export's own source of a file read at two places at once SHALL give each
place its own decoder (as many per file as its picture size allows, the rule "Every read of a file
chooses its decoder per key"), chosen by the requests alone. The binaries SHALL fix
the allocator's mmap threshold at 1 MiB before anything else, so a freed frame-sized buffer goes
back to the system instead of a thread's arena.
Why: the showcase export (export-throughput, 2026-11-03) died within three seconds with
`malloc(): corrupted top size` — a 1080×1080 source's conversion wrote 32 bytes into the next
heap chunk's header. Once it ran, its decoders produced 101,009 pictures to deliver 5,644: a
jump of two minutes forward was decoded linearly (3,733 4K pictures for one event), and a
picture-in-picture of the same footage 7 s earlier made one decoder seek back and decode a GOP
for every frame. Pipelined, glibc's arenas then held 9 GB of freed frames: 16.2 GB peak.

#### Scenario: The conversion's overrun fits the pad
- **WHEN** YUV420P pictures of the owner's 1080×1080 and of every even width up to 130 are
  converted to RGBA at their size and from three times their width, through the system FFmpeg
- **THEN** no conversion writes more than `RGBA_TAIL_PAD` bytes past the frame (the worst
  measured is 56 bytes)
- **TEST** t1450 (`src/libs/kt-ffmpeg/tests/rgba_tail.rs`)

#### Scenario: The last columns of a decoded picture are the picture's
- **WHEN** flat pictures of widths two to sixteen pixels past a multiple of sixteen are decoded at their own size and scaled to such widths
- **THEN** every column is opaque and of the picture's colour, the last as the first
- **TEST** t4159 (`src/libs/kt-ffmpeg/tests/rgba_tail.rs`)

#### Scenario: A far forward span seeks
- **WHEN** a span is read at 0 s and the next span at 10 s of a 30 fps file with a keyframe a
  second
- **THEN** the second span decodes at most a GOP and its frames (45 pictures, not 300), and its
  frames equal a fresh source's
- **TEST** t1453 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: A span at two qualities decodes once
- **WHEN** forty keys on a 25 fps grid are asked at 160×90 and 96×54 in one span of a 30 fps file
- **THEN** the decoder opens once, decodes at most a GOP plus the keys, and each quality's frames
  equal a span at that quality alone
- **TEST** t1454 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: Two places of one file get two decoders
- **WHEN** thirty one-frame chunks each ask the file at 1 s + n and at 8 s + n
- **THEN** the decoders open at most twice and decode at most two GOPs and the sixty frames (one
  decoder: sixty reopens), and the frames equal a fresh source's
- **TEST** t1455 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: Frame-sized buffers return to the system
- **WHEN** the process starts (kt-cli, kt-app)
- **THEN** the first statement of each entry point fixes the threshold, and on glibc the allocator
  takes it (the showcase's pipelined export peaks at 7.3 GB, not 16.2 GB)
- **TEST** t1458 (`src/libs/kt-media/src/frame_alloc.rs`)

### Requirement: The live decoder serves a moment once, at every size asked
A video span of a `MediaWorker` SHALL carry every decode size asked at its moments and go through
`read_video_span_qualities`, so a picture is decoded once and converted to each size, and a file
read at two places gets its second decoder there. The worker SHALL look into its queue between
chunks of whole moments, never between the sizes of one moment. A span SHALL hold at most half the
video budget, every key counted at its own decode size, and the keys that do not fit SHALL stay
queued. A native-size key SHALL keep a span of its own. The source stays owned by that worker's
thread (invariant 5).
Why: `kt-cli preview` on the showcase (preview-throughput, 2026-11-04): a sharp layer over its
blurred backdrop asks one file at two sizes, and two spans, one per size, sent the second behind
the cursor, which rebuilt the decoder: 3,844–5,413 pictures decoded to deliver about 550, 55–75
reopens in 12 s, 9.5–12.8 of 25 V-fps at 1080p, 42,762–82,482 frames of audio underrun. Keys past
the budget were also taken off the queue and dropped silently.

#### Scenario: Two sizes of one moment are one decode
- **WHEN** a worker is asked 8 moments of one file at two decode sizes
- **THEN** both sizes of every moment reach the cache, no read goes behind the cursor, and the
  decoder produces each picture once
- **TEST** t1520 (`src/libs/kt-engine/tests/preview_throughput.rs`)

#### Scenario: A chunk is whole moments
- **WHEN** a span of 10 moments at two sizes is decoded
- **THEN** every read holds at most four moments, and no moment is asked in two reads
- **TEST** t1521 (`src/libs/kt-engine/tests/preview_throughput.rs`)

#### Scenario: A span fits the cache at each key's own size
- **WHEN** a tiny key is queued before twelve 4K keys against a cache of three 4K frames
- **THEN** no read holds more than half the budget, and every key is still decoded in the end
- **TEST** t1522 (`src/libs/kt-engine/tests/preview_throughput.rs`)

#### Scenario: A sharp layer over its backdrop plays in time
- **WHEN** a file costing 12 ms a picture stands twice at one moment, at two decode sizes, at 25 fps,
  and 4 s are played through the real player against a wall-clock output device
- **THEN** the frames that reach the screen, counted as the performance panel's V-fps counts them, are
  at least 70 % of what a one-pass control of the same file, playing beside it at the same time,
  gets; on a free machine the control shows the whole grid
- **TEST** t1524 (`src/libs/kt-engine/tests/preview_throughput.rs`)

### Requirement: A burst does not wait out a video span of its own priority
Between the chunks of a video span the worker SHALL read the audio bursts queued at the span's own
priority and go on with the span, without moving the video cursor.
Why: a span holds up to 64 keys, seconds of 4K, and a burst of the look-ahead left behind it turned
urgent only after the render had missed it (preview-throughput, 2026-11-04).

#### Scenario: A burst during a long span
- **WHEN** a burst is queued at NearPrefetch while a span of 32 pictures runs at that priority
- **THEN** it is read after fewer than 16 pictures, the span finishes all 32, and nothing reopens
- **TEST** t1529 (`src/libs/kt-engine/tests/preview_throughput.rs`)

### Requirement: The first frame of a cut is asked before the window reaches it
Past the look-ahead's bytes, up to its 2 s, one prefetch pass SHALL ask the layers that start a read
the moment before was not doing, at most `CUT_LEAD_KEYS` keys, and no later frames of them.
Why: at 1080p the window is about 0.7 s long, and on the showcase a 4K file took about 0.85 s to
reach an event's first frame: 52 incomplete composites at that one cut, however fast the rest was
(preview-throughput, 2026-11-04). With this, 297 of 300 frames at 1080p.

#### Scenario: A cut past the window
- **WHEN** a cut stands 1 s ahead of a 0.16 s window
- **THEN** the pass asks the window's four frames and the cut's first frame, after them; nearer than
  the bytes reach it adds nothing, and a stack without a cut asks what it asked before
- **TEST** t1528 (`src/libs/kt-engine/tests/prefetch_budget.rs`)

### Requirement: The FFmpeg downloader reports what it is doing, mirror by mirror
Every progress step of the pinned FFmpeg download SHALL be a complete snapshot of the
attempt, so that a reader who sees only the latest step loses nothing. A snapshot holds: the phase
(connecting, receiving, verifying, unpacking), the URL in use and its position among the
mirrors ("1 of 2"), the bytes received, the size the server announced, the size of the
pinned archive, the files unpacked so far and the files to unpack, and the list of earlier
mirror attempts with each one's own error. A server whose announced size differs from the
pinned archive's size SHALL be recorded as a failed attempt naming both sizes, and the next
mirror is tried before the body is read. The SHA-256 check stays the deciding test when no size is
announced. A successful download SHALL report the installed folder and the verified hash. A failed one
SHALL report every attempt separately. Cancellation, a break and a hash mismatch still leave the download folder
without traces (unchanged).
Why: `kkt.txt` 2026-10-27: "the FFmpeg download window is not informative — what speed, where it
installs, etc." The URL, the mirror fallback, the announced size, the install folder and the
per-mirror errors all existed in the downloader, but they were overwritten by the next step
or joined into one line at the end.

#### Scenario: Two mirrors, the first refused by size
- **WHEN** the downloader is given two local test mirrors: the first announces a Content-Length different from the expected size, the second serves the small test archive of t848; then the first returns HTTP 404 and the second cuts the connection; then both serve the right archive and the download is cancelled during unpacking
- **THEN** in the first run the steps name mirror 1 of 2 with its URL, then a failed attempt "announced A bytes, expected B" with no body read (the server saw no body sent), then mirror 2 of 2, received bytes rising to the expected size, verifying, unpacking n of m with m equal to the DLLs plus the licence of the archive, and the result names `<root>/<version>` and the verified hash; in the second run the error lists both mirrors with their own reasons (404, the break); in the third the folder is left without traces, as t848 requires
- **TEST** t949 (`src/apps/kt-app/src/ffmpeg_setup.rs`)

### Requirement: Hardware-context functions are optional symbols
The FFmpeg functions needed only for hardware contexts — the encoders' and, since hw-segment-decode, the
prerender segments' decoder (`open_decode_device`) — (`av_hwdevice_ctx_create`,
`av_hwframe_ctx_alloc`, `av_hwframe_ctx_init`, `av_hwframe_get_buffer`,
`av_hwframe_transfer_data`, `av_buffer_ref`, `av_buffer_unref`) SHALL be resolved in a table of
their own after the required table has loaded. If any of them is missing, loading SHALL still
succeed with the hardware table absent, the search report SHALL say which function is missing,
every encoder candidate that needs a device context SHALL be skipped (capability `export`), and a
prerender segment SHALL be decoded on the processor.
The struct layouts these functions use (`AVHWFramesContext`, the device and pixel-format enums)
SHALL come from the version module of the loaded major, generated from the vendored
`libavutil/hwcontext.h` of each supported major, like every other type.
Why: invariant 10 promises one binary for every FFmpeg the machine has; a trimmed or custom build
without `hwcontext` must keep opening media. Before this rule every symbol in `api.rs` was required, so
one more required name would have turned a working machine into "FFmpeg not found".

#### Scenario: A missing hardware function does not fail the load
- **WHEN** the hardware table is loaded through a resolver that knows every name, then through
  one that lacks `av_hwframe_transfer_data`; and for each vendored major (6, 7, 8, 9) the version
  module is asked for the VAAPI device type, the VAAPI and NV12 pixel formats and the size of
  `AVHWFramesContext`
- **THEN** the first gives a hardware table; the second gives none and the reason names
  `av_hwframe_transfer_data`, while the required table is unaffected; every major's module has the
  types, and the enum values equal those of its vendored `hwcontext.h`/`pixfmt.h`
- **TEST** t961 (`src/libs/kt-ffmpeg/tests/encoders.rs`)

### Requirement: A content serial names one content in the whole process
The serial number of a cache entry's content SHALL never be reused in the process, across every cache:
it is the only thing that tells two contents at one address apart, and a GPU engine keys its textures
and its frames by it alone.
Why: the serial was a count per cache, and an engine outlives a cache. A new cache on a used engine got
the old cache's pictures. No shipped path pairs them today (a render builds its own engine, the preview
has one cache), so no file was wrong, but only because of how the program is arranged: t1457, which
pairs them, went red when the numbering of the export's cache changed. The offline engine also serves a
fresh cache per job and addresses an uploaded frame by its serial (design D6).

#### Scenario: Two caches never share a serial
- **WHEN** fifty frames are inserted into each of two caches at the same addresses
- **THEN** all hundred serials differ
- **TEST** t1607 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: Two caches share no serial
- **WHEN** frames are inserted into two caches
- **THEN** no serial appears in both
- **TEST** t1574 (`src/libs/kt-cache/src/lib.rs`)

### Requirement: An offline job can hold cache entries it still needs
The burst cache SHALL offer a per-key hold: taking one on a present entry or at its insertion, in one
step under the cache's lock; releasing it; and the bytes of the entries held at least once. A held
entry SHALL NOT be evicted, whatever the budget and whatever the recency of the others; the budget
may be exceeded for held entries, as for a pin. A key may be held several times and stays held until
each hold is released. Holds do not change coverage, and overwriting an entry keeps them.
Why: a job that reads ahead of its use cannot rely on LRU. A read refreshes entries that will never be
needed again, and they outlive the ones decoded and not yet read: the pipelined export lost frames
that way (capability `export`). A pin is one bit, and one frame is needed by several chunks.

#### Scenario: A held entry outlives the pressure and goes when released
- **WHEN** a key is held twice, the cache is filled over its budget while other entries are read, and
  the holds are released one at a time, and a later insert passes the budget again; and a key that is
  absent is asked for a hold
- **THEN** the key stays through the pressure and after the first release, the held bytes count it once
  and fall to zero after the second release, then the next insert evicts it; the absent key answers
  "not present" and holds nothing; an overwrite keeps the holds
- **TEST** t1600 (`src/libs/kt-cache/src/lib.rs`)

### Requirement: The end of a file is met once
A decoder SHALL treat the keyframes the packet scan found as what the file holds, whatever its header
promises. It SHALL NOT seek when no keyframe lies between its cursor and the target, SHALL NOT seek
past the last keyframe the scan found, and SHALL NOT send the decoder a packet the file ended inside
of. The audio SHALL answer past the end of an ended stream without a seek. Every key past the end SHALL
be answered with the last picture the file holds. A burst the source answers out of range SHALL be kept in
the cache as silence.
Why: a file cut short sought and reopened for every frame past its end, a GOP each, and the audio
sought per burst: a 40 s event did not finish in 280 s.

#### Scenario: Keys past the end of a cut VP9 file
- **WHEN** a 12 s file cut to half its bytes is read in spans over 20 s
- **THEN** every key is answered, at most one reopening, under 300 pictures decoded
- **TEST** t1760 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: A seek past the cut of an MP4
- **WHEN** a file with its index at the head, cut in half, is read far past the cut
- **THEN** the read gives the last picture the file holds, at most a GOP decoded
- **TEST** t1761 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: The audio past the end
- **WHEN** the bursts of a cut file are read through its end
- **THEN** the bursts past the end answer with at most two seeks in all
- **TEST** t1762 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: A burst past the end is kept as silence
- **WHEN** the worker of a two-second source is asked a burst inside it and one at 2.24 s, past its end
- **THEN** both bursts land in the cache, the one past the end as silence, so an asker that waits for
  coverage asks it once (found-defects 727: the start's wait and the look-ahead asked six such bursts 600
  times in half a second, and the start waited its whole grace)
- **TEST** t2928 (`src/libs/kt-engine/tests/video_stall.rs`)

### Requirement: A render converts a span's pictures on threads
A render's source SHALL convert the pictures of a multi-size span to RGBA on several threads and emit
them in key order, and the frames SHALL NOT differ from a conversion on the decoder's thread. A tight
render converts on one. A preview's source SHALL take the count a render of the project's frame size
takes by the memory measured when the project opens.
Why: the conversion took four times the decoding on the showcase. The preview's sources converted on one
thread although the split changes no byte (gpu-throughput, found-defects 485: work a person waits for —
Loading, a history's decode — ran on one core of sixteen).

#### Scenario: Threads change no frame
- **WHEN** a span of keys at two sizes with a jump in it is read with one thread and with four
- **THEN** the frames are byte for byte equal and in the same order
- **TEST** t1765 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: Opening a project sets the preview's conversion threads
- **WHEN** the conversion count is one and a project is opened in the editor with the memory measured not tight
- **THEN** a source opened now converts a span on the render's count (four)
- **TEST** t2440 (`src/apps/kt-app/src/diag_tests.rs`)

### Requirement: A decode request lives until it is served, and the decoder reads a run forward
The MediaWorker SHALL NOT queue again, nor count as a request (`decode_requests`), a video key that is
already queued at that priority or already taken into the span being decoded; only a key that enters the
queue is a request. When nothing is queued forward of the decoder's cursor, it SHALL go back to the START
of the run of queued keys ending at the nearest one behind the cursor (the same priority, at most one span's
moments, at most 2 s back, the same sizedness) and read that run forward, never one key per span from the
run's end.
Why: the owner's journal, kkt-26.11.08 (release 360b50e6): after he selected Datamosh, 1570 decode requests
a second while paused, 15–100 frames decoded, every one dropped unread. Each composite re-asked ~392 keys
that were already queued, and with the cursor past them the decoder walked the history backward, a seek and
a decode from the keyframe per frame (decode-request-storm design, the mechanism).

#### Scenario: A run behind the cursor is read forward
- **WHEN** the decoder has read frame 400 and then 40 keys 100…139 are queued behind it, on a model decoder that counts its seeks and pictures
- **THEN** every key is served once, the first served of them is 100, at most 2 reopens and at most 40 + one GOP pictures are decoded
- **TEST** t2040 (`src/libs/kt-engine/tests/decode_storm.rs`)

#### Scenario: A key queued or in flight is not a new request
- **WHEN** four keys go into the decoder's span, held at a gate, and keys 0…19 are then submitted fifty times
- **THEN** the request counter grows by 20, and every key is decoded exactly once
- **TEST** t2041 (`src/libs/kt-engine/tests/decode_storm.rs`)

### Requirement: The peaks pyramid folds at the CPU's level
`PeakAcc::push` SHALL run through `fast!` and fold a block's run of frames into a fixed-size array; the
pyramid's values do not change.
Why: engine-audit §3.2 "Analysis": the pyramid pass runs on every first opening of a file (7.2 → 4.1 ms
per minute of audio).

#### Scenario: The pyramid keeps its values on both paths
- **WHEN** material past full scale with a NaN, infinities and negative zeros is folded whole and in chunks of 1, 777 and 1 024 frames, and on the baseline path
- **THEN** the pyramid's digest equals the one printed before the change
- **TEST** t2175 (`src/libs/kt-media/tests/peak_acc.rs`)

### Requirement: Background work runs on one scheduler and yields to the play
Every background service — file thumbnails, effect cells, posters, composition strips, offline
analysis, the index, the media watch, autosave — and every job that answers a person's gesture (a
save, a media open, a decoder released) SHALL run as a job on one scheduler: job classes in a fixed
order (now, answer, near, visible, background, offline), each producer on its own lane (its own
order, one job at a time), cancellation by tokens (a lane closes with its owner), per-class counters.
The now, answer, near and offline classes SHALL run on a pool sized from this machine's cores at run
time (a quarter of them, 3 to 6); the visible and background classes SHALL run on a second pool of
lowered workers (a quarter of the cores, 1 to 3), each lowered in CPU and I/O priority at its start and
creating no thread, so a person's answer never waits behind background work and background work never
competes with the play as an equal. A playing player SHALL NOT pause the visible and background
classes; while the play is short of time — the audio ring below a third of its target, a preview frame
skipped, or an audio pass over three quarters of the time it covers — the player SHALL raise a pressure
vote, held a second after the last sign, and while it or an export runs the visible and background
classes SHALL start nothing and a running job SHALL wait at its next checkpoint. A job on the lowered pool
SHALL NOT hold a lock, a gate or a device queue that the play path takes; it reaches them through a
normal-priority aside or the arbiter. The insurance autosave runs on a lane no vote holds (capability
`durability`). A worker with nothing to run SHALL park with no clock. A ready LRU of thumbnails or
effect cells SHALL never evict what the last two UI frames drew. Decoder owners stay threads of their
own (invariant 5); a lane's job drops any source it opened before it ends.
Why: the owner, kkt-26.11.08 H15 (the scheduler may pause thumbnails, analysis and the index while
playing): "Yes" — a permission; kkt-26.12.05 line 37 (H28): "the analysis will not finish until I stop the
playback... and I am not even told about this anywhere and I sit and wait", read under kkt-26.12.06 I2: "we
are caching even NOT AT REST!" — an analysis, a peak pyramid and a thumbnail are cached results, and
in a region loop they never ended; the engine audit of 2026-11-08 §2b counted about ten queue disciplines and
seven timers at rest; a filmstrip wider than its cap ordered its own pictures round in a circle (row 114).

#### Scenario: Lanes are FIFO one at a time, classes run in order, an answer never waits
- **WHEN** sixty jobs go to one lane; a pump is kicked many times over its own queue; the lowered pool's slots are held while a visible, a background and an answer job are queued
- **THEN** the lane runs them in order, never two at once; the kicks coalesce; the answer runs at once on the normal pool, then visible before background when a lowered slot frees
- **TEST** t2230 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: The background classes run on lowered workers
- **WHEN** a background job, a visible job, an answer job and a now job are posted
- **THEN** the background and visible jobs run on `sched-low` workers, lowered at their start and creating no thread; the answer and now jobs never land there
- **TEST** t4532 (`src/libs/kt-time/src/sched/tests.rs`), t4532b (`src/libs/kt-prio/src/lib.rs`: the worker's processor priority and its idle I/O class, read back from the kernel)

#### Scenario: Playing pauses the background classes
<!-- the name is kept for the archive; since background-during-play: playing pauses nothing, pressure pauses the background classes -->
- **WHEN** a visible job runs to a checkpoint while a player's playing vote is up, and visible and background jobs are queued; then a pressure vote is raised, then dropped
- **THEN** under the playing vote alone they all run; under the pressure vote the checkpoint waits and nothing starts while an answer job runs, and it holds a second after the last raise; when it drops all of them run
- **TEST** t4533 (`src/libs/kt-time/src/sched/tests.rs`), t2231 (`src/libs/kt-time/src/sched/tests.rs`, rewritten: an export's vote pauses them as before)

#### Scenario: The play raises pressure only when it is short of time
- **WHEN** a play starves its output ring; separately a preview frame is skipped; separately an audio pass takes more than three quarters of the time it covers; and separately a play keeps up
- **THEN** each of the first three raises the pressure vote; the play that keeps up raises none
- **TEST** t4534 (`src/libs/kt-engine/tests/player_dynamic.rs`)

#### Scenario: A lowered job never holds what the play waits for
- **WHEN** the effect cells of a heavy event are computed on the lanes while the project plays; separately a lowered worker takes a play-path lock on purpose
- **THEN** the play-path locks (the window's and the preview's device, `kt_gpu::holds`) record no `sched-low` taker during the play; the control's lock is recorded with its thread
- **TEST** t4535 (`src/apps/kt-app/src/idle_tests.rs`), t4535b (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: A long job stops at its next checkpoint under pressure
- **WHEN** a pressure vote is raised while a lowered job runs a long body that checks in between its steps; a real thumbnail of a 12 s file is decoded to its 11th second; the program's loudness is measured
- **THEN** the job stops within one step of its own work, never at its end, and goes on when the vote drops; the thumbnail's lane reaches a checkpoint between its packets (hundreds), the analysis lane one per chunk; each test counts its own lane's checkpoints, not its class's
- **TEST** t4538 (`src/libs/kt-time/src/sched/tests.rs`), t4538b (`src/apps/kt-app/src/thumbs.rs`), t4538c (`src/apps/kt-app/src/reach_tests.rs`)

#### Scenario: Cancellation, supersede, a panic
- **WHEN** a lane closes with a job running and one queued; five keyed saves are queued behind a held one; a token is cancelled while its job waits at a paused checkpoint; a job panics
- **THEN** the running job sees the close and the queued one never runs; only the newest save runs; the checkpoint releases; the next job of the panicked lane runs
- **TEST** t2232 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: An abandoned answer ends its wait
- **WHEN** the job whose answer is waited for is superseded or cancelled before it answers
- **THEN** the waiter is told at once, not at the end of its grace
- **TEST** t3725 (`src/libs/kt-time/src/sched/tests.rs`)

#### Scenario: The cap never evicts what is on screen
- **WHEN** ten pictures stand under a cap of four and six of them were drawn this frame; then two frames pass
- **THEN** only the four undrawn are evicted; after the frames move on the cap holds, oldest first
- **TEST** t2237 (`src/apps/kt-app/src/thumbs.rs`)

#### Scenario: Thumbnails wait out playback
<!-- the name is kept for the archive; since background-during-play: a thumbnail asked while playing is made while playing, and waits out pressure -->
- **WHEN** a thumbnail is asked while a player plays; then again under a pressure vote
- **THEN** the first is made while playing, on a lowered worker; the second waits and is made when the vote drops; the service has no thread of its own
- **TEST** t2238 (`src/apps/kt-app/src/thumbs.rs`)

#### Scenario: A person plays while thumbnails and waveforms are pending
<!-- the showcase, not the heavy one: on the live stand (llvmpipe) the heavy one plays at a few frames a second, every skipped frame raises the pressure and its background rightly waits the whole play (D5) -->
- **WHEN** the showcase project has just opened (its files being indexed, its filmstrips ordered) and loops, Space starts playback and the timeline zooms; then pressure is forced and the timeline zooms again; then it drops
- **THEN** while playing, visible and background jobs start; under the forced pressure none starts and the new thumbnails wait; after it they start again and the pending work drains while the play goes on; no callback underrun is counted; a stop after it draws no frame
- **PATH** open the project → the filmstrips and waveforms start filling in; press Space → it plays, and they keep filling in; the pressure is forced → the filling stops, the new thumbnails wait; the pressure drops → the filling goes on and finishes while it plays; press Space → playback stops and nothing more is drawn
- **TEST** live `sched_pause` (`src/scripts/live/sched_pause.py`), t4537 (`src/libs/kt-engine/tests/player_dynamic.rs`)

### Requirement: One memory ledger over every cache that holds pictures, mixes or device buffers
Every cache that holds decoded frames, kept composites, stream history, a kept final mix or device
buffers (the burst cache, the present memo, the stream memo, the front memo, the kept mix, the upload,
readback and transient pools, the compute pool) SHALL report the bytes it holds to one ledger of the process, under
its tenant kind. Each tenant SHALL keep its base — the working set it was proven with — whatever the
ledger says. What a tenant wants above its base SHALL be granted from ONE growth budget: half of what
the process could still take beyond its bases, measured at run time when a want changes (the memory
available now, a control group's limit included, plus the growth the tenants already hold). Grants
SHALL go in a fixed order of value — the kept final mix, then kept composites, then stream history, then
decoded frames — each
up to its want; taking back SHALL go the reverse way, and a tenant whose grant shrinks SHALL drop what
it no longer may hold at once. With the memory unknown nothing above the bases SHALL be granted. A hold
of an offline job SHALL stay stronger than any cap. No grant, cap or eviction SHALL change a byte of a
frame or a mix (invariant 11), and the ledger SHALL do nothing at rest: it acts only when a want, a
claim or a tenant's size changes.
Why: found-defects 310, M9 of the engine audit of 2026-11-08 — ten caches each picked their own constant, and
nobody saw the sum or took back a byte where it was worth least; the owner (kkt-26.11.08 H13): no
limit tuned for one machine. loop-keeps-its-lap (rows 542, 550): the kept mix was a fixed 64 MB and the
front memo stood outside the ledger; a minute of a loop's mix is 22 MB and saves the whole audio render,
so it is granted first.

#### Scenario: Grants follow the order of value within the budget
- **WHEN** the kept composites, the stream history and the decoded frames each want more than their bases, with plenty of memory, with memory for part of it, and with the memory unknown
- **THEN** with plenty each gets its want; with part, the kept composites are granted first, the stream history gets what is left and the decoded frames nothing; unknown — every cap is its base; the bases are never cut, and the sum of grants never passes half of the memory available plus the growth held
- **TEST** t2290 (`src/libs/kt-time/src/mem.rs`)

#### Scenario: A higher want takes back the lowest grant first, and only a change acts
- **WHEN** the stream history holds its grant, then the kept composites' want rises past what is left, then the same wants are asked again
- **THEN** the stream history's cap drops and its owner is told at once, the kept composites' does not move down; asking the same wants again changes no cap, tells no owner and writes no record
- **TEST** t2291 (`src/libs/kt-time/src/mem.rs`)

#### Scenario: The kept mix grows first
- **WHEN** the kept composites hold a grant, then the kept mix asks for its loop, then a claim is taken and dropped
- **THEN** the kept mix is granted before the kept composites, which give way and are told; the claim takes the mix's growth back to its base and its end gives it back
- **TEST** t2600 (`src/libs/kt-time/src/mem.rs`)

### Requirement: The preview's decoders take a render's threads
A video decoder the editor opens for a project's preview SHALL take the threads a render of that
project's frame size takes by the memory measured when the project opens (four, two when the memory is
tight), not libavcodec's automatic count. A render opening its own sources SHALL leave the preview's
count as it found it.
Why: memory-ledger's class walk — the automatic count is a thread per core, and each frame thread
holds its own pictures: on our heavy showcase five VP9 and one VP8 decoders ran 160 threads and held
4.4 GB before anything was cached; the preview peaked at 9.9 GB against 6.3 GB with four threads, at
the same decode time per picture and with no underruns instead of 23 247 frames of them.

#### Scenario: Opening a project sets the render's rule
- **WHEN** the decoders' count is auto and a project is opened in the editor
- **THEN** the count a decoder opened now takes is four or two
- **TEST** t2302 (`src/apps/kt-app/src/diag_tests.rs`)

### Requirement: The preview's decoded-frame cache grows with its look-ahead and loop
The player's decoded-frame cache SHALL ask the memory ledger for what its look-ahead and its loop need
at the current preview quality and decode step: twice the bytes of the look-ahead window, or every frame
of the loop region plus an eighth and the window's room. Its bound SHALL be its base plus what the
ledger grants that want, read at use, so the look-ahead's half, the decoder's span room and the stream
pacing's quarter follow it as it moves. A grant taken back (an export's claim, a higher tenant) SHALL
evict at once down to the new bound; a lower want of its own SHALL evict in the asking call; holds and
pins SHALL stay stronger than any bound. A cache that never asks (an export's, a reel strip's, a
poster's) SHALL keep its base whatever the kind's grant, and a dropped cache SHALL give its want back
unless another has asked since. With the memory unknown the bound SHALL be the base. No bound SHALL
change a byte of a frame (invariant 11).
Why: found-defects 396 — memory-ledger left the frames cache with "no want today": the owner's trace
showed the frames cap at 576 MB for the whole run while ~21 GB of growth budget stood free, a loop
evicted on every lap (spikes of 537/s), and the preview quality changed nothing (kkt-26.11.10 J4).

#### Scenario: A loop past the base is held whole when the memory is there
- **WHEN** the player's prefetch passes run over a loop whose frames exceed the 512 MiB base, with memory to spare, then an export claims the growth and ends, then the preview quality drops
- **THEN** the bound rises past the loop's bytes on the first lap and the later laps evict nothing; the claim brings the bound to the base at once and its end gives it back; the lower quality shrinks the bound; with the memory unknown the same loop evicts on every lap
- **TEST** t2393 (`src/libs/kt-engine/tests/frames_cache_growth.rs`)

#### Scenario: The cache's bound follows the ledger, and holds stay
- **WHEN** a cache asks for a loop's bound, a claim takes the growth while an entry is held, the claim ends, and the cache asks less
- **THEN** the bound is the base plus the grant; under the claim the cache evicts to the base at once and keeps the held entry; the grant comes back after it; the lower want evicts in the call
- **TEST** t2390 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: Only the asker grows, and its want goes with it
- **WHEN** the player's cache asks while a job's cache holds frames, and when a cache that asked is dropped before and after another asked
- **THEN** the job's cache evicts against its base; the dropped cache's want leaves the ledger, but a newer want stands
- **TEST** t2391, t2392 (`src/libs/kt-cache/src/lib.rs`)

### Requirement: A moment held final costs no decoded frame
The look-ahead SHALL skip every moment whose final frame the program holds for the current state — a
kept composite of the display's executor or a moment of the disk prerender — asking none of its source
frames and none of its stream history. The decoded-frame cache's want SHALL leave out the same moments,
in memory and on disk alike (a moment's key does not depend on what is decoded, capability `video-plan`):
the window and the loop without them, the window's peak forgotten when their number moves. The loop SHALL be
counted again when the held number fell, when it moved by a sixteenth of the loop, and at a lap's end, not on
every pass. A moment whose kept composite waits to be checked against an edit SHALL count as held until the check
answers, at most 200 ms after the edit; the prefetch SHALL ask for that check itself, and it SHALL go from the
playhead outward. A moment is held for the preview quality it was made at only. The cap still grows with what the window needs (kkt-26.11.10 J4) and never goes
below the cache's base.
Why: the cache audit (kkt-26.11.22 D2, cut 1) — on the heavy showcase the decoded frames held 7.9 GB of
10.7 GB resident: the window skipped the kept composites but not the disk prerender, and the want was a
peak and a loop counted over moments already held. Found-defects 965: while a kept composite's key contained its
decoded frames, leaving them out of the want lost the composites, and a loop that played from them at 21 frames a
second fell to 2; with the key of `durable-moment-key` it does not.

#### Scenario: Held moments neither decode nor count
- **WHEN** a loop over three 640×360 layers is walked by the prefetch passes once with nothing held, then with half its moments held
- **THEN** the loop's bytes without the held half are half the loop; with half held no source frame of a held moment is asked, and the cap comes down below the whole loop's while still holding the other half and its eighth
- **TEST** t3605 (`src/libs/kt-engine/tests/frames_cache_growth.rs`)

#### Scenario: A loop plays from its kept composites after its sources are evicted
- **PATH** put the loop region over four seconds of a dense edit → press Space → the first laps compose, the bars turn bright → let it play on → every lap plays whole, and the memory of decoded frames in Diagnostics has come down
- **WHEN** a player plays a loop whose frames exceed the cache's base for five laps on the test kit's executor, with a lap of another range between them that evicts the rest
- **THEN** once the loop is kept whole its sources leave the want and the cap is the base; the laps after that show every moment as a replay, ask no decode and report no incomplete frame, and no moment's key changes from lap to lap
- **TEST** t4112 (`src/libs/kt-engine/tests/moment_key.rs`)

#### Scenario: An edit elsewhere asks no decode, an edit here asks its own
- **WHEN** the loop of the scenario above plays from its kept composites, its sources evicted by another range, and a title outside it is edited, then a parameter of an event inside it
- **THEN** after the first edit no source frame of the loop is asked and the moments are confirmed from the playhead outward; after the second the changed moments' sources are asked within 300 ms, the moment on screen first, and the picture on screen is complete again
- **TEST** t4113 (`src/libs/kt-engine/tests/moment_key.rs`)

#### Scenario: A moment kept at one quality is not kept at another
- **PATH** play a loop until its bars are bright → raise the preview quality → the bars are dim and turn bright again as the loop plays → lower it back → the shown moments are there at once
- **WHEN** a loop is kept whole at one preview quality, and the quality is changed and changed back with nobody composing
- **THEN** at the other quality the bars draw none of it and the window asks its frames; back at the first a moment is shown without composing
- **TEST** t3608 (`src/libs/kt-engine/tests/moment_key.rs`)

#### Scenario: The held moments are not counted on every pass
- **WHEN** a 1500-moment loop fills its kept moments one by one over 1500 passes, then loses one
- **THEN** the loop is counted at most 18 times over the fill and once more for the loss, and the last want equals a count made then
- **TEST** t4114 (`src/libs/kt-engine/tests/frames_cache_growth.rs`)

#### Scenario: The stream pacing orders by the bound it has now
- **WHEN** a renderer build is paced by the player's cache and the cache's bound grows after the build
- **THEN** the order takes a quarter of the grown bound
- **TEST** t2394 (`src/libs/kt-engine/tests/frames_cache_growth.rs`)

### Requirement: A loop longer than a cache keeps a stable part of it
Every cache a playing loop reads lap after lap SHALL, when the loop is longer than its bound, keep a
stable part of the loop from one lap to the next instead of evicting by recency alone. The decoded-frame
cache, told of the player's loop and its laps (where the stream memo is told), SHALL stamp each entry
with the lap of its last use (a read, a look-ahead refresh, its insertion); an entry put into a full pool
holding no entry unused for two laps SHALL enter a window, and the victim SHALL be, in order: past half
of the pool's bound, the window's oldest entry already read; the oldest kept entry (one no recent lap
used, if any); the window's oldest. An unread entry of the look-ahead SHALL NOT be dropped for the
window's sake. Holds and pins SHALL stay stronger. The same rule SHALL hold for the audio pool. The front
memo (the outputs of the slots in front of a stream stage) SHALL be a stream memo of its own, reported
to the memory ledger as stream history with a 64 MB base, told the preview's loop and laps with the
preview's stream memo. No rule SHALL change a byte of a frame (invariant 11).
Why: loop-keeps-its-lap (rows 551, 542) — an LRU over a cycle longer than itself evicts exactly what the
next lap reads first: past its grant the frames cache decoded every frame of every lap, and the front
memo, a fixed queue outside the ledger, recomputed every front of a loop.

#### Scenario: A loop twice the bound keeps half of it
- **WHEN** a loop of 20 frames is read lap after lap through a cache bounded to 10, plain and told of the loop
- **THEN** the plain cache hits nothing on any lap; told of the loop, every lap from the second hits at least 4, the same number each lap, within the bound and a window of half of it
- **TEST** t2604 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: Stale entries go first, pins and holds stay
- **WHEN** entries outside the loop were unused for two laps, the loop fills the pool, then a held and a pinned entry stand while the loop runs on, then the loop is no longer kept
- **THEN** the stale entries go before any of the loop's, which are kept, not windowed; the held and pinned entries stay; no loop, no window
- **TEST** t2605 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: The player's look-ahead over a loop past the bound
- **WHEN** an 830 MB loop of three layers runs through the prefetch pass, the sizing and the composite's read with no memory to grow past the 512 MiB base, plain and told of the loop
- **THEN** the plain cache decodes every frame of every lap; told, every lap after the first decodes at most 650 of 900 frames, the same each lap, and no frame of the look-ahead is dropped unread
- **TEST** t2606 (`src/libs/kt-engine/tests/frames_cache_growth.rs`)

#### Scenario: The front memo is in the ledger and keeps a part of a loop
- **WHEN** the preview's renderer tells its loop and laps, and a loop of front outputs twice the front memo's bound is made and read lap after lap
- **THEN** the ledger's stream history base holds the front memo's 64 MB, and every lap from the second reads at least a quarter of the loop from it
- **TEST** t2608 (`src/libs/kt-engine/tests/stream_memo.rs`)

### Requirement: Every read of a file chooses its decoder per key
`FfmpegSource` SHALL read every video request — a frame, a span at one size, a span at several sizes — through
one rule: a run of keys goes to the decoder that reaches its first key by decoding on (the nearest), and goes
on while that decoder, standing at the run's last key, is the nearest that reaches the next key; every key
decides between decoding on and seeking. A fresh decoder SHALL open only when no open decoder is free to go —
each stands ahead of the key, has read a key of this request, or is the one a later key of this request
would be given — and while the file holds fewer than its picture allows (two for 4K, as many as fit two
4K pictures for a smaller file, at most four). Otherwise the free decoder standing longest unused goes, and
a decoder a later key of the request would be given is the last to be sent away. The choice is a function
of the requests, never of timing; a decoded frame does not depend on the decoder that read it.
Why: found-defects 712 (kkt-26.11.15 N2–N4): the heavy showcase's 20–30 s decoded 12,289 pictures for 1,924
used. Keys of two places of one file closer than 2 s were one run on one decoder, which walked from the
first to the second and sought back to the first in the next chunk; three places of a file thrashed two
decoders; the least recently used decoder sent away was often the next run's; a span at one size sought
only before its first key (decode-waste design D0–D4).

#### Scenario: Two near places of one file keep a decoder each
- **WHEN** thirty one-frame chunks each ask a 30 fps file with a keyframe a second at 1.0 s + n and 2.5 s + n
- **THEN** the decoders open at most three times and decode at most the first chunk's walk, two GOPs and the sixty frames (one decoder walking between them: thirty reopens, 1,845 pictures), and the frames equal a fresh source's
- **TEST** t2880 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: Decoders per file follow its picture
- **WHEN** thirty one-frame chunks each ask a 320×180 file at 1 s, 5 s and 9 s + n
- **THEN** three decoders serve them, at most three opens and three GOPs plus the ninety frames (two decoders: ninety reopens); a 4K, 8K or 3840×1608 file is allowed two decoders, a 2048×858 or 1080p file four
- **TEST** t2881 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: A decoder a later key of the request needs is not sent away
- **WHEN** four places of the file are asked in every chunk and every fifth chunk adds a key no decoder reaches between the second and third place
- **THEN** each stray key costs at most two opens (no cascade through the later places: sixty opens and 3,420 pictures with the least recently used rule)
- **TEST** t2882 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: A span at one size seeks per key
- **WHEN** one span at one size asks 1 s and 10 s of the file
- **THEN** at most two GOPs of pictures are decoded, not the 270 between (272 before), and both frames equal a fresh source's
- **TEST** t2883 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: A forward sweep keeps one decoder
- **WHEN** single frames at 0.2, 4.5, 9.0 and 11.5 s are read one request each, then one at 1 s
- **THEN** the sweep holds one decoder, and the key behind it opens a second
- **TEST** t2884 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

### Requirement: A source's YUV becomes RGB with its own matrix and range
The decode SHALL convert a YUV picture to RGBA with the matrix and range the picture's tags name, a
tag the picture lacks taken from the stream's codec parameters. A matrix tag swscale cannot convert
(unspecified, reserved, RGB, YCgCo, ICtCp) SHALL fall to the rule players use: a picture 1280 or
more wide or taller than 576 lines is BT.709, a smaller one BT.601; an unspecified range SHALL be
full only for a `yuvj*` pixel format. A picture whose resolved matrix and range are swscale's own
default (BT.601, the format's range) SHALL leave the conversion context untouched, so its bytes stay
those of every former build; the matrix and range SHALL be part of the context's key. RGB, grey and
palette pictures keep swscale's own conversion. Primaries are read and reported, not converted.
Disk caches holding decoded pixels SHALL carry a version that moves with the conversion: the
media index's thumbs (`THUMB_PIXELS_VERSION`, the older ones dropped on the first new write) and the
reel strips (`STRIP_ROW_VERSION`).
Why: found-defects 697 — every source was converted as BT.601, so a BT.709 HD file (most cameras and
phones) showed shifted colours in the preview and the export (source-colour-matrix design D1–D4).

#### Scenario: The tag wins, the rule fills in
- **WHEN** tags of every kind are resolved at HD and SD sizes, with and without a `yuvj` format, and a picture's unspecified tag meets the stream's
- **THEN** a tag beats the size, an unspecified matrix is BT.709 at HD and BT.601 at SD, the range is from the tag or the `yuvj` format, and the picture's own tag beats the stream's
- **TEST** t2890 (`src/libs/kt-ffmpeg/src/colour.rs`)

#### Scenario: The numbers are libavutil's on every major
- **WHEN** the colour numbers the rule uses are compared with the headers of FFmpeg 6, 7, 8 and 9
- **THEN** every one is equal
- **TEST** t2891 (`src/libs/kt-ffmpeg/src/colour.rs`)

#### Scenario: A BT.709 patch decodes to its colour
- **WHEN** a #C03020 patch written as BT.709 limited is decoded — tagged at 1280×720, tagged at 320×180, untagged at 1280×720 — by a frame read, at half size and in a span at two sizes
- **THEN** every centre pixel is within 3 levels of (192, 48, 32), where BT.601 gives (180, 33, 33), and the probe reports BT.709 limited, tagged or not
- **TEST** t2892 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: An untagged SD source keeps the former conversion
- **WHEN** an untagged 320×180 H.264 file and a JPEG still are probed and decoded twice
- **THEN** both resolve to BT.601 (the JPEG full range), the context is left untouched and both decodes are the same bytes
- **TEST** t2893 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: Thumbs of an older pixel version are not read
- **WHEN** the media index holds thumbs and a size written under an older pixel version, and a new thumb is then written
- **THEN** the size reads as absent until the new write, which drops every older thumb of the media and keeps the new one
- **TEST** t2894 (`src/libs/kt-media/tests/index_db.rs`)

### Requirement: The project's caches live in a folder beside it, one place per cache
A named project's caches SHALL live in a folder of its own beside it, `<project name>.kinetren-cache/`; two
projects of one folder SHALL NOT share it. One folder for every project (`<chosen>/kinetren-cache/`) SHALL be
only the person's choice in Preferences → "Persistent cache", kept in the start record; ticked or unticked, the
open project's caches SHALL go to the new place at once, its media index and reel previews carried as at Save As.
An earlier build's `kinetren-cache/` shared by a project folder SHALL be taken over when a project's own folder is
first made: renamed into it whole when no other living project lists it, otherwise left to the projects still
listed, and removed once every living project it lists has a folder of its own. Only a folder carrying the cache
tag SHALL be touched, and none the process holds open.
- **What it holds:** the media index, the reel previews, the persistent cache, the heard mix and the list
  of earlier renders. Each SHALL have a place of its own.
- **The persistent cache SHALL be one store** under `results/v<FORMAT>/<device class>/`: the FINAL frames
  (the disk prerender), with heavy sources' copies under the media's content id. It SHALL NOT store a stream
  stage's history. It
  SHALL keep no picture of a stage inside a chain or a layer before the composite.
  - Frames SHALL be keyed by `durable_hash` over the moment's whole plan, plus the decoder's major, the versions and WGSL hashes of the kernels
    that ran and `COMPOSITE_PATH_VERSION`. The whole build SHALL NOT be in the key.
  - `COMPOSITE_PATH_VERSION` SHALL change whenever the composite code outside the kernels changes, held by
    a guard test.
  - An entry whose key no longer matches SHALL be a miss and be removed when met. No store SHALL be swept
    at open.
- **What it never holds:** anything the project needs to open. Deleting the folder SHALL cost only
  recomputation.
- **Marking:** the folder SHALL carry a `CACHEDIR.TAG` and a `README.txt` that says it may be deleted.
- **Fallback:** where the project's folder cannot be written at all, the folder SHALL be made under the
  user's data folder (`project-caches/`), under the same cyclic rule, and a notice, the project's facts
  and the trace SHALL name the place and the reason. The same place SHALL serve an untitled project.
- **Untitled project:** its folder SHALL move to the new place on the first save.
- **Old stores:** an old sidecar (`<name>.ktindex.db` with `-wal` and `-shm`) SHALL be imported in the
  background on the index lane and then deleted; an unreadable one SHALL be deleted after three tries.
  The former `<data>/render-cache` SHALL be deleted at the first start.
- **Cyclic writing:** a folder's room SHALL be the smaller of its cap and the disk's free space less a
  reserve. A write that does not fit, or that the system refuses for lack of space, SHALL first drop the
  least recently used entries:
  - first the persistent cache, the heard mix and the source copies in one order, the lowest value per byte
    first (the measured cost saved per read × the reads in this project ÷ the bytes; least recently used
    breaks a tie);
  - then the reel previews and the media index, least recently used first;
  - never a frame this process used in the last minute.

  If nothing can be dropped, the write SHALL be skipped and counted, never failing a gesture. The first
  drop of a session in a folder SHALL post one notice naming the folder, with a way to Preferences → "Persistent
  cache". Nothing SHALL scan or trim at rest.
- **The registry:** every cache folder SHALL be listed in a registry in the user's data folder, with its
  size and its projects.
- **Threads:** no cache SHALL be written by the UI thread.

Why: kkt-26.11.20 line 19 ("we will not have everything stored in one sqlite base but a subfolder in the project
folder with different caches, with the same preview cache"). kkt-26.12.05 H8 (found-defects 1154): one folder per
project FOLDER became a `Documents/kinetren-cache` every loose project shared — "I am against this being the
default, but not against such a common cache in principle if the user wants it in the settings". One unbounded SQLite file made a lock or a broken
write cost every cache of a project (t872), and the prerender of every project shared one cap in the
user's folder (project-cache-folder D1–D5). kkt-26.11.20b line 2 ("THE POINT … IS IN CACHING SO THAT HEAVY EFFECTS ARE
NOT COMPUTED": the effects' results are the store's point, D1b); line 4: "a folder that does not accept it is cyclic
writing with a cleanup of the old crap and an alert in the notices" (D3, D4).

#### Scenario: The folder, its marks and its fallback
- **WHEN** a project in a writable folder, one in a read-only folder and an untitled one each open and cache a clip's peaks
- **THEN** the first has its own `film.kinetren-cache/` with `CACHEDIR.TAG` and `README.txt` beside it; the second and third cache under the user's `project-caches/`, and their facts and trace name why
- **TEST** t3824 (`src/libs/kt-media/tests/cache_folder.rs`), t3825 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: A broken entry costs only itself
- **WHEN** an entry is truncated, another's header names a foreign kind, and a third is written by two processes at once
- **THEN** the first two are misses and are removed, every other entry still hits, and the third reads back whole
- **TEST** t3826 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: Two processes opening one folder at once both succeed
- **WHEN** two processes open one existing folder at the same moment, again and again (the write probe of each open meets the other's)
- **THEN** every open succeeds: the probe's names are the caller's own, and no open of an existing folder answers NotFound for a neighbour's probe (found-defects 1460)
- **TEST** t4842 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: The registry and a synced folder
- **WHEN** two projects in two folders are opened, and a third lies in a folder marked as a Dropbox root
- **THEN** the registry lists the three folders with their projects and sizes, and the third folder carries the "do not sync" attribute
- **TEST** t3827, t3828 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: Delete while the media are indexed leaves the folder empty
- **WHEN** the person presses Delete in Preferences (or `kt-cli cache clear` runs) while a job is computing for the folder: an index of a file, a thumbnail, a series of a file, a proxy copy
- **THEN** what that job computed is not written into the cleared folder: a job begun before the clear (`cache_folder::job`, a copy's `Folder::cleared_since`) writes nothing there, by `write` or `append`, and a copy stops and drops its file; a job begun after the clear writes as before (found-defects 1171)
- **TEST** t3679 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: An old sidecar is imported once
- **WHEN** a project with a `.ktindex.db` from the former build is opened, and separately one with a locked and one with a garbage sidecar
- **THEN** the peaks, packet index, thumbnails (those of this build's pixels alone), loudness, sync offsets and reel previews are read from the new folder without decoding, and the three sidecar files are gone; the locked one is kept for the next open, the garbage one is deleted, and nothing waited for the import
- **TEST** t3831, t3832 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: A full folder writes in a cycle and says so once
- **WHEN** a folder with a small cap holds mix runs, picture results, copies and media entries of several ages, new picture results keep arriving, a write meets `ENOSPC` from a test file system, and the loop being played was used a moment ago
- **THEN** each write first drops the entries of the lowest value per byte among the results, the mix and the copies (a cheap old frame before a costly one), then reels and media by last use, the loop's frames stay, the `ENOSPC` write recounts the room, drops and succeeds on its retry, one notice names the folder for the session, and at rest nothing is scanned or dropped
- **TEST** t3835, t3836, t3837 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: A moved, saved or copied project keeps what it can
- **WHEN** an untitled project with peaks is saved; a project folder with two projects is renamed; a project is saved as into another folder, and as beside the first
- **THEN** the untitled cache is in the new folder after the save; each of the two projects has its own folder, and after the rename both hit with no file hashed again; each copy's folder is its own and holds the media and reel entries and no prerender
- **TEST** t3838, t3839, t3840 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: An earlier build's shared folder is taken over, and sharing is a choice
- **WHEN** a project alone in an earlier build's `kinetren-cache` opens; two living projects listed in another open one after the other; a third such folder is listed only by a project that has its own; the person chooses one folder for every project, then takes the choice back
- **THEN** the first gets the old folder whole by a rename, its media hitting with no hash; the second folder stays after the first project leaves its list and is renamed into the second project's; the third is removed; with the choice both projects name `<chosen>/kinetren-cache`, without it each its own
- **TEST** t3650 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: One cache folder for every project is ticked in Preferences
- **WHEN** a saved project is open, Preferences → "Persistent cache" shows "One cache folder for every project" unticked; it is ticked and a folder picked, Change… picks another, then it is unticked
- **THEN** unticked, the project's caches are in its own `<name>.kinetren-cache`; ticked, the picked folder's `kinetren-cache` is said under the box, kept in the start record, and the project's caches go there; Change… moves them to the other; unticked again, the line goes and they are beside the project
- **PATH** Edit → Preferences → section “Persistent cache”: the box unticked → tick it, pick a folder in the dialog: its `kinetren-cache` is said under the box → Change…, pick another: that one is said → untick: the line goes
- **TEST** t3651 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A folder the program removes is let go first
Before the program removes a folder it made, it SHALL let go of the handles it keeps in that folder, whatever
lane keeps the folder — the owner lock of an untitled project's cache folder first of all. A file a decoder of
this process is still reading or writing at that moment, the folder's `lock` of a drop cycle in flight at the
save, and a file another program holds, SHALL be left to the system's answer, and a later pass or the next
start SHALL take it. When the system still refuses the removal, the program SHALL say so in one record of its
trace: the folder and the system's answer. A folder the program let go this way SHALL make nothing under its
old name, whatever lane still holds it: an entry written through it keeps nothing, and an owner that writes its
own files is refused. An untitled folder that has no owner and was named more than an hour before SHALL be taken
by the next start's sweep.

Why: found-defects 1044 — Windows removes no file while a handle holds it, Linux unlinks it. The cache folder
of an untitled project stayed in the person's data folder after the project's first save until the next start's
sweep, and nothing said so. Found-defects 1049: a lane that still held the folder made it again without an
owner, and no sweep took it.

#### Scenario: An untitled cache is gone after the first save while a lane holds it
- **WHEN** an untitled project with peaks, reel previews and picture results is saved for the first time while a lane still holds the folder of its caches
- **THEN** the cache is in the new folder after the save with nothing hashed or computed again, the program no longer holds the owner lock of the untitled folder, and that folder is gone on every system
- **PATH** a project that had no name (clips in the bin, the preview played) → File → Save project → name it → Save: the caches are beside the new project's file, and the folder `untitled-…` is gone from `project-caches` in the data folder (on Windows too; before kt26.12 it stayed until the next start)
- **TEST** t3838 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: A refusal of the removal is said
- **WHEN** the system refuses the removal of the untitled folder after the carry (a file of it still open, its parent taking no change)
- **THEN** the cache is in the new folder all the same; one record of the trace names the folder and the system's answer, and `kt-cli trace` prints the line; the folder stays for the next start's sweep
- **TEST** t4805 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: A late write through the forgotten folder makes nothing
- **WHEN** a lane still holds the untitled folder after the first save and writes through it: an entry, an append, a store's own files, the stamps
- **THEN** nothing is made under the untitled name (before kt26.12 the folder came back without an owner and no start's sweep took it); the project's folder has what was carried and nothing of the late writes; a folder opened by its path afterwards is a new one with an owner
- **TEST** t4804 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: An old untitled folder without an owner is swept
- **WHEN** an untitled folder without an `owner` file was named two hours ago, and another a minute ago, and the start's sweep runs
- **THEN** the old one is taken; the young one stays (it may still be being made)
- **TEST** t4806 (`src/libs/kt-media/tests/cache_folder.rs`)

### Requirement: The media index is kept by content, one file per entry
The media index SHALL be kept under `media/` of the cache folder, in a folder per content id (the xxh3-128
of the whole file). A path map (path, size, modification time → content id) SHALL spare the hash on every
open; a path inside the project folder SHALL be written relative to it.

The identity rule SHALL stand:
- if the size and modification time match, the entry is trusted;
- otherwise the file is hashed: an equal content id is reused, and another is another entry.

Each entry SHALL be one file:
- with a header that names its kind, the kind's version, the length and a checksum;
- written to a temporary name and renamed.

A header that does not verify, or another version of the kind, SHALL be a miss, and the file SHALL be
removed. The rest SHALL be untouched. Further rules:
- the packet index SHALL be kept, so a second opening does not scan;
- analysis numbers SHALL be stored as integers ×100;
- a sync offset SHALL be keyed by both content ids, so a replaced file on either side misses;
- the reel previews SHALL be kept under `reels/` by (reel, revision, file fingerprint).

A cache error SHALL fall back silently to the ordinary opening. The UI thread SHALL NOT touch the index.
Every one of several threads of one process opening the folder at the same moment SHALL succeed, and no
read or write of an entry SHALL wait for a lock of the folder: its one lock is for the cycle's drops and the
map's compaction, and it is only tried.

Why: the sidecar's rules (defect j; a schema bump wiped every media's index; f64 drifted in the last
digit; a uniform delete missed the second side of a pair) hold over files. A kind's version replaces the
whole-file schema bump, and the content id survives a renamed project folder, which the path-keyed rows
did not (project-cache-folder D1, D2).

#### Scenario: Invalidation by content
- **WHEN** the content of a file has changed; the mtime is touched without a change of content; an entry file is corrupt
- **THEN** only the entries of this media are recomputed (the neighbours are intact); the hash matched — reuse; the corrupt entry is removed and recomputed without a panic
- **TEST** t16 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: A locked or half-written entry is a miss, not a broken index
- **WHEN** an entry is being written by another process (its temporary file present, the final name absent); then a garbage file stands under an entry's name
- **THEN** the first is a miss that leaves the writer's file alone and is reused once renamed; the garbage file is removed with no other entry touched (the SIGBUS of the former SQLite file, seen in t640 under load, has no counterpart)
- **TEST** t872 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: A dozen threads open one folder at once
- **WHEN** twelve threads released by one barrier open the same new folder and each write an entry, twenty times; then the same twelve open it again
- **THEN** every opening succeeds and every entry is there
- **TEST** t1171 (`src/libs/kt-media/tests/index_db.rs`); its UI consequence — the second opening renders the reel zero times — t640 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A held lock of the folder stands in nobody's way
- **WHEN** another process holds the folder's lock and does not let go (its disk does not answer), and two threads each open the folder, note a new content, write a loudness and read it back, a hundred times
- **THEN** both finish with no error, the map is compacted by no one, and compacts at the next note once the lock is free (before: one connection's fsync under SQLite's locks made the others outwait the busy timeout)
- **TEST** t1460 (`src/libs/kt-media/tests/sidecar_stall.rs`)

#### Scenario: The batch index survives opening
- **WHEN** the file is opened a second time with the same cache folder; the file has changed
- **THEN** the second opening does not scan, the index is byte-for-byte equal to a fresh one and functionally equivalent (keyframe_before, sample-accurate audio); the changed file is rescanned
- **TEST** t34 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`)

#### Scenario: Analysis entries are exact, invalidation is two-sided
- **WHEN** loudness and sync offset are written and read; the file is replaced
- **THEN** the round trip is byte-exact (integers ×100); for the replaced file the loudness and ALL pairs involving it miss, a foreign pair still hits; the observer of the pyramid sees every burst and does not change it
- **TEST** t401, t402, t401b (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: The reel preview is keyed by content (container: capability `compositions`)
- **WHEN** a reel without a file puts frames and peaks into the cache folder
- **THEN** the key is (reel, revision, file fingerprint); any divergence → None, one version per reel of a project; removing a media's entries does not touch the reels; two projects of the folder with a reel of the same id keep their own, and neither's edit or prune takes what the other shows
- **TEST** t639 (`src/libs/kt-media/tests/index_db.rs`)

#### Scenario: A renamed project folder still hits
- **WHEN** a project folder holding its media is renamed and the project is opened again
- **THEN** every media entry hits through its relative path line, and no file is hashed
- **TEST** t3829 (`src/libs/kt-media/tests/cache_folder.rs`)

#### Scenario: An untitled project caches its media
- **PATH** File → New → drag two clips into the bin: their waveforms and filmstrips draw → close the bin and open it again: they draw at once, with no Loading
- **WHEN** clips are added to an untitled project
- **THEN** peaks and thumbnails are read back from the user folder's cache after the bin is reopened, with no decode
- **TEST** t3830 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A cached source carries the identity of what it decodes
Each source raised for live playback SHALL have an identity in the decoded-frame cache: a file's name, size and
modification time read when the file was opened; a generator's values and the key of what it hears; a synthetic
source's parameters; for any other source, and for a file whose metadata could not be read, a number unique in the
process. The identity SHALL be set in the same step that drops the source's entries of another identity, by the thread
that will insert, and an insert that names another identity SHALL be refused; so every entry of a source was decoded
from its current identity, and a frame and its identity are read in one step. Identities SHALL be read off the
interface's, the compose and the prefetch threads (no file is asked for its metadata while a plan is built).
Dropping a source's bytes alone (`invalidate_source`) SHALL keep its identity.
Why: found-defects 965, 1062, 1063 — the key of a finished frame needs to know what an absent frame would be, and
took it from the project and the disk, which may already be ahead of the decoder.

#### Scenario: The identity and the entries move together
- **WHEN** a source is adopted, frames are inserted under its identity, it is adopted again under the same identity and then under another, a late insert of the first identity arrives, the source's bytes are invalidated, and it is forgotten
- **THEN** the frames stay over the same identity and go with another; the late insert is refused; the invalidation drops the bytes and keeps the identity; a forgotten source has none and its frames are named by serials
- **TEST** t4110 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: What a source answers for its identity
- **WHEN** one file is opened twice, copied under another name, touched and opened again, and removed after it was opened; a source's file is replaced under its path and a read then asks a second decoder; a generator is opened, retuned and retuned back, and given another heard series; two placeholders are raised
- **THEN** the two opens agree; the copy and the touched file differ; the removed file keeps its answer; the source keeps one decoder, and every frame it gives is the old file's; the generator's identity moves with its values and returns with them, and moves with the series; the placeholders differ from each other and are not durable
- **TEST** t4111 (`src/libs/kt-media/tests/identity.rs`)

### Requirement: A source copy is an intra-frame copy as long as its original
A source copy in the persistent cache SHALL be written by an offline job with its own short-lived source as a QuickTime
file (`media/<content id>/copy-<w>x<h>.p<version>.mov`, the version of the decode's pixels; a copy of another version SHALL not be read and SHALL go) whose video is H.264 with every frame a keyframe at the size the adaptive
rule asks, and whose pictures carry the original's own timestamps one for one; it SHALL hold no sound: a media that
plays from a copy SHALL read its sound from the original. It SHALL lie in the project's cache folder. The job SHALL run at background priority, pause while the transport plays or an export
runs, be cancellable at any moment leaving no partial file, and record its binding keyed by the original's identity.
A camera's copy SHALL be accepted only when its duration and frame count match the original within one frame and its
audio length within one burst; otherwise it SHALL be refused naming what differs.
Why: invariant 5 (offline sources); F-MED-002 — a grid-timed copy drifts on fractional rates, and Matroska's
milliseconds are another picture on a grid that meets the true time; the sound is not what decodes slowly, and a copy
of it is a second thing that can differ; the owner's A14 — the caches live in the project's folder.

#### Scenario: A copy of fractional-rate footage matches the original
- **WHEN** a copy is made of a 23.976 fps, 10-bit HEVC fixture with a 5.1 audio stream, and of a VFR fixture
- **THEN** every picture's pts equals the original's, the duration equals the original's to the tick, every frame is a keyframe, the audio of the source on the copy is byte-equal to the original's, its pictures are the original's at the copy's size within the codec's tolerance, and the file lies under the project's cache folder
- **TEST** t3440 (`src/libs/kt-media/tests/persistent_cache_copy.rs`)

#### Scenario: Cancel and pause leave no trace
- **WHEN** a copy job is cancelled halfway, and another is running when Play is pressed
- **THEN** no temporary or copy file remains; the running job makes no progress while playing and resumes on pause
- **TEST** t3441 (`src/libs/kt-media/tests/persistent_cache_copy.rs`)

#### Scenario: A mismatched camera copy is refused with its reason
- **WHEN** a camera copy one second shorter, and one with a different frame count, are offered
- **THEN** both are refused, the message names the duration and the frame count respectively; a matching one is accepted and bound
- **TEST** t3442 (`src/libs/kt-media/tests/persistent_cache_copy.rs`)

### Requirement: A source copy's size follows the preview and only heavy sources get one
In the mode "As in the preview" a file's wanted copy size SHALL be its decode step at the current preview quality,
clamped to at most 1/2 and at least 1/8 of its native; at a preview quality of 1/1 the original SHALL play. A copy at
least as large as wanted SHALL be used; a smaller one SHALL be used while a background job makes the wanted size, and
SHALL be deleted after the swap; lowering the quality SHALL start no job. In the modes 1/2 and 1/4 the size SHALL be
that fraction; in the mode Off no copy SHALL be read. Without a click, only costly files SHALL get a copy: a long-GOP
codec above 1920×1080, or one the player measured decoding slower than real time at the wanted size.
Why: the owner, A10 — "as we play in the preview so we store? and if the best quality was chosen we render better than what is there".

#### Scenario: Raising the quality makes a better copy, lowering costs nothing
- **WHEN** a costly 4K file plays at preview 1/4 with "As in the preview"; the quality is raised to 1/2; then lowered to 1/8; then raised to 1/1
- **THEN** a 1/4 copy is made and read; at 1/2 the 1/4 copy keeps playing until a 1/2 copy is ready, then the 1/4 file is gone; at 1/8 no job starts and the 1/2 copy is read at 1/8; at 1/1 the original plays; a cheap intra-frame file never gets a copy
- **TEST** t3449 (`src/libs/kt-engine/tests/persistent_cache.rs`)

### Requirement: Reading a source copy changes sharpness, never framing or sound
A source opened on a source copy SHALL report the original's native size, pixel aspect, frame rate and duration, and
deliver pictures at the copy's size as a lower decode step; conform, geometry, masks and the frame plan SHALL be the
same with and without copies. Switching SHALL replace the PICTURE of a source through the one swap path without moving
the playhead or resetting the effects' state: the source's decoded pictures and the composites made of them go by its
identity, its decoded sound and the kept final mix stay. A composite made from a copy SHALL never be stored under the key of a composite of the
original, in memory or on disk.
Why: invariant 4 — one truth of coverage; invariant 7 — the plan is the same; a disk tier keyed by the original file
would replay copy frames after a restart.

#### Scenario: The same plan, a softer picture
- **WHEN** a project with a fit-conformed 4K event, a mask and a corner-pin is planned with the original and with a 1/2 copy at preview 1/1
- **THEN** the layer geometry, masks and the fx chain of the plans are equal; only the decode size differs; the composite of the copy differs from the original's only within the copied picture (its pixels against the original's 1/2 decode: t3440)
- **TEST** t3443 (`src/libs/kt-engine/tests/persistent_cache.rs`)

#### Scenario: Toggling while paused and while playing
- **WHEN** source copies are switched on and off during playback of a slowed-reverb event and on a pause
- **THEN** the playhead does not jump, the audio has no reset (the effects' state objects are the same), the coverage bars of the swapped sources' pictures empty and refill, their sound and the other sources keep theirs
- **TEST** t3444 (`src/libs/kt-engine/tests/persistent_cache.rs`)
- **TEST** t3612 (`src/libs/kt-cache/src/lib.rs`)

#### Scenario: The disk tier keeps copy and original apart
- **WHEN** a slow moment is prerendered to the disk tier with copies on, the player is restarted with copies off
- **THEN** the moment is not restored from the copy's entry; it composes from the original and keeps its own entry
- **TEST** t3446 (`src/libs/kt-engine/tests/persistent_cache.rs`)

### Requirement: A picture decoded on the device is the processor's picture
A video picture decoded on the device (VAAPI, D3D11VA) SHALL be laid out, by an exact copy, in the pixel
format the processor's decoder gives for the same stream (NV12 → yuv420p or yuvj420p, P010 →
yuv420p10le) with its time and colour tags, before the one conversion every picture takes, so that the
colour rule, the conversion context's key and every RGBA byte are those of the processor's decode. No
cache key, durable key, pixel version or build salt SHALL name the decoder.
Why: device-decode-sources D1 — H.264, HEVC, VP9 and AV1 define their decoded samples exactly; the only
difference between the two decodes was our NV12 conversion path (mean 1.46, t3129), and a key that does
not name the decoder (invariant 4) must not hold two different frames.

#### Scenario: The device decode equals the processor's byte for byte
- **WHEN** a file the fake VA driver's encoder wrote (8-bit, and a 10-bit P010 variant where the driver writes one) is read out of order at full size, at a decode step and in a span at two sizes, once on the fake device and once on the processor, on every installed FFmpeg major
- **THEN** every RGBA frame is byte-for-byte equal between the two, the device read names `vaapi <node>` and the processor read names the processor
- **TEST** t3300 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: The layout copy is exact
- **WHEN** synthetic NV12 and P010 pictures with odd widths, a bottom crop and full-range tags are laid out as yuv420p, yuvj420p and yuv420p10le
- **THEN** every sample equals the source sample (P010 shifted right by six), the tags and the time are kept, and the line padding is never read
- **TEST** t3301 (`src/libs/kt-ffmpeg/tests/device_layout.rs`)

### Requirement: A file decodes on the device only when its decode is exact and proven
A file's video SHALL decode on the device only when its codec defines exact decoding (H.264, HEVC, VP9,
AV1), its flavour is one the device takes (4:2:0, 8 or 10 bit, offered by the decoder's format list), it
has no top or left crop, and its first keyframe decoded on the device equals, laid out, the processor's
decode of it. The decision SHALL be made once per file identity and device per process, and SHALL be a
function of the file; any other file decodes on the processor and the source's report SHALL name why. A
device decode error after the decision SHALL reopen that decoder on the processor at the same keyframe (after a
jump, the one the jump went to), mark the file processor-only for the process and name the fault; the frames SHALL
not change. A picture the decoder marks damaged SHALL be such an error, and a device part that fails to open SHALL
leave the processor's decoder, never fail the read. Segments of the disk tier SHALL share one proof per device and
coding (codec, size, parameter sets); what one is refused for SHALL be its own, unless the device's samples differ.
The first file of a flavour (device, codec, profile, sample format, scan) SHALL be proven in a throwaway process
first; where there is none (Windows), a mark SHALL lie on the disk while that proof runs, and a start that finds it
SHALL turn "Decode video on the card" off and say so once. Whoever asks of one device or flavour at once SHALL share
one answer, and a wait that ran out SHALL stand for a minute at most.
Why: device-decode-sources D2, D6 — MPEG-2/MPEG-4 Part 2 allow IDCT mismatch, libavcodec cannot crop a
hardware frame at its top or left, a driver can deviate from the standard, conceal damage in its own way, or fault
and take the editor with it at every opening of the project.

#### Scenario: The eligibility table
- **WHEN** streams of H.264 4:2:0 8-bit, HEVC Main 10, H.264 4:2:2, MPEG-2, MPEG-4 Part 2, ProRes and an H.264 with a top crop are asked whether they may decode on the device
- **THEN** the first two may, each other one is refused with its reason (flavour, inexact codec, no device decode, crop)
- **TEST** t3302 (`src/libs/kt-ffmpeg/tests/device_layout.rs`)

#### Scenario: A device whose samples differ is not used
- **WHEN** the fake VA driver is told to change one sample of each picture it decodes, and a file is opened for the preview
- **THEN** the proof fails, every decoder of the file decodes on the processor, the report names "samples differ", and the frames equal the processor's
- **TEST** t3303 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: A device that faults mid-stream hands over to the processor
- **WHEN** the fake VA driver fails the tenth picture's decode of a file read forward
- **THEN** the read completes, every frame equals the processor's decode, the decoder reopened on the processor once, and the report names the fault
- **TEST** t3306 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: A device lost after a jump goes on from the jump
- **WHEN** the fake driver refuses the first picture of the decoder a backward jump in a 300-picture file opened
- **THEN** the frames equal the processor's and fewer than 20 pictures were decoded for the two asked
- **TEST** t3620 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: A driver that faults in the decode ends the trial only
- **WHEN** `kt-cli probe --decode-check` and an export run over a file with a driver that ends the process that decodes on it; then with a healthy one
- **THEN** both end well, the first names the crash in a test process and decodes on the processor; the healthy one decodes on the device
- **TEST** t3621 (`src/apps/kt-cli/tests/cli.rs`)

#### Scenario: A run that ends in the first proof is told of at the next start
- **WHEN** a process that hosts no trial is ended by the driver in its first proof, with a mark set; the next start reads the mark; a healthy proof runs with the mark set
- **THEN** the mark names the device and the flavour, the choice is turned off and kept, it is said once; the mark of a process that lives is not taken; the healthy proof leaves none
- **TEST** t3622 (`src/libs/kt-media/tests/segment.rs`), t3628 (`src/apps/kt-app/src/welcome_prefs_tests.rs`)

#### Scenario: A damaged picture is not the device's to give
- **WHEN** a picture carries the corrupt flag or decode error flags, on every FFmpeg major
- **THEN** it is known as damaged
- **TEST** t3624 (`src/libs/kt-ffmpeg/src/lib.rs`)

#### Scenario: Segments of one coding are proven once
- **WHEN** three segments of one encoder at one size are read on the fake device
- **THEN** the driver sees one proof and every segment's reader is on the device
- **TEST** t3626 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: A segment's fault is its own
- **WHEN** the fake driver refuses one decoder of one of two segments of a coding
- **THEN** every frame equals the processor's, that segment is the processor's from then on, and the other is still the device's
- **TEST** t3629 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: A device that differs is found once for a coding
- **WHEN** two segments of one coding are opened on a driver that changes a sample of every picture
- **THEN** the driver sees one proof and both segments decode on the processor
- **TEST** t3630 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: A verdict is asked once
- **WHEN** eight threads ask of two things at once, and the answer is a wait that ran out; a minute later one is asked again and passes
- **THEN** each was asked once; the second asking replaces the first, and the pass stands
- **TEST** t3627 (`src/libs/kt-ffmpeg/src/lib.rs`)

### Requirement: One decode device per process; decoders and their surfaces stay with their owner
The process SHALL open its decode device once, under the per-node verdict, and every device decoder SHALL
hold a reference to it; each decoder's surface pool SHALL be created by and live with that decoder, owned
by the thread that owns the decoder (invariant 5). The preview's sources and the export's sources SHALL
open their decoders this way; thumbnails, filmstrips, bin scrubbing and stills SHALL decode on the
processor.
Why: device-decode-sources D3, D9 — a VA display per decoder (today's `open_hw`) multiplied by a worker
per source and up to four decoders per file; a single picture does not repay a device decoder's open.

#### Scenario: Four threads share one device
- **WHEN** four sources of fake-driver files are read at once on four threads, each with two decoders
- **THEN** the driver counts one display initialisation, every decoder decodes on it, and every frame equals the processor's decode
- **TEST** t3304 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: Who opens on the device
- **WHEN** the preview's worker opens a fake-driver file, an export opens it, and the thumbnail service, the filmstrip and a still open theirs
- **THEN** the worker's and the export's sources report the device, the thumbnail, filmstrip and still decodes report the processor; on a machine with no render node every one reports the processor and why
- **TEST** t3309 (`src/libs/kt-media/tests/segment.rs`), t3310 (`src/apps/kt-app/src/thumbs.rs`)

### Requirement: Device decoders live within the memory ledger
A device decoder's surface pool SHALL be counted in the ledger's fixed tenant `Surfaces` and SHALL fit, with the
pools already held, in a bound of at most 1 GiB and at most a quarter of the memory available when the decoder opens.
A decoder whose pool does not fit SHALL open on the processor, say so, and ask again at its next backward reopen; a
decoder on the device SHALL stay on it across a reopen. An export's claim SHALL not change the bound. A render's
decoders SHALL be counted under a bound of their own, the same size, which no preview fills; and when a preview's
pool does not fit, the preview's sources that read no picture for two seconds SHALL give their surfaces back and ask
for them again at their next read. A decoder opened
later for the same source SHALL take the settings the source was opened with. None of it SHALL change a byte of a frame.
Why: device-decode-sources D4, D6; found-defects 1064 — a 4K H.264 decoder holds 17+ surfaces of 12 MB; Vegas's NVDEC is
reported to take all video memory, Resolve uses the device only while memory is left (F-MED-010). A growing tenant is
granted nothing while an export lives, so the export would never decode on the device; and a render's second decoder of
a file took the preview's settings, being opened outside the render's scope.

#### Scenario: A pool that does not fit decodes on the processor with the same frames
- **WHEN** the bound takes the pools of two device decoders of a file and not a third; a backward seek reopens each; a claim is taken; another source's decoder is dropped and the third reopens
- **THEN** two decoders report the device and the third the processor with the room it lacked; the kinds survive the reopen and the claim; after the drop the third's reopen is on the device; every frame equals the processor's decode; after the source's drop the tenant holds zero bytes
- **TEST** t3305 (`src/libs/kt-media/tests/segment.rs`)

#### Scenario: A render has room of its own and a resting preview gives back
- **WHEN** a preview source holds the whole bound, a second preview and a render open the same file, and the first rests
- **THEN** the second preview decodes on the processor, the render's decoders (the later one and the reopened one too) are on the device; at rest the first's surfaces are free, both read on with the processor's frames and the room is taken again; a worker's source is asked to rest only after two seconds without a picture, once
- **TEST** t3623 (`src/libs/kt-media/tests/segment.rs`), t3625 (`src/libs/kt-engine/tests/scheduler.rs`)

#### Scenario: A source's later decoder keeps the source's settings
- **WHEN** a source is opened under a render's settings (3 threads, the device off) and a span read on another thread, outside the scope, opens its second decoder
- **THEN** the second decoder has 3 threads and decodes on the processor
- **TEST** t3305 (`src/libs/kt-media/tests/segment.rs`)

### Requirement: Every source of a preview or an export opens through one factory call
The preview's, the render window's and kt-cli's sources SHALL open through `factory::open_source(path, index,
purpose)`, which decides the device (eligibility, the setting, the ledger) in one place. Thumbnails, the
filmstrip and stills SHALL keep their own software opens.
Why: the sources opened at four places (`util.rs` through the factory, `render_dialog.rs` `open_all`,
kt-cli's `open_render_sources` and `open_sources`); a rule decided at one of them would not reach the
others (device-decode-sources D6).

#### Scenario: The four openers ask the factory
- **WHEN** the preview, the render window's source list, kt-cli `export` and kt-cli `probe --time` open the same fake-driver file, and a facts query and the audio-reactive series open it too
- **THEN** each source names the same decoder kind and reason, the render window's source reads the packet index instead of scanning the file, and the last two open no device decoder
- **TEST** t4102 (`src/libs/kt-media/tests/segment.rs`)

### Requirement: The disk frames tier says its state where the person looks
The Persistent cache control SHALL name the frames tier's state: what it keeps, writing, off, and which encoder writes
(the processor's where no hardware encoder opens, said as such); a narrow row SHALL show the state as an icon with the reason in its hover, never a
longer control. The timeline's rendered-run bar SHALL draw moments kept on disk in a darker band of the colour of moments
kept in memory.
Why: the owner, kkt-26.12.05 z3 (H13) — the frames folder stayed empty after rendering regions and "in the ui I found no traces
of the render cache anywhere"; z4 — an over-long control in the same row. cache-graphs D3.

#### Scenario: The four states and the band
- **WHEN** the tier writes a heavy loop while it plays with no hardware encoder, then with the fake VA driver, then is switched off, in a wide and a narrow row
- **THEN** the control reads "writing — processor encoder" while playing, then what it keeps; with the driver it names the hardware encoder; switched off, nothing stands beside the switch's own "Off"; the narrow row shows an icon with the same words in its hover; the kept moments draw in the darker band
- **PATH** open a heavy project with a loop over the heavy events → Play → after a few laps the control beside the preview quality reads "Persistent cache: writing" and the rendered bar over the heavy events turns the darker band while it plays → Pause → it reads "kept 12 MB" → hover the control → the status line names the folder and the encoder
- **TEST** t4522 (`src/apps/kt-app/src/layout_tests.rs`), t4523 (`src/apps/kt-app/src/layout_tests.rs`)

### Requirement: A panic in a pump does not end its queue
A service's pump that panics SHALL be run again for the items behind the one that panicked, at most a bounded
number of runs in a row without a kick.

#### Scenario: A broken item among three
- **WHEN** the second of three items panics, and when a pump panics at every run
- **THEN** the third item is done, and the other pump stops after the bound
- **TEST** t3265 (`src/libs/kt-time/src/sched/tests.rs`)
