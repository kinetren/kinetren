# Design: why-it-does-not-open

> mosh-sharp, 2026-12-22. Propose only. Every fact below is read from the tree at orch `685861ac`, from
> the card F-RES-009, from `docs/user-feedback.md` and from the main specs; nothing is built, no test
> run, no row taken before this text. The order's points are answered in order: the type — Context and
> D1; the phrase and the poll — D2 and D3; the pre-render check — D5; rule 16 at the gesture of adding
> and what a person sees — D4, D6, D7, D8; the fixtures — D9 and D10; the numbers — "The tests".
>
> **Revised on 2026-12-22 by the review** (`docs/reviews/why-it-does-not-open.md`, the verdict `78264faf`):
> A1 — the walk's table read again at orch `c678da1c`: the thirteen callers the review named and eight more,
> each with its Today and After ("The walk"); A3 — two words; A4 — a line in tasks section 9. The review's
> A2 — the owner's question — is not touched here: it waits for his answer.

## Context: one string, four causes

`kt_media::MediaError` has two variants (`src/libs/kt-media/src/lib.rs:8-13`): `OutOfRange` and
`Decode(String)`. `kt_ffmpeg::FfError` has four (`src/libs/kt-ffmpeg/src/lib.rs:242-252`): `NotFound`,
`Load`, `Av`, `OutOfRange`. The bridge between them folds three into one
(`src/libs/kt-media/src/ffmpeg.rs:211-217`: `OutOfRange => OutOfRange, other => Decode(other.to_string())`),
and the factory folds the variant into a `String` (`src/libs/kt-media/src/factory.rs:115-130`: `.map_err(|e| e.to_string())`
at `:129`). From there the program has one word for everything.

| # | What happened | Where the cause is known — and lost | What the person reads today | What the person has to do |
|---|---|---|---|---|
| 1 | There is no file at the path — a typo, a drive away, a file moved | `avformat_open_input` answers `AVERROR(ENOENT)`; `averr` makes a string of it (`src/libs/kt-ffmpeg/src/source_impl.rs:194-201`, called at `:703`) | `/home/x/gone.mp4: decode failed: opening file: No such file or directory (-2)` | bring the file back or fix the path |
| 2 | The file is there and is not media — a text file, a download cut short, an archive not unpacked | the same call answers `AVERROR_INVALIDDATA` (-1094995529, "Invalid data found when processing input"), or `avformat_find_stream_info` fails (`:705-709`) | `…: decode failed: opening file: Invalid data found when processing input (-1094995529)` | copy or unpack the file again |
| 3 | The file is media and this FFmpeg has no decoder for its codec — a minimal build, a build without this or that library | `avcodec_find_decoder` answers null: `par.codec_id` is in hand at that line and is dropped (`:1285` "no audio decoder", `:1549` "no video decoder"); `avcodec_get_name` is not in the loader's table (`src/libs/kt-ffmpeg/src/api.rs:76` binds `avcodec_find_decoder` alone) | `…: decode failed: no video decoder` | change FFmpeg — and the codec is not named |
| 4 | There is no FFmpeg the program can load | the loader's report (`src/libs/kt-ffmpeg/src/loader.rs:136`: `FfError::NotFound(text)`) | `…: decode failed: FFmpeg not found.\n<the report>` | install FFmpeg (F-RES-008's ground) |

Of 3: the decoders of the loaded FFmpeg are never asked as a set. `available_encoders()` asks the
registry for the render settings (`src/libs/kt-ffmpeg/src/muxer_impl.rs:486-488`, `:946-952` of `lib.rs`);
the FFmpeg report has no line of decoders (`availability()`, `lib.rs:970-978`, is of encoders and
formats); the report's requirement says so too (`openspec/specs/media-index/spec.md:521-556`).

### The card against the tree

The card's ADDRESS (`docs/features/resilience/environment/codec-and-format-availability.md:226`,
checked 2026-09-08) says of `add_media_clip_at`: media is put into the model BEFORE the open, the
failure goes to `note()` at Info, the "added" notice covers it, and the render silently writes a
placeholder. Since one-scheduler (found-defects row 148) the gesture is restructured
(`src/apps/kt-app/src/app.rs:8089-8105`): the file opens on the media lane and the clip lands when it
answers. Today, of the four claims:

- **not true any more:** the media is not put into the model before the open — `add_media_clip_opened`
  returns at the error and nothing is added (`:8117-8123`); "added" is not said (`:8152` is on the
  success path alone); at the gesture the render writes no placeholder, because there is no clip;
- **true:** the failure is `note(format!("{path}: {e}"))` — severity Info: grey in the bell
  (`:3028`), no line in the journal (`:4270-4275` against `refuse`, `:4280-4285`), the status line grey
  and gone with the next message; the text is a raw `format!` outside the catalogues, in no language
  but the program's own;
- **true, elsewhere:** the render writes placeholders of files it was never warned about — the check
  before the start asks only whether a path exists (`src/apps/kt-app/src/render_dialog.rs:757-768`),
  while the render opens every file (`:712-746`); a file of causes 2 and 3 is not listed before the
  start.

So rule 16 is broken at the gesture in the level and the words, not in the model; and the pre-render
check and the render disagree on "unavailable". Both are this change's.

## The walk: every place the error is folded into a string, and what it does after

