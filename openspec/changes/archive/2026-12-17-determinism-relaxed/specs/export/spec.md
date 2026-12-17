## MODIFIED Requirements

### Requirement: Golden references for raw streams
The raw stream functions (`render_raw_audio`/`render_raw_video`) SHALL deliver audio f32 48 kHz/2ch and RGBA frames to the
callbacks BEFORE the muxer.

- **Between runs on one machine:** their bytes SHALL be equal.
- **Against the stored references:** audio SHALL be within `AudioTol` of `golden/demo.f32`, and video within `FrameTol` of
  its stored frames. The title scene is held against its own stored frame, by `GEOM`.
- **Platforms:** one reference serves every platform. A platform needs no constant of its own.

A reference SHALL be re-stored only when it leaves its class:

- by a conscious decision, recorded with the reason and the measured difference next to it;
- for the title, also in `FONT-MANIFEST.txt`.

The reference projects contain no net zoom, and their native synthetic size is less than Quality, so the decode scale step
is ≡ 1.

Why: the reference guards the audio mix, the warp, transitions and the composite at once. The output `.mp4` differs between
users (the encoder is the machine's), so the stream is compared BEFORE the encoder. A hash held the last bit of every
platform and every optimisation; the owner relaxed that (2026-11-30, Q87).

#### Scenario: Determinism and the reference
- **WHEN** the golden project is rendered twice on one machine, and on each shipped platform
- **THEN** the two runs are equal byte for byte (120,000 audio frames, 75 video frames); every platform's streams are within the classes of the one stored reference (audio `AudioTol`, video `FrameTol`)
- **TEST** t11_streams_are_deterministic_across_runs, t11_streams_match_committed_golden (`src/libs/kt-engine/tests/golden_export.rs`)

#### Scenario: The title reference is separate and does not move
- **WHEN** the title scene is rendered twice / the title parameters have moved onto the event
- **THEN** the two runs are equal byte for byte and within `GEOM` of the title's stored frame; moving the values did not shift the reference
- **TEST** t485_title_export_is_deterministic, t485_title_matches_committed_golden, t662 (`src/libs/kt-engine/tests/title_golden.rs`)

#### Scenario: Each shipped platform has its own constants
- **WHEN** the guard reads the references (export, title, video FX, FX thumbnails, geometry merging)
- **THEN** each is one stored file for every platform with a provenance line (machine, run, the measured differences), and no table by platform exists
- **TEST** t859 (`src/libs/kt-engine/tests/golden_export.rs`)

#### Scenario: Regenerating a reference that did not change gives the same bytes
- **WHEN** the reference tool renders the stored streams again on the machine that stored them, with nothing changed
- **THEN** the result equals the stored file byte for byte, and stores made at once by separate test processes keep every file's provenance row (the list is rewritten under a lock)
- **TEST** t4182 (`src/libs/kt-engine/tests/golden_export.rs`), t3637 (`src/libs/kt-time/tests/reference_store.rs`)

## REMOVED Requirements

### Requirement: A frozen path never calls the platform's libm
**Reason**: the owner relaxed "byte for byte" (2026-11-30, Q87). The platform's libm differs from glibc by a last bit, which
is within `AudioTol`/`FrameTol`. `kt_plugin_api::math` stays as forwards to `std`.
**Migration**:
- t1065 and t1066 are deleted together with the scanner; the warp's sinc copy stays as `WarpSinc` for its shared table
  (design D3 revision 2), its bit rule goes, and t1067 now holds its two products within CLOSE of each other;
- t4181 holds the forwards' accuracy within their classes of the former functions: two ulps of the result, the periodic
  ones in the lesser of the result's ulps and the ulps of 1.0, `pow` under wine's CRT at 700 (found-defects 1191);
- t973c, t1019, t1048 and t11 hold their stored references through their classes.
