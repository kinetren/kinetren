# kt-plugin-api

> The crate's contracts and mandatory tests — `openspec/specs/plugins/spec.md` (and the families'
> capabilities: `video-fx`, `audio-fx`, `transitions`, `generators`, `automation` for the passport);
> the reasons — `openspec/specs/plugins/design.md`.

The plugin contract: a `Manifest` (id, passport rows, declarations, UI keys) plus pure kernels per
family (`VideoKernel`/`GeoKernel`, `AudioKernel`, `TransKernel`, `GenKernel`), and the `Registry`
keyed by `(Family, id)`. Depends on kt-time and serde ONLY (libm only as t4181's dev-dependency): a plugin crate sees nothing of the core.

- **A plugin id is the kind's file tag**, unique within its family (`Registry::get(family, id)`):
  the generator `checker` is not the transition `checker` (t1049). Changing an id changes files.
- **Refusals happen in `Registry::register`, before any frame** (t972): video state, tail or
  look-ahead; a kernel not callable from several threads; an audio look-ahead reaching
  `MIN_PREROLL_FRAMES`; a point-wise or barrier kernel with no GPU side, built-in or not; a geometry kernel offering WGSL;
  a generator decl naming a row its passport lacks. For a barrier (t1054): no kernel, no GPU
  side as a built-in, a tap's WGSL instead of a graph, a graph reading an unsaved slot, ending off the
  frame size or on a `Save`, a resample above `MAX_INTER_DIM`, a pass naming a missing shader, or an
  empty graph on a frame with alpha. The graph is checked on the defaults and the top, at K 1 and 4.
  A new declaration gets its refusal here too.
- **A `Stream` class is a SOURCE STAGE, not video state** (datamosh-codec-path): its
  `StreamKernel` names the HISTORY frame N reads and renders N as a pure function of it, keeping
  results only in the host-owned `StreamMemo` (bounded, keyed by addresses). Refused (t1240): the
  class without a stream kernel, a stream kernel on another class, any GPU side on a stream plugin.
- **A stream kernel asks `StreamInput::stop()` before each history position it computes**
  (gpu-arbiter, row 147) and on `true` returns `None` with what it computed in the memo: the host says
  so when nobody wants the frame (the preview moved, the playhead left, a job was cancelled; never an
  export). A new stream kernel's history loop asks it too, or a frame the UI left runs to its end
  (t2257).
- **A stream kernel's history walk keeps what the host shows and sparse checkpoints**
  (stream-history-on-device): `StreamLayout::shown_from` is the host's view (the loop's start or the
  frame on screen; `None` — every position, an export), `StreamMemo::put_pinned` keeps a checkpoint
  outside the LRU (the pinned tier holds at most half the bound and thins by rank), and
  `StreamKernel::checkpoints` tells the host how many a walk keeps, for the memo's sizing. Told of a
  loop (`keep_loop`, `lap`), the memo keeps a part of one it cannot hold: entries a recent lap used are
  not evicted for new ones, which pass through a window of a quarter of the bound (stream-memo-budget, t2490). Datamosh
  walks in batches on the device (`fx-video-codec` `walk.rs`); `mosh::render_reference` is the
  per-position walk the batches are held to (t2350).
- **A stream frame may already lie on the compute device** (stream-front-on-device): `StreamInput::on_device`
  answers `Held` (a `compute::Held` buffer, the bytes `with_frame` would give), `Missing` or `Host` (ask
  `with_frame`); a kernel that runs on the device asks it first and passes the buffer as `Init::Held`.
  `Held` is opaque (`Arc<dyn Any>`): a plugin never sees wgpu.
- **A job may keep its buffers on the device, and the memo has a live tier** (stream-round-trips D1):
  `ComputeHost::run_keeping` returns the named buffers as `Held` (`keeps()` says whether the host can;
  a counting wrapper forwards both, or the product path is not the one measured); `StreamMemo::put_live`
  keeps what a walk continues from, bounded by `LIVE_BYTES` apart from the pictures' LRU. A kernel's
  `needs` asks `holds` (both tiers). t2708, t2709.