A defect is a class: the list is by reading the tree — every caller of the three doors
(`kt_media::factory::open_source`, `open_source_or_placeholder`, `open_all`), of the factory's public
`open_indexed`, of the source's three constructors, and every maker of the error. The first list was read
at orch `685861ac`; it had twenty-six rows and the review's A1 (`docs/reviews/why-it-does-not-open.md`)
found thirteen callers it did not name. The table was read again on 2026-12-22 at orch `c678da1c`, by
grep over `src/` for every call of those doors: the thirteen are the rows marked `(A1…)`, and the re-walk
found eight more — one fold of an `FfError` in kt-cli (`decode_all`), the `frame` command's opens, two openers that
drop by design in kt-cli, two in the render dialog, and the copies' `open` and `original`. One cite of mine
is corrected: the swallowed burst is at `worker.rs:707`, at the base too. The compiler lists every match
at the apply; the table is ahead of it. What does not change says so and why — a row that says
"unchanged" is a decision, not an omission.

| Site | Today | After |
|---|---|---|
| `kt-ffmpeg/src/source_impl.rs:194-201` `averr`; `:703`, `:709` | a string of FFmpeg's words and the code | `averr` keeps its words; the open classifies the code first: `NoFile` for ENOENT, EACCES, EPERM, ENOTDIR, ELOOP; `Unreadable` for the rest (D1) |
| `:1285`, `:1549`; `avcodec_open2` at `:1296-1298` and the video's | "no audio decoder" / "no video decoder"; a string of `avcodec_open2`'s code | `NoDecoder { stream, codec, detail, facts }` — the codec's name by `avcodec_get_name`, the probe's facts (D1) |
| `kt-ffmpeg/src/api.rs` | `avcodec_get_name` is not bound | one symbol bound in the four major tables (D2) |
| `kt-media/src/ffmpeg.rs:244-247` `open_for_device`, `:291` `open_indexed`, and `open` — the source's three constructors (the re-walk) | `Result<_, FfError>` | the type stays, the variants grow (D1): every line that prints such an error changes with its `Display`; the tests' `.unwrap()` on them do not |
| `kt-media/src/lib.rs:8-13` | two variants | seven: the four causes, `Unknown`, and the two old ones (D1) |
| `kt-media/src/ffmpeg.rs:211-217` | folds three into `Decode` | one-to-one (D1) |
| `kt-media/src/factory.rs:40` `open_pseudo` | `Option<Result<_, String>>` | its error is folded into `MediaError::Unknown` at `open_source`'s door; the generator's own door keeps its text |
| `kt-media/src/factory.rs:115-130` `open_source` | `Result<_, String>` | `Result<_, MediaError>` (D1) |
| `kt-media/src/factory.rs:134-139` `open_indexed` — a PUBLIC door over `open_source` (A1: `factory.rs:134-139`; not to be confused with `FfmpegSource::open_indexed`, the kt-ffmpeg door of the same name) | `Result<_, String>`; its callers are `apps/kt-cli/src/main.rs:949` and `:1715` | `Result<_, MediaError>` — a door follows the door under it (D1); nothing is folded here (task 3.2) |
| `kt-app/src/util.rs:16-47` `open_source`, `open_source_indexed`, `open_source_for` | carry the String | carry the variant |
| `kt-app/src/util.rs:57-67` `open_source_or_placeholder` | a placeholder without a cause, the String beside | a placeholder WITH the cause (D7), the variant beside |
| `kt-app/src/app.rs:8117-8123` the gesture of adding | an Info notice, the raw string; nothing added | by cause: refused in red, or a placeholder with the file's facts and a warning (D4) |
| `:8185-8191` `MediaThen::Place` (a clip of media already in the bin) | an Info notice, the raw string | the same body as the gesture's answer: by cause (D4) |
| `:8172-8181` `MediaThen::Sync` (a media's measured length) | `note(e)` | a warning with the phrase when the file is away now; the cause is kept with the media |
| `:1090-1096` and `:5995` the project's opening: `open_source_or_placeholder` | a placeholder, the String in the tuple | a placeholder with its cause; the tuple carries the variant |
| `:8192-8211` `MediaThen::Load` | `warn(MEDIA_MISSING, label, e)` — the raw string in the brackets; a counter | `warn(MEDIA_MISSING, label, <the cause's phrase>)`; the counter; the cause kept per media (D6) |
| `:6160-6194` `poll_returned_sources` | asks every placeholder at every focus and Play; its `if let Ok(src)` at `:6190` — "did not open again — the placeholder stays" — drops the error | by cause: not the ones whose cause is the loaded FFmpeg (D6) |
| `kt-app/src/app.rs:6203-6234` `decode_choice_changed` (A1: `:6227`) | `if let Ok(src) = open_source_for(…)` — "one that does not open now goes on as it is": the old source serves, nothing is said | unchanged in what it does: the re-open after a setting is not a door the person opens for a file — the class of `:11119`; a file that is away meets the person at the next open of it (the render's check, D5) |
| `:6737` the loudness analysis; `:8381` `MediaThen::Info` | `?` into a String; `Result<MediaInfo, String>` | the variant's phrase in the analysis's error; the clip's placement refuses by cause |
| `kt-app/src/render_dialog.rs:712-746` `open_all` | `missing: Vec<String>` ("label: string") | `Vec<(MediaId, label, MediaError)>`; the window and the summary make the phrases (D5) |
| `:757-768` `missing_sources`; `:861-863` the window's check | exists() | the same `open_all` on the disk lane (D5) |
| `:421`, `:621`, `:1013-1024`, `:1134-1141`, `:2027-2030` the window's list and the summary | labels joined | one line per source with its cause |
| `kt-app/src/program_ui.rs:73`, `save_frame.rs:754` — other callers of `open_all` | take `.0` or the joined strings | take the list; each line names the cause where a person reads it |
| `kt-app/src/fx_thumbs.rs:858`, `reel_preview.rs:583`, `:819`, `copies_ui.rs:128` | `open_source_or_placeholder(…).0`, `.ok()` — the error is dropped | unchanged in what they do: a placeholder or nothing; their error now carries a cause they do not need |
| `kt-app/src/util.rs:214` the index service's errors; `:279` `build_peaks` | `format!("{path}: {e}")` | `format!("{path}: {}", phrase(e))` — the phrase, never the raw string |
| `kt-app/src/util.rs:316` in `build_peaks` (A1) | `FfmpegSource::open_indexed(…).map_err(\|e\| e.to_string())?` — the `FfError` folded at the source | `MediaError::from(e)`; the words are made one row above, at the index service's line — the phrase, never the raw string (task 4.7) |
| `kt-app/src/app.rs:11119` `max_source_resolution_of` | `if let Ok` — dropped | unchanged: a fact-finder, not a door |
| `kt-app/src/app.rs:6121-6128` `create_generator_at` (A1) | `open_source(&path)` of a PSEUDO path (`gen_kind_path`); `Err(e) => { self.note(e); return; }` — an Info notice with the door's text, nothing created | `refuse()` with the phrase of the cause (`Unknown` — `open_pseudo`'s text folded at the factory's door; `media.not_added` with the generator's name), nothing created, no history step: the class of row 1301 at another gesture (task 4.3) |
| `kt-app/src/thumbs.rs:585-587`, `:662-664`, `:866-868` — the thumbnail service's three openers: durations, thumbnails, the poster (A1) | `open_source(&path).ok()` for a pseudo path or without a DB, else `FfmpegSource::open_indexed(…).ok()`; `None` is an honest failure of the cell (`fail`, `:749`) | unchanged in what they do: a file that does not open gives no thumbnail; a placeholder media's thumbnail is its plate (D7) and never comes through these openers |
| `kt-app/src/listen.rs:62` — the analysis's opener (A1) | `crate::util::open_source(&file).ok()`; a file that does not open makes no series, nothing is said | unchanged: a background analysis, not a door — no series for a file that does not open; its error carries a cause it does not read |
| `kt-app/src/render_dialog.rs:1010` — the render's ear (`listen::ensure`'s opener; the re-walk) | `crate::util::open_source(f).ok()` — dropped | unchanged (the class of `listen.rs:62`: a render never depends on a background job) |
| `kt-app/src/render_dialog.rs:1049` — `normalize_step`'s sources (the re-walk) | `open_all(…, Facts).0` — the missing are dropped | unchanged in what it does: its placeholders are the render's own list's (`:1017-1018`), one definition (D5) |
| `kt-engine/src/worker.rs:707` | `Err(_) => {}` — an audio burst's error is swallowed | unchanged here (found-defects 1305 says it); it never meets an open error: the sources it reads are opened |
| `kt-media/src/copy.rs:320-323` `open`; `:422-424` `original`; `:429-432` `copy` — the trait `CopyMaker` (A1: `:429-431`; `open` and `original` — the re-walk) | `Result<_, String>`: `format!("{e:?}")` — the DEBUG text of an `FfError` — at `open`; the factory's String at `copy` | the three answer `MediaError`: a door follows the door under it; the Debug text is printed nowhere (task 3.4) |
| `kt-media/src/copy.rs:434-440` `check_camera` (A1: `:435`) | `Mismatch::Unreadable(e.to_string())` — of the kt-ffmpeg door's `FfError` at `:435`, of the copy's probe at `:439` | `Mismatch::Unreadable(MediaError)`: the open's by `From`, the probe's (not an open) inside the same variant as `Unreadable(text)` (task 3.4) |
| `kt-engine/src/copies.rs:345-378` `swap`; `kt-app/src/copies_ui.rs:167` (the state's word with the warn icon), `:329` (`pcache::UNREADABLE`), `:300` (`facts()` answered `None` — the path) (the re-walk) | the trait's String is kept as the job's `failed` and shown raw — `Decode("no video decoder")` in a person's window | an open failure crosses kt-engine as the variant and the window says `phrase()` — with `pcache::UNREADABLE` at `:329`, as the state's word at `:167`; a MAKING failure keeps its text; `:300` says the path as today (task 3.4) |
| `apps/kt-cli/src/main.rs:1480-1505` `open_sources` | `Err(format!("{resolved}: {e}"))`, or "skipped (not on this machine)" | `Err(format!("{label}: {}", phrase(e)))`; the skipped line the same (D5) |
| `apps/kt-cli/src/main.rs:2246-2256` — the `frame` command's opens (the re-walk) | `Err(_) if allow_missing` — a `PlaceholderSource::new(name)` without a cause; `Err(e)` — `eprintln!("{}: {e}; --allow-missing draws its placeholder")`, exit 1: the raw string | the line says the phrase; with `--allow-missing` the placeholder is built `with_cause` — its plate says why (D7); the rule and the exit code are as they were (t389) (task 5.2) |
| `apps/kt-cli/src/main.rs:2340-2348` — the render's `open_all` closure of kt-cli's own (A1: `:2342-2346`) | `.map_err(\|e\| format!("{}: {e}", m.path))?` — the fold; `:2360` prints it | the closure's error carries the path and the variant; the one `eprintln!` of the command makes the line by `phrase()` — a refusal of one line per source with its cause, as `open_sources`'s (D5) (task 5.2) |
| `apps/kt-cli/src/main.rs:1119-1121` `pause_scan`; `:1244-1246` `preview_run` (A1) | `eprintln!("  skipped: {}: {e}", m.path)` — the raw string | `eprintln!("  skipped: {}: {}", m.path, phrase(&e))` — the cause's phrase, as `open_sources`'s skipped line (D5) (task 5.2) |
| `apps/kt-cli/src/main.rs:166-175` `decode_check` (A1: `:173`); `:969` `decode_all` (the re-walk) | `println!("{}: {e}", m.path)` — the `FfError`'s Display; `.map_err(\|e\| e.to_string())?` into an export-log fact | unchanged in form: a developer's proof without a catalogue — its line changes with `FfError`'s `Display` (D1: "no video decoder for hevc") |
| `apps/kt-cli/src/main.rs:949` (the facts of a project's sources); `:1680` `wand_config`'s opener; `:1715` `listen::ensure`'s opener (A1) | `if let Ok(src) = factory::open_indexed(…)`, `.ok()`, `.ok()` — dropped | unchanged: a fact-finder and two analysis openers, not doors (the classes of `:11119` and `listen.rs:62`) |
| `apps/kt-cli/src/showcase.rs:55`; `apps/kt-cli/src/gpushare.rs:44` (the re-walk) | `let Ok(src) = FfmpegSource::open(&path) else { continue }` — a finder of media in a folder; a bench's `open_pseudo(…).ok()` / `FfmpegSource::open(…).ok()` | unchanged: what does not open is not media for the showcase and is not benched |
| tests that build the error by hand: `kt-engine/tests/render_cache.rs:1350`, `wand_follow.rs:997`, `kt-app/src/mask_tests.rs:783` | `Decode("cut")` | unchanged: `Decode` stays for a decode that failed in the middle of a file |

## Goals / Non-Goals

**Goals**

- A person who drops a file that does not open is told which of the four it was, in his language, in
  red or in a warning, with the codec named when the codec is the cause — and told nothing about packages.
- The render window and the render mean one thing by "unavailable", and the window's list says why.
- The loaded FFmpeg's absent decoders are one line of the FFmpeg report, asked off the UI thread.
- Two fixtures — a sound with a gap in its timestamps, a video whose frames come unevenly — and the tests
  on them, in place of a detector.
- A placeholder says why on its plate: in the preview, on the timeline, in the export.

**Non-Goals** (the card's Verdict and the order)

- A VFR detector and an offer to transcode: the frame is chosen by the real timestamp
  (`source_impl.rs:1883-1921`); nothing is detected or offered.
- A package's name anywhere, the download button, the startup verdict "no FFmpeg" as a window of its own,
  the encoders half of the startup check, the delivery guards — F-RES-008's.
- The genre of an error message (F-HLP-008), a missing source as a word of the interface (F-HLP-012),
  the project check before a render as a feature of its own (F-HLP-011), pictures and frame sequences
  (F-MED-003).
- Fractional project rates (23.976, 29.97) — the card lists them; not ordered here.
- Unloading FFmpeg in a running process (D6).

## Decisions

### D1 — The cause is a type

kt-ffmpeg names the cause where it is known:

```rust
pub enum FfError {
    #[error("FFmpeg not found.\n{0}")]           NotFound(String),
    #[error("loading FFmpeg: {0}")]              Load(String),
    /// The path names no file the process may read.
    #[error("there is no file at this path: {0}")] NoFile(String),
    /// The container was read; a stream's codec has no decoder in the loaded FFmpeg, or the
    /// decoder refused to open. `facts` is the probe's: known before any decoder is opened.
    #[error("no {stream} decoder for {codec}")]  NoDecoder { stream: StreamKind, codec: String, detail: String, facts: Box<Probe> },
    /// The file is there and the probe did not read it as media.
    #[error("not read as media: {0}")]           Unreadable(String),
    #[error("{0}")]                              Av(String),
    #[error("no such stream or position")]       OutOfRange,
}
```

- The classification is by the code `avformat_open_input` and `avformat_find_stream_info` answer:
  ENOENT, EACCES, EPERM, ENOTDIR, ELOOP — `NoFile` with `av_strerror`'s words; anything else —
  `Unreadable` with the same words. A directory and a dangling link are `NoFile` by the OS's own answer.
- `NoDecoder` carries what was known before the decoder was asked: `open_with_index` builds the whole
  `Probe` at `:800-868` and opens the decoders after it (`:871`, `:876`); the error takes the probe with
  it. So a file without a decoder is not "a file of unknown length": it is a file of known length whose
  frames cannot come yet (D4).
- kt-media mirrors it one-to-one:

```rust
pub enum MediaError {
    OutOfRange,
    Decode(String),
    /// The system has no FFmpeg this build can load: the loader's report, carried whole (F-RES-008's).
    NoFfmpeg(String),
    NoFile(String),
    NoDecoder { stream: StreamKind, codec: String, detail: String, facts: Box<MediaInfo> },
    Unreadable(String),
    /// The path names a source this build cannot raise (a generator of a newer build).
    Unknown(String),
}
```

  `impl From<FfError> for MediaError` maps `NotFound | Load → NoFfmpeg` and each new variant to its
  own; `Decode` stays what it was — a failure in the middle of a read.
- `factory::open_source` answers `Result<Box<dyn MediaSource>, MediaError>`; `kt-app`'s three doors
  carry the variant; the fold into a `String` happens in one function, `phrase(&MediaError)`, in the
  catalogues (D8), and nowhere else. The walk's table says each site.
- `#[non_exhaustive]` is not put on either enum: both are the workspace's own, and a missed match must
  be a compile error, not a default branch.

### D2 — The phrase names the codec, never a package

- `avcodec_get_name` is bound in the loader's table for the four majors (V6–V9: the function is in
  libavcodec since version 53 — FFmpeg 0.9, 2011). It is a mandatory symbol, not an optional one: a
  build without it is not an FFmpeg.
- The name is FFmpeg's own short name — `hevc`, `h264`, `av1`, `aac` — the string every tool prints, in
  every distribution. The long name (`avcodec_descriptor_get`) is not asked: one more symbol for words a
  person does not need next to the short one.
- A package's name is said nowhere. `apt`, `dnf`, `pacman`, `zypper`, `brew`, `winget`, `choco` and
  `ffmpeg-…-win` are looked for by t3698 in all five catalogues' new keys, and the test is red on one.

### D3 — The poll of decoders: what, where, when; F-RES-008's ground

- **What.** `kt_ffmpeg::available_decoders()` — the pair of `available_encoders()`: for each codec of
  one table, `kt_ffmpeg::decoders::TABLE` (video: h264, hevc, av1, vp9, vp8, mpeg2video, mpeg4, theora,
  prores, dnxhd, mjpeg; audio: aac, mp3, ac3, eac3, opus, vorbis, flac, pcm_s16le, alac, dts),
  `avcodec_find_decoder(id)` and its name. Nothing is opened and no file is read: a registry ask, a
  table of twenty. The answer is `Vec<DecoderFact { name, stream, present }>`; `absent_decoders()`
  gives the names that are not there.
- **When.** Once per load of FFmpeg — a static beside the loader's backend, forgotten by `rescan()`
  (`lib.rs:522`), which may load another FFmpeg. Not in the first frame: `init()` is lazy and
  loads five libraries (`lib.rs:983`…); invariant 12.
- **Where.** The index lane's first job. `IndexService::start` (`kt-app/src/util.rs:140`) posts one
  `IndexTask::Poll` before any media is queued; the lane is of class `Background` (`:150`), paused
  while a project plays, and it runs when the scheduler gives it time after the window is on screen.
  The same lane and the same moment F-RES-008's card names for its startup check ("The right place is
  the same background thread that already warms the index").
- **Shown.** The FFmpeg window gets one line, "Decoders absent: hevc, av1" or "Decoders: every codec of
  the table has its decoder"; `kt-cli ffmpeg` prints the same line under the hardware section; the exit
  code is as without it. The line is the report's (`search_report_data()`, `lib.rs:604`): a field, not a
  window.
- **What this change takes from F-RES-008's surface, and what it leaves.** Taken: the lane and the
  moment; the decoders' half of the check; the report's line. Left to F-RES-008: the verdict "no FFmpeg
  at all" said at startup before any file is touched; the major's line; the encoders' half; the words
  about packages and the download button; one message instead of N when the cause is the system's —
  this change says the cause per source and folds nothing; the delivery guards. `NoFfmpeg` is carried
  across the bridge whole here and said where a file failed to open, with the address of the FFmpeg
  window; its wording is F-RES-008's to make.
- The phrase at a failure does not wait for the poll: the failing file's codec is known at the failure
  (`D1`). The poll is for the person who has not dropped a file yet.

### D4 — The gesture of adding: what a person sees, by cause

`add_media_clip_opened` (`app.rs:8108-8153`) and `MediaThen::Place` (`:8185-8191`) answer by the
variant, through one body:

| Cause | The model | The status line | The bell and the journal | The words (en; ru in D8) |
|---|---|---|---|---|
| `NoFile` | nothing added; the history has not moved | the error style, red (`refuse`, `:4280-4285`) | a notice of severity Warn; `REFUSE` in the journal | "«gone.mp4»: not added — there is no file at this path" |
| `Unreadable` | nothing added | red | the same | "«notes.mp4»: not added — the file is not read as media: Invalid data found when processing input" |
| `NoFfmpeg` | nothing added | red | the same | "«clip.mp4»: not opened — FFmpeg is not found"; for N files of one gesture ONE refusal, never N |
| `NoDecoder` | the media and the clip land at the drop in one history step; the clip is as long as the file; the media is in `placeholder_media`, its cause kept (`placeholder_causes: HashMap<MediaId, MediaError>`) | the ordinary "added" is not said; the warning's words stand | `warn` (`:4289-4294`): severity Warn, `WARN` in the journal; it stands while the clip does | "«clip.mp4»: added as a placeholder — this FFmpeg has no hevc decoder. Start the program again after the system's FFmpeg changes." |

Why the line falls where it does:

- **No file, not media, no FFmpeg — an error, nothing added.** The main spec's rule stands ("Adding
  media to the project MUST NOT silently turn a typo into a stub", `media-index/spec.md:355`) and
  rule 16 says in what style. A text file under a media name is the same case for the person as a typo:
  nothing to keep.
- **No decoder — the clip lands.** The gesture is possible: the file is media, its length and size are
  known (D1), and what is missing is the system's, not the file's. The person keeps his place in the
  cut; when the decoder comes the frames take the clip's place by the returning-file swap (t211's
  path). The order asks for this ("a source in the timeline as a placeholder with the cause, a notice
  of the Warn level with the codec").
- **A warning, not an error, for the decoder** — and it stands. The owner's C33 rule: a state is shown
  where the person looks, for as long as it stands; nothing that tells a cause flashes. The plate is
  on the clip (D7), the notice is in the bell, the hover of the clip names the cause.
- The "added" notice (`ADDED`, `:8152`) is not said for a placeholder: it would say the opposite of
  what the person sees.

### D5 — One definition of "unavailable" in the render window

- `missing_sources` keeps its name as the window's check (`render_dialog.rs:861-863`, already on the
  disk lane) and loses its body: it calls `open_all(&doc, base, db, Purpose::Facts)` and keeps
  `(MediaId, label, MediaError)` of every source the opening refused. The same function the render
  calls at `:1017`. The two names stay so that t3697 can hold them to one list — an edit that gave
  the window a definition of its own again would be red the same day.
- Cost, said: the check opens every source of the project once — a probe and a stream read; the packet
  index from the sidecar when the file is unchanged, a scan when it is not — as the render will. The
  window is usable meanwhile and the list arrives when it arrives (as today); Start is not held by it,
  because the list is a warning and the render goes on with stubs (`export/spec.md:326-331`).
- The list: one line per source — "«gone.mp4» — there is no file at this path"; "«clip.mp4» — this FFmpeg
  has no hevc decoder" — made by `phrase()`. The summary after the render counts the stubs as before and
  names them the same way.
- kt-cli: the refusal is one line per source with the cause (`main.rs:1503`); the "skipped" line of the
  non-strict path too.

### D6 — A project's placeholders: the cause kept, the watch by cause, what stays

- At the project's opening every unavailable source is a placeholder, whatever the cause — as today
  (t209) — and each line of the bell says the cause's phrase in the brackets of `media_missing`
  ("«a.mp4»: source unavailable, a placeholder is shown (this FFmpeg has no hevc decoder)"); the
  counter (`media_missing_count`) stands as before. The cause is kept per media
  (`placeholder_causes`), and `PlaceholderSource` holds it for its plate (D7).
- **The watch asks by cause.** `poll_returned_sources` opens every placeholder's path on each focus
  and Play event (`:6160-6194`): for a file away that is right — the file may come back; for a file
  without a decoder it is a full probe at every event for an answer that cannot change (the libraries
  are loaded once; their decoders do not change under a running program; the decoder's lack is found
  only after the probe and, without a sidecar index, after a scan of the file). After: the cause is
  `NoDecoder` or `NoFfmpeg` — not asked; `NoFile`, `Unreadable`, `Unknown` — asked as today.
- **What stays, and why.** A decoder that comes with a new FFmpeg is not seen by a running process:
  the tables of function pointers are `'static` in every open source (`&'static Api`), and a library
  once loaded keeps its code until the process ends. Unloading it with sources alive is a crash;
  unloading it with none alive means a process-wide quiesce of every decoder and every context that
  holds a pointer — a change of its own, not ordered. The notice's last step says so: "Start the program
  again after the system's FFmpeg changes." The owner's C32 rule — a state that makes the person leave
  his work is a defect to build away — is met honestly rather than hidden: what it costs is a start
  and the reopening of the project, no work; the project's own reopening swaps the placeholders by
  itself, since the new process finds the decoder.

### D7 — The plate says why

- `PlaceholderSource::with_cause(label, cause: Option<MediaError>)`; `new(label)` stays for the
  generators' named placeholder (no cause, no tag). The facts come with the cause: a `NoDecoder`
  placeholder has the file's length and size; the others `NO_END`, 640×360, as today.
- Under the name, in the pixel font, the tag: `NO FILE`, `NO DECODER: HEVC`, `NOT MEDIA`, `NO FFMPEG`.
  The codec is FFmpeg's name in upper case. The font is Latin — Cyrillic and CJK are "?" in the name
  today (`placeholder.rs:1-15`), and the tag is English in every language for the same reason: the
  plate is drawn by the 3×5 font so that it is the same in the preview, on the timeline and in the
  export, with no system font. The words in the person's language are the bell's and the hover's (D8).
- One plate, one body: the clip on the timeline, the bin's thumbnail, the preview and the exported
  frame show the same picture. In an export the plate with its tag says why a picture is missing to
  the one who watches the file — the stub's reason since R.33 item 10 ("it is immediately visible
  what is missing") extended to "and why".
- The frame is deterministic per (name, cause, quality); t208's rule stands; t3696 reads the tag.

### D8 — The words in five catalogues

Every catalogue (`src/apps/kt-app/i18n/{ar,en,es,ru,zh-Hans}.toml`) gets the same keys with the same
placeholders (`build.rs` fails a catalogue that lacks one). English and Russian are designed here;
the other three are written at the apply from the English, as every key is.

| key | en | ru |
|---|---|---|
| `cause.no_file` | there is no file at this path | «по этому пути нет файла» |
| `cause.no_decoder` | this FFmpeg has no {0} decoder | «в этом FFmpeg нет декодера {0}» |
| `cause.decoder_refused` | this FFmpeg's {0} decoder refused the file ({1}) | «декодер {0} этого FFmpeg отказался открывать файл ({1})» |
| `cause.not_media` | the file is not read as media: {0} | «файл не читается как медиа: {0}» |
| `cause.no_ffmpeg` | FFmpeg is not found | «FFmpeg не найден» |
| `cause.unknown` | the program cannot raise this source: {0} | «программа не может поднять этот источник: {0}» |
| `media.not_added` | {0}: not added — {1} | «{0}: не добавлено — {1}» |
| `media.not_opened` | {0}: not opened — {1} | «{0}: не открыт — {1}» |
| `media.added_placeholder` | {0}: added as a placeholder — {1}. Start the program again after the system's FFmpeg changes. | «{0}: добавлен как заглушка — {1}. Запустите программу заново после смены системного FFmpeg.» |
| `media_missing` (stands) | {0}: source unavailable, a placeholder is shown ({1}) | «{0}: исходник недоступен, показана заглушка ({1})» |
| `render.missing_line` | {0} — {1} | {0} — {1} |
| `ffmpeg.decoders_absent` | Decoders absent: {0} | «Нет декодеров: {0}» |
| `ffmpeg.decoders_all` | Decoders: every codec of the table has its decoder | «Декодеры: у каждого кодека таблицы есть декодер» |
| `media.hover_placeholder` | {0} — {1} | {0} — {1} |

- `phrase(&MediaError)` is the one place a variant becomes words; it is called where the person reads
  (the status line, the bell, the window's list, kt-cli's output), never stored.
- FFmpeg's own words (`av_strerror`: "Invalid data found when processing input") are not translated:
  they are the system's. The catalogue's words around them are.
- The last sentence of `media.added_placeholder` is said only for `NoDecoder` and `NoFfmpeg` — the two
  causes a new start cures (D6).

### D9 — A gap in a sound's timestamps is silence, not a shift

- `AudioPath::push_frame` (`source_impl.rs:1340-1354`) anchors the FIFO once: `fifo_start` is the first
  frame's timestamp in output samples, and every later frame is appended as if the stream were
  contiguous. A file whose decoded frames jump — a phone's recording with a piece of its sound dropped,
  a cut container — has its sound after the gap half a second early and hands out half a second fewer
  samples than the container's length says.
- The cure: when a frame's timestamp is later than the FIFO's end by more than one frame's length, the
  gap is silence — the anchor moves so that the FIFO's end is the frame's timestamp (`fifo_start =
  frame_ts − fifo_len`); a read that falls wholly before the FIFO's start answers silence without
  consuming, as a read past the end does (`worker.rs:703-705`); a seek into the gap lands before it
  and reads forward through the same branch. The threshold is one frame of the stream's own length,
  so a codec's irregular frame sizes (AAC's priming, a resampler's rounding) are not gaps.
- The fixture, `src/fixtures/gen.sh`: `sine48k_gap.mkv` — a 440 Hz sine of 2 s at 48 kHz whose frames
  from t = 1 s are shifted by 0.5 s (`asetpts='pts+(gte(t,1)*0.5)/TB'`), FLAC in Matroska: the one
  container that keeps a hole in its timestamps as a hole.
- t3694 reads burst by burst from 0 to the end: the count of samples equals the container's length ×
  48 000; the bursts of the gap are silence; the bursts before and after it are not; the sound
  resumes no earlier than 1.45 s. **Expected red on the old code** (2.0 s of samples, the sound back
  at 1.0 s).

### D10 — A video read by its timestamps: the fixture that proves the rule

- The rule is built: the frame for a tick is the one with the greatest timestamp not after it
  (`source_impl.rs:1883-1921`, `target_ts`, `prepare_for`). No file whose frames come unevenly is in
  `gen.sh`, and no test reads one.
- The fixture: `testsrc_vfr.mkv` — testsrc at 25 fps with frames 1 and 2 of every five dropped
  (`select='not(between(mod(n,5),1,2))'`, `-fps_mode vfr`; FFmpeg 5.1 and later — the host has 6.1,
  the container 9), H.264 in Matroska: spans of 120, 40 and 40 ms.
- t3695 scans the file at 5 ms to learn each frame's bytes and its first tick, then asks for the frame
  of every tick of a 30 fps grid: it equals the frame whose span holds the tick; two ticks of one span
  give the same bytes; the first tick past a frame's timestamp gives that frame. Thirty frames in all.
- **A guard, not a cure**: expected green on the old code. It is here because the card's detector was
  refused in its favour ("fixtures and tests instead of a detector"), and because D9's neighbour —
  the same stream object's video half — had no file to be wrong on.

### D11 — The stand-in `KT_FFMPEG_NO_DECODER`

- A machine that decodes everything cannot show cause 3 live, and a container of a codec no build
  decodes cannot be named for every build. kt-ffmpeg gets one stand-in, read once at the first open:
  `KT_FFMPEG_NO_DECODER=hevc,av1` — the names of codecs whose decoder `open_decoder` pretends not to
  find (`avcodec_find_decoder` answers null for them), and the poll reports absent. The product's
  lines are the same either way: one `if` at the lookup, the seam the test needs and nothing more.
- It stands in the live rig's environment alone (`scripts/live-check.sh` passes it to
  `scripts/live/why_not_open.py`); no file of the product reads it, no test outside kt-ffmpeg's own
  sets it in-process — the kt-app and kt-cli tests set it before the program's start.
