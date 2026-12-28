# Tasks: hdr-sources-to-sdr

> **Sections 1–4 (the 8-bit path) are IMPLEMENTATION-READY** (revision 3, 2026-11-24, orch `229c694b`). Section 5 (16-bit, kkt-26.11.20 A25) is a stage of
> its own, re-read when its turn comes. Tests: t3800–t3807, t3810, t3811, t4142, t4143 (8-bit); t3877–t3899 (16-bit). Areas of 1–4: DECODE (`colour.rs`, new `hdr.rs`, `source_impl.rs`, `kt-media/ffmpeg.rs`), one
> constant in `render_cache.rs`, `copy.rs`'s name. Needs `persistent-cache` merged (`ffmpeg.rs`, `copy.rs`); NOT `device-decode-sources` (t3807 runs where it is in; whichever comes second adds it). Not beside
> `device-decode-sources` 1–2 (`source_impl.rs`, `ffmpeg.rs`). Read: design D1–D7, kt-ffmpeg `CLAUDE.md`. Commit per section; target-prune after each.

## 0. Notes first

- [x] 0.1 F-CLR-009; proposal, design, deltas; `openspec validate hdr-sources-to-sdr --strict`

## 1. Tags

- [x] 1.1 `ColourTags.transfer` in `or`, the stream's and the picture's readers; `resolve_path` (D1); t3801; t2890, t2891 gain the transfer's numbers
- [x] 1.2 `av_frame_get_side_data`, `mastering_display_metadata.h`; the PQ stream's first picture at open, `PrebuiltIndex.hdr_peak` (D2); t3800
- [x] 1.3 fixtures in `fixtures/gen.sh`, 10-bit libx265, cut to 0.4 s: PQ patches (1, 10, 26, 50, 100, 203, 400, 1000 cd/m²) with `master-display`/`max-cll`, the same without, PQ with MaxCLL 4000 in its second keyframe only, HLG patches (0.38, 0.5,
      0.75, 1.0), a PQ ramp 0–1000, BT.2020 SDR and P3 SDR saturated patches with neutrals; tags by the encoder's options; commit

## 2. The pipeline

- [x] 2.1 `hdr.rs` (D3): tables, matrices, the kernel; kt-ffmpeg depends on kt-plugin-api; t4142 (constants derived, neutrals neutral, no value out of range over random pixels)
- [x] 2.2 `Rgba::convert` takes it; `SwsKey` gains the target; `RGBA_TAIL_PAD`'s rule for the 16-bit target (t1450's guard runs on it)
- [x] 2.3 t3802–t3806; the stored frames looked at by the executor as pictures, and beside `mpv --tone-mapping=bt.2390 --target-peak=203` of the same fixture where mpv is installed, the pictures into the report
- [x] 2.4 `cargo test -p kt-ffmpeg -p kt-media`; clippy; commit
- [x] 2.5 the cost on release (D7), written into D7

## 3. Names and facts

- [x] 3.1 `file_ident` / `identity()`, `Made.pixels`, the two versions, the copy's name (D5); t4143; t3807 if device-decode-sources is in
- [x] 3.2 `MediaSource::colour`, `kt-cli probe`, the trace's record, the bin's facts line (i18n ×5); t3810, t3811; commit

## 4. Close

- [x] 4.1 found-defects 724 closed; What's new ("HDR footage from a phone is no longer grey: its highlights and colours are brought into the picture's range"; "a clip you corrected by hand, and a key
      or a wand colour picked from one, looks different now: pick again"); registry A25's 8-bit half; the owner's check (a phone's HDR clip beside its SDR clip, his eye) to the orchestrator
- [x] 4.2 `cargo test` of the touched crates, clippy, target-prune; commit

## 5. The 16-bit path (kkt-26.11.20 A25; the owner's Q1 a, Q2 a, Q3 b, Q4 a in kkt-26.11.20b B4)

