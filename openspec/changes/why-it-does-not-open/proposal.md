# Proposal: why-it-does-not-open

> mosh-sharp, 2026-12-22. The card F-RES-009, "Codec and format: it does not open my file"
> (`docs/features/resilience/environment/codec-and-format-availability.md`), by the owner's «в.2.
> открывай» (kkt-26.12.20 M10, verbatim in `docs/user-feedback.md`, "2026-12-21, about 12:20"):
> "Cards of priority A become changes; what a person meets first is opened first." Propose only: the
> design and the specs; the apply after a review, in stage 30 or 31. Every fact is read from the tree at
> orch `685861ac`; nothing is built or run, no row of found-defects is closed, no test number is used
> before its test.

## Why

The first thing a person does is drop a file on the timeline. When the file does not open, the program
says one sentence for four different troubles:

- **One string carries four causes.** `kt_media::MediaError::Decode(String)` is all kt-app sees
  (`src/libs/kt-media/src/lib.rs:8-13`); the bridge folds `FfError::{NotFound, Load, Av}` into it
  (`src/libs/kt-media/src/ffmpeg.rs:211-217`) and the factory folds the variant into a `String`
  (`src/libs/kt-media/src/factory.rs:129`). "No file", "not media", "no decoder for this codec" and
  "no FFmpeg" all read `…: decode failed: …` — in English, with the program's own words, whatever the
  person's language.
- **The codec is lost where it was known.** `avcodec_find_decoder` answers null at
  `src/libs/kt-ffmpeg/src/source_impl.rs:1285` and `:1549` with `codec_id` in hand; the error says "no
  video decoder". `avcodec_get_name` is not in the loader's table; the decoders of the loaded FFmpeg
  are never asked as a set — the FFmpeg report has encoders and hardware, and no line of decoders.
- **Rule 16 is broken at the gesture.** The failure is `note(format!("{path}: {e}"))`
  (`src/apps/kt-app/src/app.rs:8117-8123`): severity Info — grey in the bell, no line in the journal,
  gone with the next message — and nothing lands. The card's ADDRESS says the media was put into the
  model first and "added" covered the failure; since one-scheduler (row 148) that is no longer so — the
  order's first claim is behind the tree, and the design says which of its four stand.
- **Two definitions of "unavailable" in one window.** The render settings' check asks whether a path
  exists (`src/apps/kt-app/src/render_dialog.rs:757-768`); the render opens every file (`:712-746`). A
  file that is there and does not decode is not listed before the start, goes to the render as a stub,
  and the person learns of it from the summary.
- **A sound with a gap in its timestamps plays early after the gap**, and nothing checks it: the audio
  FIFO is anchored once (`source_impl.rs:1340-1354`), no fixture has a gap, none has uneven frames.
- **The watch asks a file without a decoder again at every focus and Play** (`app.rs:6160-6194`) — a
  probe each time, for an answer that cannot change in a running process.

## What Changes

- **The cause is a type** (design D1): `FfError::{NoFile, NoDecoder, Unreadable}` in kt-ffmpeg,
  `MediaError::{NoFfmpeg, NoFile, NoDecoder, Unreadable, Unknown}` in kt-media; the bridge maps each to
  its own; `factory::open_source` answers the variant. `NoDecoder` carries the file's facts: its length
  and size were known before the decoder was asked.
- **One phrase, in five catalogues, naming the codec and never a package** (D2, D8): "«clip.mp4»:
  added as a placeholder — this FFmpeg has no hevc decoder". `avcodec_get_name` gives the name.
- **The poll of decoders** (D3): `available_decoders()`, the pair of `available_encoders()` — twenty
  codecs of one table, a registry ask, nothing opened — once per load, on the index lane's first job
  after the first frame; one line in the FFmpeg report and in `kt-cli ffmpeg`. What this change takes
  from F-RES-008's startup check, and what it leaves it, is said in the design.