- **Helpers shared by kernels and the host live here so each has ONE text**: `geo::invert3` and
  `TRANSPARENT`, `trans::Img`, the generator helpers (`smooth`, `rgb`, `coverage`, `lowbias32`…),
  `pixfont` (moved from kt-media).
- **`math` is the door to transcendental functions** (determinism-relaxed D3, formerly ci-green-again's frozen
  math): a kernel, a curve, a generator or the engine calls `x.fsin()`/`10f32.fpowf(…)` (`math::FrozenMath`,
  kept so no call site moved), or `std` directly: since determinism-relaxed `math` forwards to `std` (the platform's libm, `mul_add`
  allowed), a last bit a platform moves is within the kinds' classes. t4181 holds the forwards within
  two ulps of the former frozen functions (the `libm` crate, a dev-dependency only).
- **A barrier may own a grid and many numbers** (vhs-tape-simulation): `Node::PassAt` renders a
  pass at its own size (checked like a resample, the graph still ends at the frame size), and
  `gpu_values` gives a kernel its passport values when eight cooked numbers do not fit. The host
  calls ONLY the value form; its default cooks, so a kind with ≤ 8 rows keeps its graph. A kernel
  overriding it keeps `gpu` as the cooked shim.
- **An audio state forks** (pitch-tail-choice D4): `AudioState::fork` gives a copy that continues
  exactly as the state would on the same input — the host splits the chain up to a pitch at the
  event's out-point to let the echo before it ring on. Default `None` (the host then keeps that
  echo cut); every built-in implements it by `Clone`, so a new state derives `Clone` and its
  `CurveRead` readers copy through `clone_box`. t1330 runs every built-in audio kind. `Decl.echo_row`
  names the choice row of an edge-reading kind (`reads_across_edges`).
- **`compute` is the door to the host's compute device** (compute-kernels): a kernel gives WGSL
  shaders and buffers as one `Job`, and bindings are fixed (0 the uniform, then reads, then writes).
  `host()` is `None` with no device or after `fail`, and a kernel then has a no-device path of its
  own (Datamosh passes the frame through); a job's error is never a panic. t1502, t1503.
- **A simulated device's two halves are one passport** (sim-audio-pairs): a video kind declares
  its audio pair (`Decl.pair`), the audio kind is built from the SAME passport function; the
  registry refuses a mismatch in either order (t1484) and the assembler refuses a missing half
  (`unpaired`). `Decl.foreign_rows` names the shared rows a half does not read (the picture's
  record circuits on the sound) — t322 skips them. An audio half reads the device at the TIMELINE
  position its picture reads: `AudioState::place` gives it its clip's timeline start and the
  project fps; it derives the state from rows + time, never shares it with the picture.
- **`audio_codec` is the ONE lossy audio codec of the simulations** (sim-audio-pairs): an MDCT
  (2048/1024, sine window, through a 256-point FFT), AAC-Main-like per-line prediction with resets,
  Rice-coded lines, a bit reservoir, a concealing decoder; the same bytes run to run, within SIGNAL across machines (t2317).
  The predictor stays inside its stability triangle and the decoder inside its range: a broken
  stream smears and saturates, it never runs away (fed the wrong history it reached 56 000).
  A frame allocates only its packet's payload, once at the size the rate control measured: the
  transforms' scratch is on the stack, a reset zeroes in place (t2317). A caller decodes
  `&pkt.payload.v` and keeps its own buffers.
