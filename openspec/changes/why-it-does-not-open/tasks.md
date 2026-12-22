# Tasks: why-it-does-not-open

> mosh-sharp, 2026-12-22. Propose only: section 0 is done; sections 1–9 are the apply, after a review
> of the design and the orchestrator's word. Tests t3690–t3699, t4902, t4903; found-defects 1300–1305
> close here. Every build and run through `scripts/heavy.sh`, the lock on whole runs; the tests first,
> red on the old code (the guard t3695 excepted); no deletion by hand; `df` before every heavy step.

## 0. The propose (done)

- [x] 0.1 The facts, by reading the tree at orch `685861ac` and the card F-RES-009: design.md, Context
      and "The walk".
- [x] 0.2 The decisions D1–D11: the type, the phrase, the poll and F-RES-008's ground, the gesture by
      cause, one definition of "unavailable", the watch by cause and what stays, the plate, the words,
      the two fixtures, the stand-in.
- [x] 0.3 The deltas: `media-index` (two MODIFIED, one ADDED), `export` (one MODIFIED), `ui-reach` (one
      MODIFIED); `openspec validate --all --strict` and the seven guards, rc 0.
- [x] 0.4 The card's front-matter and its row in `docs/features/README.md`, by the registry's
      convention; found-defects 1300–1305 as open rows.
- [x] 0.5 Nothing built, no row closed, no test number used; t3690–t3699, t4902, t4903 reserved here.

## 1. The fixtures (first: two tests wait for them)

- [ ] 1.1 `src/fixtures/gen.sh`: `sine48k_gap.mkv` — a 440 Hz sine of 2 s at 48 kHz, its frames from
      t = 1 s shifted by 0.5 s (`asetpts='pts+(gte(t,1)*0.5)/TB'`), FLAC in Matroska; `testsrc_vfr.mkv` —
      testsrc at 25 fps with frames 1 and 2 of every five dropped
      (`select='not(between(mod(n,5),1,2))'`, `-fps_mode vfr`), H.264 in Matroska. Both by `gen`, both
      regenerated on a fresh tree; `src/fixtures/README.md` says what each is for.
- [ ] 1.2 Read both back with the system's `ffprobe` on this host and in the FFmpeg 9 container: the
      first has a hole of half a second in its audio timestamps and a length of 2.5 s; the second has
      thirty frames at spans of 120, 40 and 40 ms. The numbers go into the tests as expectations, and
      into the report.

## 2. kt-ffmpeg: the type, the name, the poll, the anchor, the stand-in

- [ ] 2.1 `FfError::{NoFile, NoDecoder, Unreadable}` and `StreamKind` (`lib.rs`); `Display` as D1 says.
- [ ] 2.2 The classifier at `avformat_open_input` and `avformat_find_stream_info` (`source_impl.rs`
      `:685-709`): ENOENT, EACCES, EPERM, ENOTDIR, ELOOP — `NoFile`; the rest — `Unreadable`; FFmpeg's
      words kept in both. `averr` stays for the reads that are not an open.
- [ ] 2.3 `avcodec_get_name` in `api.rs`, bound in the four major tables; the two lookups (`:1285`,
      `:1549`) answer `NoDecoder { stream, codec, detail, facts }` with the probe's facts; the two
      `avcodec_open2` failures answer it with `detail`.
- [ ] 2.4 The stand-in `KT_FFMPEG_NO_DECODER` (D11): read once at the first open; the lookup answers
      null for the named codecs and for no other; nothing else reads it.
- [ ] 2.5 `decoders::TABLE`, `available_decoders()`, `absent_decoders()` (`muxer_impl.rs`, beside
      `available_encoders`): a registry ask, nothing opened; once per load, forgotten by `rescan()`;
      `search::Report` gets the field.
- [ ] 2.6 The FIFO's anchor (`source_impl.rs:1340-1354`, D9): a frame later than the FIFO's end by more
      than one frame of the stream's length moves the anchor; a read wholly before the FIFO's start is
      silence and consumes nothing; a seek into the gap reads through the same branch.

## 3. kt-media: the bridge, the doors, the plate

- [ ] 3.1 `MediaError::{NoFfmpeg, NoFile, NoDecoder, Unreadable, Unknown}` (`lib.rs`); the bridge
      one-to-one (`ffmpeg.rs:211-217`).
- [ ] 3.2 `factory::open_source` answers `MediaError`; `open_pseudo`'s error is folded into `Unknown`
      at that door alone.
- [ ] 3.3 `PlaceholderSource::with_cause(label, cause)` and the facts with it; the tag under the name in
      the pixel font — `NO FILE`, `NO DECODER: HEVC`, `NOT MEDIA`, `NO FFMPEG` — cut with "…" as the name
      is; the cache keyed by (quality, cause).

## 4. kt-app: the phrase, the gesture, the window, the watch, the poll