- The stand-in is the form `video-device-recovery` chose for a loss no live run can make
  (`KT_VIDEO_DEVICE=lost-after=N`).

## Risks / trade-offs

- **The pre-render check costs an open per source** (D5). A project of fifty unchanged files opens
  each from its sidecar index in milliseconds; a project of fifty changed 4K files scans them once on
  the disk lane — as the render itself does a moment later, from the same sidecar. The list may arrive
  after the person has read the window; it is a warning before the start, and Start does not wait.
  The alternative — `exists()` and a second definition — is the defect.
- **The tag on the plate is English in every language** (D7). The pixel font is Latin by design
  (determinism, no system font, the same picture in the export); the name itself is "?" outside
  Latin today. The translated words are where a person reads a sentence: the bell, the status line,
  the hover.
- **A clip of a `NoDecoder` placeholder has the file's length but no frames** (D4). The person sees
  the plate for as long as the decoder is missing; the trim and the tail hatching work on the length.
  If the file is replaced by a shorter one before the decoder comes, the swap notes the new length in
  the model as for any returned file (R.63 item 2).
- **`NoDecoder`'s `facts` box in an error** (D1). An error that carries a `MediaInfo` is unusual; the
  alternative — opening the file twice, once for the facts — is a second probe of a file that just
  failed. The box is moved out where the placeholder is built and never cloned.