> IMPLEMENTATION-READY (revision 4, 2026-11-25, orch `fc60a5d9`): D8–D15. After section 4, `shared-events`, `device-decode-sources`, `export-into-surface`, `track-stream-stage`, `scopes`, `chroma-key-upgrade` (all write what this doubles). **v+**. Six sessions, a merge after each; t3877–t3899, t4155, t4156.

- [x] 5.1 `Quality::new` and `VideoFrame::rgba8` (two mechanical commits, no byte moves); `Precision`, the format, OTIO; `Quality.deep`, `FramePlan.deep`, the leaves' form; t3877–t3880, t3883
  - As-I-go (session agent-hdr-1, 2026-12-27): the two mechanical commits landed (`b7d2db065` `Quality::new`, `3a0293f8a` `VideoFrame::rgba8`; kt-media+kt-cache 170/170). The model half landed (`d4b42eb12`): `Precision` on `ProjectSettings` (skip when Eight) and `Sequence.precision: Option<_>` ("As the project"); `SetSequenceSettings` carries it (the UI control is 5.5a's); format 22 by content (`has_deep`: the project Deep or ANY reel `Some` — an 8-bit pin inside a 16-bit project must survive the file); `PROJECT_FILE_READS` = 22 (t5115's ceiling assertions moved with it, as they moved when MULTICAM passed LEVELS). OTIO: settings envelope `precision` + the reel's `kt.precision`, `KT_META_V24` by content, the row in "What OTIO export loses". t3878, t3879 red→green (the red run shown on the tree without `version_for`); **t3880's PLACEMENT DEVIATES**: the delta pins `kt-model/tests/project_file.rs`, but that file's own header (R.70) says it "knows nothing about the exchange format and must not" — the OTIO half lives at `kt-otio/tests/convert.rs::t3880`, beside every other envelope test; move it only with a decision that lifts the R.70 rule.
  - As-built 5.1c (same session, after `d4b42eb12`): `Quality.deep` travels by `at()` (sizes keep the form) from the plan's request; `VideoRenderer.deep` is the reel's own precision or the parent's, `PlanCtx.deep` carries it, `build_plan` forms the whole request and names the plan; a track stage's and a front's is the parent's (propagation); `layers_at`/`wanted_frames`/`video_decode_qualities`/`read_rows`/`media_decode_sizes`/`max_decode_quality` ask with the plan's, a reel's descent takes the sub-renderer's own; `Leaf::frame(ident, w, h, drawn, deep)` mixes the form into the leaf's key only when set (8-bit keys do not move); `put_plan` hashes `deep` only when set; the worker's queue/span plumbing carries `Option<Quality>` whole (a deep order inserts at the deep key); `BurstKind::Video { quality, deep }` — a deep native-size key is not made yet, the constructor says so where 5.2 must carry it; `Made`'s salt takes `DEEP_PIXELS_VERSION` in a deep plan (= `HDR_MAP_VERSION` + 1, pinned by a compile-time assert in kt-media/src/ffmpeg.rs); the FfmpegSource span-qualities emit carries each key's form; effect cells stay 8-bit (`chain_plan_with`, D15). t3877 (`kt-engine/tests/precision.rs`) and t3883 (`kt-cache`) green; t3884 (the textures' form and the ledger's 8-bytes-a-pixel count) is kt-gpu's half, 5.3's.