- **A barrier's general form stays reachable** (local-cost-queue): a graph that a fix specialized
  (Camera ISP's sensor-grid passes at K > 1) builds its former graph under `cpu::with_general`, so the
  two are compared EXACT on the device (t2310) and timed by `kt-cli pass-cost`.
- **An audio state's block runs at the CPU's level** (audio-fx-cost): `process` wraps its body in
  `kt_plugin_api::fast!({ … })` — the same text compiled again with AVX2, taken where the CPU has it;
  the two paths are each repeatable and within the kind's class of each other and of the stored
  reference (t1981; `KT_SIMD=0` / `cpu::with_baseline` force the baseline). FMA and a new order of
  sums are allowed. The
  shipped build is SSE2: there every `floor`/`round`/`trunc`/`fract` is a C-library call, so a
  per-sample helper the body calls is `#[inline]` or it keeps the call. A pure function a per-sample
  loop takes of a smoothed parameter (`10^(dB/20)`) goes through `dsp::Memo` (bits-keyed, exact). A
  cheaper form of a function (`math::powf_neg_half`) is held by its kinds' references, no bit-proof.
  A new kind gets a row in t1980's bounds, a class in `testkit::audio_class` (t4180) and its stored
  reference (`KT_STORE_REFERENCES=t1981_<kind>`, `KT_PRINT_COST=1`).
- **Inner loops take once what is one value for a larger unit** (per-sample-costs): `math::exp10f` is
  `10^x` through `exp` (several times cheaper than `pow`) — a per-sample `10^x` calls it;
  `dsp::wrap_next` wraps a ring without a division; `Biquad::tune_like` gives a second channel the
  first one's coefficients. A per-sample loop over a ring or two channels uses them.
- **A kernel standing still takes its constant path** (kernel-specialization): a re-tune
  only when its inputs' bits move (`Biquad::tune_key`, the EQ's seven values), one set of values for a
  block whose smoothers stand still (`SmoothedParam::still` is a FIXED POINT of the tick, not
  `value == target`: a glide stops ulps short of its target, and −0 ticks to +0; `advance(n)`), a
  computation skipped where its answer is known exactly (the compressor under `below_threshold`). Each
  variant keeps its general path, which `cpu::with_general` forces on a thread (read once per block):
  t2171 holds every kind's paths within its class of each other and of `t2171_<kind>`, t2176
  checks that a variant is still taken and pays. A new variant gets a row in both.
- **`fuses_in_runs` is the ONE answer to "does this stage fuse into a point-wise run"**
  (fused-pointwise-runs): `PointWise`, `Gpu::Wgsl`, no barrier kernel. A point-wise tap is pasted
  into generated passes, so `register` refuses a WGSL without `fn tap_<id>(` or one that reads a
  texture or the host's `P` (`impure_tap`, t2194); t2195 pins the built-in list.
- **A kind's extra outputs are declared and computed only when read** (fx-graph-outputs D1, D2, D8): `Decl.outputs`;
  a sound kind fills them in `AudioState::process_split`, a picture kind in its barrier graph by `Node::Out` for the
  bits of `GpuCtx.outputs` — never an `Out` nobody reads (`check_graph` refuses both ways; the registry checks the
  graph with none and all of them read). A picture output on a kind with no barrier graph is refused (t4304).
- The module is `generator`, not `gen`: `gen` is a reserved keyword in Rust 2024.
- **A node shows at most three main rows** (fx-graph D4a): `UiDecl.main` names them (a number or a
  choice of the passport), `main_rows` falls back to the first numeric smooth rows; `register`
  refuses more than three, a row the passport lacks or of another type, and a paired video kind
  without them (its first three would be meaningless). t2998 holds the built-in set, both halves.
- Mandatory tests: t972 (`tests/registry.rs`) and every family's frozen-form test (t973,
  t1048) when a row or a declaration changes.
- **A kernel that runs a compute shader names it** (pipeline-prewarm D6): `Plugin::compute_shaders`
  (Datamosh), `Kind::with_shader` for a generator drawn by `shader_frame` — the same constant the frame
  passes. An unnamed shader compiles inside the job that first needs it; t2123 runs every generator kind.
- **`Plugin::reads_time` answers `false` only where no kernel reads the position** (`TapCtx`, `GpuCtx` or a barrier's
  `burst_index`) — cached-final-render D2. A wrong `false` brings a stale frame back into a cached render; t3335 cooks
  every `false` plugin at three ticks over its passport's corners. A plugin that starts reading time drops its `false`.
  A transition's kernel is given no tick (`trans::Kind` answers `false`). There is no `reads_progress`: no kernel's
  context carries the event's progress; the first context that does brings the method back, defaulting to `true`.