- **The watch's rule by cause depends on the cause being right** (D6). A decoder that refuses to open
  for a reason of the file's (`detail` not empty) is classified `NoDecoder` and not asked again: the
  person is told to copy the file again only if that is what the detail says. The refusal of a decoder
  is rare and its words are shown; t3691 holds the classification.
- **The audio gap's threshold** (D9): a stream whose frames are legitimately longer than one frame
  apart (a still image's audio track with sparse packets — none exists in practice) would be read as
  silence between. The threshold is one frame of the stream's own length; t3694 and the conformance
  tests of `ffmpeg_conformance.rs` (t10 series) hold both sides.

## The tests

Numbers are mine: t3690–t3699 and from t4902 (t4900, t4901 are taken). "Red" is expected on the old
code; "guard" is expected green there and stands for the rule.

| test | where | what | old code |
|---|---|---|---|
| t3690 | `src/libs/kt-ffmpeg/src/source_impl.rs` | the classifier: a path that names no file, a directory, a text file → `NoFile`, `NoFile`, `Unreadable`; FFmpeg's words kept | red |
| t3691 | `src/libs/kt-ffmpeg/src/lib.rs` | `avcodec_get_name` bound: `hevc`, `h264`, `aac`; `NoDecoder`'s Display names the stream and the codec and no package; the stand-in makes the lookup answer null for the named codecs and for no other | red |
| t3692 | `src/libs/kt-ffmpeg/src/muxer_impl.rs` | `available_decoders`: every codec of the table answers; h264 and aac present; `iostats::OPENS` and `PACKET_READS` do not move; the second ask is the first's answer | red |
| t3693 | `src/libs/kt-media/src/factory.rs` | the bridge: each `FfError` → its `MediaError`; `open_source` of the three paths gives the variants, never `Decode` nor a String | red |
| t3694 | `src/libs/kt-media/tests/ffmpeg_conformance.rs` | the gap fixture: samples = length × 48 000; the gap is silence; the sound resumes at its container time | red (D9) |
| t3695 | `src/libs/kt-media/tests/ffmpeg_conformance.rs` | the uneven fixture on a 30 fps grid: the greatest timestamp not after the tick | guard (D10) |
| t3696 | `src/libs/kt-media/src/placeholder.rs` | the plate: a tag per cause; deterministic; two causes differ; a long tag is cut with "…" | red |
| t3697 | `src/apps/kt-app/src/render_dialog.rs` | `missing_sources` and `open_all` give one list for a file away, a text file and a good file; the lines name the cause | red |
| t3698 | `src/apps/kt-app/src/layout_tests.rs` | the gesture by cause: red and nothing added for `NoFile`, `Unreadable`, `NoFfmpeg` (one refusal for N); `NoDecoder` lands with the file's length, the plate, the set, the warning; no "decode failed"; no package name in the five catalogues' new keys; the phrases in five catalogues | red |
| t3699 | `src/apps/kt-app/src/layout_tests.rs` | a project of three causes opens: each named with its phrase, each plate; the watch asks the file away five times and the file without a decoder not once | red |
| t4902 | `src/apps/kt-cli/tests/cli.rs` | `kt-cli ffmpeg` prints the decoders' line (and with the stand-in names hevc and av1); `kt-cli render` refuses with one line per source and its cause | red |
| t4903 | `src/apps/kt-app/src/ffmpeg_setup.rs` | the poll: nothing asked of the loader by the end of the first frame; the index lane asks once; the window shows the line; nothing asks again | red |
| live | `scripts/live/why_not_open.py` (new) | the three drops of the ui-reach scenario with a real mouse; the render window's list; the plates; the warnings still standing after a minute | new |

A live run is paid for the gesture's hit (a drop that lands and a drop that is refused), the window's
list, and the plates — places never touched live. The phrases, the catalogue and the model are the
headless tests'.

## Migration

- Nothing stored changes: no project format, no sidecar, no preference. A project saved with a
  placeholder clip opens as it did.
- The catalogues gain thirteen keys; the five are written together (`build.rs` refuses a catalogue
  that lacks one).
- The placeholder's picture changes only for a placeholder built with a cause; the generators' named
  placeholder is as it was.
- The report's line is a field of `search::Report`: kt-cli's readers of the report see one more line;
  nothing parses the text.

## The UI checklist at apply

Items of `src/apps/kt-app/AGENTS.md`, "Checklist before closing ANY UI item" and "Classes the owner
repeated, numbered", that this change meets and how:

- **16 — an impossibility is an ERROR, not a faded hint**: the three refusals are `refuse()` — red in
  the status line, `REFUSE` in the journal (D4); the test reads the severity and the style (t3698).
- **A state is shown where the person looks, for as long as it stands (C33)**: the plate, the bell's
  warning, the hover — none flashes; the live scenario waits a minute and reads the bell again.
- **R.67 — every UI scenario carries a PATH line**: four scenarios in three capabilities (`ui-reach`, `export`,
  `media-index`), and the live
  scenario is named in their TEST lines as `scripts/live/why_not_open.py` until the file exists —
  then as `src/scripts/live/why_not_open.py`, the form `live-coverage.py` reads (it is red on a spec
  that names a scenario not on disk).
- **Localization (R.19)**: every new word is a key of the five catalogues; a raw error string reaches
  no pixel (D8).
- **A test asserts the CONSEQUENCE from where the person acts (R.40)**: t3698 drives the drop, the
  bell, the status line's style and the model; t3697 the window's list by the same call the render
  makes.
- **Say where to change it (rule 19)**: the refusal names the path; the decoder's warning names the
  codec and the last step; the FFmpeg line names the absent decoders. A package is not named (D2).