- [x] 5.2 `hdr.rs` `Out::Deep` (D10), `VideoFrame.form`, `blend_frames`' twin; t3881, t3882
  - As-built (session agent-hdr-1, after 5.1): `kt_plugin_api::f16` — the exact integer conversion (leading zeros, round to nearest even) and its exact f32 back; every binary16 value round-trips. `hdr.rs` `Out` + `DeepMap`: the same linear tables (an SDR source's white and the 203 white are 1.0, HLG its OOTF), into the working space's BT.2020 — `TO_2020_FROM_709` the design's, `TO_2020_FROM_P3` derived from the primaries and held by t4142b (red→green: the placeholder zeros failed the derivation) — NO tone map, nothing into range, the exact f16, alpha straight. `Rgba::convert(.., out)` scales EVERY picture of a deep request to 16 bits, an SDR one too; the request's form rides the span keys (`(Tick, u32, u32, bool)`) through `read_video_frame`/`read_video_span`/`read_video_span_sizes` and `RgbaFrame.deep`; `next_video` (a copy) stays `Out::Sdr` (D5). `VideoFrame.form: Form { Rgba8, Rgba16F }` — `rgba8()` keeps today's bytes, `rgba16f()` names the deep frame (the box `w·h·8`); `blend_frames` dispatches on the pair's form, its f16 twin mixes in f32 and rounds once. t3881 (the PQ patches in linear, the 203 within the source's own 10-bit step, the 1000-nit highlight past white; the ramp monotone with every one of its source's own 656 codes — the columns ARE codes 64.. drawn twice, cut to 1312) and t3882 (the deep SDR frame byte-equal by one and by four converters, the stored hashes filled red→green; the source's superwhite lands exactly on 1.0; black is the kernel's landmark, t4142b) green. Gates: the four touched crates 968/968 (heavy.sh), workspace --all-targets.
- [ ] 5.3 kt-gpu: forms in the pool and every count, the deep twins, `FrameTol::DEEP`, transitions through the encoded form, boundaries, generators; GOLDEN_VIDEO and every 8-bit test untouched; t3884–t3887, t3896
  - As-built, the pool's form discipline (same session, after the refusal): `DEEP_FORMAT` (`Rgba16Float`) beside `FORMAT`; `bytes_of(w, h, format)` — the ONE answer for every count, Rgba16Float 8 a texel — through the transients' pool, the upload cache and the kept composites' memo (its estimates count the kept form); the upload cache's key and its spares carry the `Form`, so the same content in the two precisions are two textures and two ledger entries (t3883's discipline on the device); a deep frame's f16 bytes ARE the upload's texels (`bytes_per_row` ×2). The engine's deep dispatch, the encode slot machinery's form, the thirteen WGSL twins, the readback and the display: the named remainder below.
  - Started (session agent-hdr-1, after 5.2): the executor REFUSES a deep plan by name (`GpuExecError::Unsupported("a deep plan: the float passes are not in this build")` at `resolve_plan`) — the intermediate state of this session is honest: a deep plan is no picture with a reason, never the deep frame's f16 bytes through an 8-bit pass; and `assert_deep_frames_close` — the frames' comparison of D11 (|Δ| ≤ 2⁻⁹ relative, 2⁻¹² absolute below 2⁻³; NaN a violation), the rule t3885–t3887 will hold the twins to. REMAINING, in the next session's order: the pool's FORMAT as a property of the acquire and `bytes_of` in every count; the upload of a `Form::Rgba16F` frame into `Rgba16Float` textures; the deep twins of the thirteen passes (composite, layer_mix, premul, unpremul, resample, mirror, mask, matte, grid_tile, geom_fused, display, yuv, held_planes) with their formulas the same in f32 without rounding; transitions through the encoded form (D12's enc/decode at the pass's edges); the boundaries' `to_sdr`/`from_sdr` (D15); generators decoded at upload; `fs_y`/`fs_uv`'s deep twins; t3884–t3887, t3896 with GOLDEN_VIDEO and every 8-bit test untouched.
- [ ] 5.4 `Decl.extended`, `PlanOp::Island`, `to_sdr`/`from_sdr`, streams, the chain's mark; t3888–t3891
- [ ] 5.5a the tone-mapped display, Project settings and composition settings, i18n ×5, reach and layout tests, live `hdr_project`; the idle check on the heavy showcase switched to 16-bit; t3892 (SDR half), t3898, t3899
- [ ] 5.5b egui-wgpu vendored with its three changes and guard; the HDR surface, the callback, the facts; t3892, t4155; the C row's text (which Wayland compositor, Windows) to the orchestrator
- [ ] 5.6 export SDR / HDR10 / HLG, the light levels, the prerender's Main10 segments; t3893–t3895, t3897, t4156; What's new; F-CLR-008 and F-CLR-009 verdicts; registry A25, B4; commit per session