- [ ] 4.1 The thirteen keys of D8 in the five catalogues, en and ru as designed, ar/es/zh-Hans from the
      English; `phrase(&MediaError)` — the one place a variant becomes words.
- [ ] 4.2 The three doors carry the variant (`util.rs:16-67`); `open_source_or_placeholder` builds the
      placeholder WITH its cause.
- [ ] 4.3 The gesture of adding by cause (`app.rs:8108-8153`) and `MediaThen::Place`, `Sync`, `Load`
      through one body (D4, D6): `refuse` for `NoFile`, `Unreadable`, `NoFfmpeg` (one refusal for N);
      `NoDecoder` lands with the file's length, in `placeholder_media`, its cause in
      `placeholder_causes`, a `warn` that stands; `ADDED` is not said for a placeholder.
- [ ] 4.4 The render window's list is `open_all`'s (D5): `missing_sources` keeps its name and
      takes `open_all`'s answer; the list and the summary make their lines by `phrase()`; `RenderMsg::Missing` carries the variants.
- [ ] 4.5 The watch by cause (`app.rs:6160-6194`): `NoDecoder` and `NoFfmpeg` are not asked again.
- [ ] 4.6 The poll's job: `IndexService::start` posts `IndexTask::Poll` once; the FFmpeg window shows the
      line; kt-cli's `ffmpeg` prints it.
- [ ] 4.7 The hover of a placeholder clip names its cause; the index service's errors and
      `build_peaks`'s say the phrase, never the raw string.

## 5. kt-cli

- [ ] 5.1 `open_sources`'s refusal and its skipped line say the cause per source (`main.rs:1480-1505`).

## 6. The tests, red on the old code first

- [ ] 6.1 t3690, t3691, t3692 (`src/libs/kt-ffmpeg/src/{source_impl,lib,muxer_impl}.rs`).
- [ ] 6.2 t3693, t3696 (`src/libs/kt-media/src/{factory,placeholder}.rs`); t3694, t3695
      (`src/libs/kt-media/tests/ffmpeg_conformance.rs`) — t3695 is the guard and is expected green on
      the old code: its first run is recorded as such.
- [ ] 6.3 t3697 (`src/apps/kt-app/src/render_dialog.rs`), t3698, t3699 (`layout_tests.rs`), t4903
      (`ffmpeg_setup.rs`).
- [ ] 6.4 t4902 (`src/apps/kt-cli/tests/cli.rs`).
- [ ] 6.5 Each test's first red is run on the final test text against the old product lines; the report
      carries each red's line and its green after.

## 7. The live scenario

- [ ] 7.1 `scripts/live/why_not_open.py`: the three drops of the ui-reach scenario with a real mouse
      under Xvfb — `gone.mp4` refused in red, `notes.mp4` refused in red, `clip.mp4` with
      `KT_FFMPEG_NO_DECODER=hevc` landing as a plate that says `NO DECODER: HEVC`; the render window's
      list with its two causes; the warnings read again after a minute. `scripts/live-check.sh
      why_not_open`; the screenshots go into the report for the owner.
- [ ] 7.2 The three TEST lines that name `scripts/live/why_not_open.py` take the form
      `src/scripts/live/why_not_open.py` (`live-coverage.py` reads it); the coverage guard's number is
      moved in one line if the scenario touches a new place.

## 8. The documents

- [ ] 8.1 `docs/guide/whats-new.md`: the cause is named at the gesture and on the plate; the FFmpeg
      window's line of absent decoders.
- [ ] 8.2 `docs/owner-checks.md`: his check of the three drops and the plate, with the stand-in's
      command line; his rule of C33 met: the warning stands, nothing flashes.
- [ ] 8.3 `docs/found-defects.md`: 1300–1305 closed by this change, each with its test's red and green.
- [ ] 8.4 The rule books: `src/libs/kt-ffmpeg/CLAUDE.md` (the variants, the stand-in, the anchor's
      rule), `src/libs/kt-media/CLAUDE.md` (the bridge, the plate), `src/apps/kt-app/CLAUDE.md` ("Missing
      sources": the gesture by cause, the watch by cause; "Localization": the phrase's one place).
- [ ] 8.5 The card F-RES-009: `status`, `tests`, `checked` at the close; its row in
      `docs/features/README.md`.

## 9. Before the word "done"

- [ ] 9.1 The whole of kt-ffmpeg, kt-media and kt-app once through `scripts/heavy.sh` under the lock;
      the CI's test job's commands once; `kt-cli` whole.
- [ ] 9.2 The seven guards and `openspec validate --all --strict`, rc 0.
- [ ] 9.3 The UI checklist of `src/apps/kt-app/CLAUDE.md`, items 1–27 and 28–43, read against the
      change; the list of what is met is in the design's last section and is made true.
- [ ] 9.4 The Windows side: the stand-in and the classifier under `windows-test.sh --check`; the
      fixtures pre-generated for the test archive (`gen.sh`'s two new lines run where the archive is
      made).