- **The gesture of adding, by cause** (D4): no file, not media, no FFmpeg — an error in red, a `REFUSE`
  in the journal, nothing added (one refusal for N files without FFmpeg); no decoder — the media and the
  clip land at the drop, as long as the file, as a placeholder, and a warning stands in the bell for as
  long as the clip does.
- **The plate says why** (D7): `NO FILE`, `NO DECODER: HEVC`, `NOT MEDIA`, `NO FFMPEG` under the name —
  one picture in the preview, on the timeline and in the export.
- **One definition of "unavailable"** (D5): the render window's list is the render's own `open_all`, one
  line per source with its cause; kt-cli's refusal names each cause.
- **The watch asks by cause** (D6): a file without a decoder is not asked again in the process — the
  loaded libraries' decoders do not change; the notice's last step says to start the program again after
  the system's FFmpeg changes. What stays, and why, is in the design.
- **Two fixtures and their tests** (D9, D10): `sine48k_gap.mkv` — a gap in a sound's timestamps is
  silence, not a shift (t3694, red on the old code); `testsrc_vfr.mkv` — a video whose frames come
  unevenly is read by its timestamps (t3695, a guard). No detector, no offer to transcode.
- **A stand-in for a codec no decoder answers for** (D11): `KT_FFMPEG_NO_DECODER=hevc,av1`, for the live
  scenario on a machine that decodes everything.
- Tests **t3690–t3699, t4902, t4903**, red on the old code first but the guard; one live scenario,
  `scripts/live/why_not_open.py`.
- Rows now, open: found-defects 1300–1305 name the six above; they close at the apply.

## Capabilities

### Modified Capabilities

- `media-index`: "A missing source is a placeholder; returning means swapping on the fly" — the
  placeholder carries its cause and its plate says it; adding by cause; the watch by cause. "The FFmpeg
  search report is visible to the person and to kt-cli" — the line of absent decoders, asked after the
  first frame on the index lane.
- `export`: "A render with unavailable sources proceeds rather than being cancelled" — the window's
  list is the render's own, each line with its cause; kt-cli's refusal names each cause.
- `ui-reach`: "One hint; an impossible action is an error; there are no layers over the interface" — a
  file that does not open at the gesture of adding is shown by its cause.

### Added Capabilities

- `media-index`: "Why a file did not open is a type, and the phrase names the codec".

## Impact

- Files at the apply: `src/libs/kt-ffmpeg/src/{lib,api,source_impl,muxer_impl,search}.rs` (the variants,
  the classifier, the name of a codec, the poll, the report's field, the FIFO's anchor, the stand-in),
  `src/libs/kt-media/src/{lib,factory,ffmpeg,placeholder}.rs` (the bridge, the doors, the plate),
  `src/apps/kt-app/src/{app,util,render_dialog,ffmpeg_setup,program_ui,layout_tests}.rs` (the gesture
  by cause, the watch, the window's list, the poll's job, the tests), `src/apps/kt-app/i18n/
  {ar,en,es,ru,zh-Hans}.toml` (thirteen keys), `src/apps/kt-cli/src/main.rs` and `src/apps/kt-cli/tests/cli.rs`,
  `src/fixtures/gen.sh` (two fixtures), `src/scripts/live/why_not_open.py` (new) and the coverage guard,
  `docs/guide/whats-new.md` (a person notices the words and the plate), `docs/owner-checks.md` (his
  check of the three drops), `docs/found-defects.md` (1300–1305 closed), the rule books of kt-ffmpeg,
  kt-media and kt-app, `openspec/specs/{media-index,export,ui-reach}/{spec,design}.md` at the archive.
- Not touched: the project format, the sidecar, the export's engine (it receives placeholders with a
  cause through the same `open_all`), the generators' named placeholder.
- Not here: F-RES-008's startup verdict, the package names, the download; the VFR detector and the
  transcode offer (the card's Verdict); unloading FFmpeg in a running process (D6).
