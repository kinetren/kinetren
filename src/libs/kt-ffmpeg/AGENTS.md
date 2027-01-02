# kt-ffmpeg — FFmpeg at run time

Capability: `media-index` (requirement "FFmpeg — loaded at run time, the binary does not link
with libav*"), `export` (the encoder cascade).

- **No linking, ever** (invariant 10). `build.rs` generates only TYPES and constants per major
  (6/7/8/9) from the vendored headers, for the cargo TARGET (`--target=$TARGET` to clang; never
  decide by `cfg!(…)` in a build script — that is the host). Functions are resolved at run time
  (`api.rs`).
- **Search plan, then open** (`search.rs`, `loader.rs`; windows-build design D2). The plan is
  PURE over `search::Env` and works on strings with the planned OS's rules, so the Windows
  plan is tested on Linux (t844, t845) — keep every new rule inside the plan.
  - Linux: `KINETREN_FFMPEG_DIR` first, then the system libraries by SONAME, newest major first.
  - Windows: FOLDERS in a fixed order (chosen folder, `KINETREN_FFMPEG_DIR`, next to the exe,
    the download root's version folders, `PATH` with winget's `Links` followed, known scoop/winget/`C:\ffmpeg`
    places). The order of folders beats the order of majors.
  - Every rejected candidate keeps its reason (`Reject`): the report is what a person reads.
- **One folder, dependency order.** The five libraries load by FULL PATH from one folder in
  `LOAD_ORDER` (avutil → swresample → swscale → avcodec → avformat). On Windows with
  `LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS` (no PATH, no current
  folder), and `GetModuleFileNameW` must place every module in that folder — Windows binds an
  import by base name to whatever namesake is already loaded. Never `SetDllDirectoryW` or a
  process `PATH` edit: both are process-global and change how wgpu and cpal load their DLLs.
- **A failure is not cached, a success is.** `rescan()` searches again (startup, Locate…, a
  finished download, Rescan); `backend()`/`init()` after a failure return the stored report
  without touching the disk — opening media must never walk PATH. A loaded set stays for the
  process (its function pointers are in use). `is_loaded()` asks without searching.
- **Encoders** (`encoders.rs`): the cascade per OS with each candidate's pixel format and
  options; the muxer feeds the chosen encoder its own pixel format (QSV: NV12). Pure, tested on
  any OS (t858).
- **The output format** (`format.rs`, render-settings): `MuxConfig.format` carries the container,
  the codec family, the rate mode, GOP, B-frames, speed, depth, colour and the audio codec; its
  `Default` IS the former file but for the matrix at HD (BT.709 now). Each codec has its cascade (`encoders::codec_candidates`); a
  candidate lacking the asked depth or CBR is SKIPPED with the reason, never opened (t2801, t2803).
  The colour tags are written from the SAME choice that drives `sws_setColorspaceDetails`; the
  default matrix is by the picture's size (`OutputFormat::matrix_at`, the decode's `is_hd` rule:
  BT.709 at HD, found-defects 1054, t3603), and BT.601 limited leaves swscale untouched (t2806). Matroska/WebM
  are written with `AVFMT_FLAG_BITEXACT` — without it a random SegmentUID made every file differ
  (t2805); never set it on MP4 (it drops the muxer tag and moves every former export's bytes).
  An audio sample is converted in Rust (`quantize`, no libm). `probe_output` is the tests' reader.
  Chapters (`OutputFormat.chapters`, chapters-from-markers D4) are set on the context before the header: `av_mallocz`'d
  so `avformat_free_context` frees them, ids from 1, time base 1/90000; empty — the former bytes (t4363).
- **Adding a major** (ffmpeg-9, design D1/D2) — five steps, each guarded:
  1. `scripts/vendor-ffmpeg-headers.sh <version> <sha256>` from the official signed tarball
     (`vendor/ffmpeg-N/SOURCE` records it); the Dockerfile's `ffmpeg-test` stage builds the
     same tarball — dist-check (t866) keeps the two pins equal;
  2. `MAJORS` in `build.rs`; 3. `version_module!` + `VERSION_MODULES` + a `V<N>` arm in every
     enum of `lib.rs` (the dispatch in `rescan_with` is exhaustive: a major without a module is
     an error, never another major's layouts); 4. the row in `search::MAJORS` (newest first);
  5. t862 compares every row with its module's `LIB*_VERSION_MAJOR`. A field or constant the
     new major removed is handled inside the version module, never by a runtime branch on the
     major in shared code. Then prove it: `make ffmpeg-test` (the major built from source,
     found by SONAME, `KT_EXPECT_FFMPEG_MAJOR`, t865).
- **A behaviour removed without an API change is caught only by running.** FFmpeg 9 dropped the
  muxer's filling of missing packet fields; our frames carried no duration, and the last video
  frame of every export had lasted zero on EVERY major (t33 failed only on 9, whose exact edit
  list cut that frame). Frames sent to an encoder carry their duration (`muxer_impl.rs`).
- **Hardware contexts are an OPTIONAL table** (hw-encode-context D5): `ffmpeg_hw_api!` builds
  `HwApi` per major, resolved after `Api` into the module's `HW`; a missing name leaves it
  `Err(name)` and FFmpeg still loads. Never add a hardware-only function to the required
  `ffmpeg_api!` — one missing symbol there is "FFmpeg not found" for the whole program.
- **A device candidate is ONE step: device → frames → open** (`HwKind::Vaapi`, D3). What fails
  before the open skips it WITHOUT `avcodec_open2` and lands in `OpenReport.skipped` with its
  reason; a forced one errs naming the part. Each frame is converted to NV12 and uploaded to a
  surface (pts and duration kept); `Drop` frees frames → contexts → frames context → device.
  The list for the UI (`available_encoders`) opens the DEVICE, never the encoder, and kt-app asks
  it once per settings window, not per frame.
- **A libva driver first meets a throwaway process** (`hw_trial.rs`, D10): a driver that faults
  gives no return code, so `trial` candidates are opened by our own binary started again, and only
  its `ok` lets the driver in. A binary that exports calls `hw_trial::serve()` at the top of `main`;
  anything else (a test harness) opens in-process. `available_encoders` and `hw_report` ask the same
  way. A driver that fails, however it fails, can be had on any machine: `fixtures/fake_va`.
- **An encoder's surfaces are handed out** (export-into-surface, `surface_impl.rs`): `Muxer::surfaces` of a muxer opened inside
  `with_surfaces` (a pool larger by `DRAWN_AHEAD`); `FOR_UPLOAD` of the pool are never handed out, an upload takes its
  surface from the same one. A surface is tracked by a reference of ours and its count (`av_buffer_is_writable` says nothing
  of a READONLY pool buffer). `av_hwframe_map` is a table of its own: its absence must not take VAAPI away.
  `hw_trial::serve_with(Host)` is how a binary lends its drawing to the trial.
- **An encoder is flushed only after frames, and never after a failure** (found-defects 1152, t3644): `sent` counts what
  each encoder took, `broken` keeps the first send/receive error and from then the encoder is asked nothing (a later
  frame and `finish` err "failed earlier"). Whoever abandons an output DROPS the muxer (no flush, no trailer) and deletes
  the file; `finish` is for a file that is kept. A device encoder's flush driven for nothing ended the process in its driver.
- **Matroska gets the stream's rate** (`avg_frame_rate`, found-defects 981): its times are whole milliseconds, and without it a
  30 fps file reads as 30.30.
- **The hardware seam is thread-local** (`hw_seam`): a test binary runs exports in parallel, and
  `KINETREN_VAAPI_DEVICE`/`KT_DRI_DIR` would steer all of them. Processes (kt-cli tests) use the
  variables. The proof on hardware is opt-in and loud: `KT_EXPECT_HW=vaapi` (`make hw-test`) makes
  t963 fail unless VAAPI opens.
- **A device's picture is the processor's** (device-decode-sources D1, D2): `layout.rs` copies NV12/P010 into the layout the
  processor's decoder gives for this stream, and no key names the decoder. **A new device format gets its exact layout or
  stays on the processor.** A file is proven by its first keyframe on both (`prove`), once per (identity, device);
  a fault mid-stream (`to_processor`) goes on on the processor from the picture after the last given and refuses the file
  for the process. The first file of a flavour is proven in a throwaway process (`decode_flavour`; on Windows a mark on the disk,
  `set_decode_mark`), and nothing a device refuses is a `?` of the read. A render's surfaces have their own bound (`DecodeSettings.claim`);
  `Source::rest` gives a preview's back. t3620–t3628. One device per process (`DECODE_DEVICES`, its reference never released), surfaces reserved per decoder
  (`Surfaces::reserve`), AV1 through FFmpeg's own decoder (`NameApi`: libdav1d is first by id). t3301–t3304, t3306.
- **A decoder on the device is asked for, never assumed** (hw-segment-decode): `Source::open_hw`
  opens the video decoder with VAAPI / D3D11VA and a `get_format` that takes the device's format
  when offered; `download` carries each picture to NV12 before the usual conversion, and
  `video_decode` reports `Software(why)` when no device opened or the decoder did not take it.
  The D3D11VA arm compiles for Windows and runs under wine, where the device is refused and named
  (`windows-test.sh -E 'test(/t3129/)'`); the device's decode itself needs a Windows machine with a
  card and `KT_EXPECT_HW=d3d11va` (found-defects 775).
  Decoding asks a node's trial once per process (`decode_device_verdict`), unlike the export's
  encoder. The fake VA driver decodes its own I_PCM files (t3129).
- **The download is a ROOT** (`<local>/ffmpeg`), not one folder: the Windows plan tries every
  version folder in it, newest first (numeric), so an earlier pin's download keeps working
  (t864); temporary `.partial-<pid>` entries are not candidates.

- **The decode's RGBA frame has `RGBA_TAIL_PAD` spare bytes** (export-throughput D1): libswscale's
  x86 yuv2rgb writes past the last row when the width is not a multiple of its block (32 bytes at
  1080×1080 on 6.1) — an exact-size buffer corrupted the heap (the showcase export crashed in 3 s).
  A new conversion into a buffer of ours converts through `sws_to_rgba` or pads the same way (t1450). The same
  kernels drop a row's last block where the LINE is shorter than it: the line is padded to `RGBA_BLOCK`
  pixels and the width copied out, or the last columns stay transparent (found-defects 4, t4159).
- **`prepare_for`'s "already held" exit holds only while the target is before the deferred frame**
  (D8): past it, the jump decides between decoding on and seeking — without the bound a two-minute
  jump decoded every 4K picture in between (t1453). Every key of a span goes through `prepare_for`.
- **The decode converts with the source's matrix and range** (source-colour-matrix): `colour.rs` is
  the pure rule (the picture's tag, else the stream's, else HD → BT.709 / SD → BT.601; range from the
  tag or a `yuvj*` format); `conversion_colour` gives `None` for swscale's own default, and then
  `sws_setColorspaceDetails` is NOT called — untagged SD and JPEG keep their former bytes (t2893).
  `(matrix, range)` is part of `SwsKey`. A new conversion to RGBA goes through `Rgba::convert` or
  resolves the colour the same way.
- **PQ, HLG and wide primaries are mapped at the decode** (`hdr.rs`, hdr-sources-to-sdr): swscale only scales, to 16 bits; matrix,
  light, tone map, gamut and codes are f32 additions, products and divisions in a written order over tables of `kt_plugin_api::math` (std since determinism-relaxed). A change that moves the picture past its class moves `HDR_MAP_VERSION`, which is
  in the name of every mapped source. The peak is the STREAM's (`PrebuiltIndex.hdr_peak`), never a picture's. t3800–t3807, t4142.
- `read_video_span_sizes` decodes each picture once for every size asked at it (D7, t1454);
  `video_cursor` says where the decoder stands, for a caller choosing among decoders of one file;
  `video_reach_from(at, start)` answers the reach rule for a decoder once it stands at `at` (decode-waste D2).
- A copy's calls (persistent-cache): `Source::next_video` walks the pictures in order with their own times,
  `video_time_base` and `audio_end` are facts of the file; a `MuxConfig.time_base` keeps them one for one.
- The muxer: `MuxConfig.threads` (0 = `auto`, in the open report's options, t1456); conversion is a
  separate `VideoConverter` per thread, `write_video_frame` takes the frames in order (D3, D4).
- `iostats::{VDEC_FRAMES, VDEC_NS, VIDEO_REOPENS, RGBA_*}` — the decode counters `kt-cli export
  --time` prints; the first thing to read when an export is slow.

Tests: t10/t21/t37/t112 (conformance), t1450 (RGBA tail), t2890/t2891 (colour rule), t2892/t2893 (in kt-media), t1453–t1455 (span seek/qualities/decoders, in kt-media), t844–t847 (search, one-folder load under wine/Windows,
retry), t858 (encoders), t862 (table == headers), t863 (Linux plan), t864 (earlier download),
t865 (a run proves its major), t960 (device contexts), t961 (optional table == headers), t962
(no device: skip or error, never a crash), t963 (VAAPI on hardware, opt-in), t964 (kt-cli report).
