# Spec Delta

## MODIFIED Requirements

### Requirement: A missing source is a placeholder; returning means swapping on the fly
An unavailable file SHALL get a `PlaceholderSource` — an ordinary `MediaSource` in an ordinary
worker: a dark deterministic frame with the file name, silence, a duration of "practically
infinite", with no frame grid of its own. Every placeholder SHALL carry the cause the file did not
open with (media-index, "Why a file did not open is a type, and the phrase names the codec"), and
its plate SHALL say it under the name in the pixel font — `NO FILE`, `NO DECODER: HEVC`, `NOT MEDIA`,
`NO FFMPEG` — in the preview, on the timeline and in the export: one plate, one body. The project
opens and plays, each missing file
is named separately; the render goes on with a warning before and a summary after. A returned file SHALL
be substituted on the fly: shut down the worker → evict its frames from the cache → raise a new one; the position and the cache
of the other sources are not touched; the native size of the new file recomputes the decode step. Adding
media to the project MUST NOT silently turn a typo into a stub: a path that names no file, a file that is
not read as media, and a system without FFmpeg are errors — nothing is added (ui-reach, "One hint; an
impossible action is an error"). A file that is media and whose codec the loaded FFmpeg lacks SHALL be
added as a placeholder that keeps the file's own facts — its length, its size — with its cause, and a
warning SHALL stand for as long as the placeholder does: the decoder's lack is the system's, and when the
decoder comes the frames take the clip's place. A placeholder whose cause is the loaded FFmpeg itself — a
decoder it lacks, or no FFmpeg at all —
SHALL NOT be asked again in the same process: the libraries are loaded once and their decoders do not
change under a running program; the notice says that the program is started again after the system's
FFmpeg changes. A placeholder whose cause is the file — no file, or a file that is not read as media —
SHALL be asked again as a returned file is.
Why: a file that did not open used to drop out of the list, and the preview hung in "Loading" forever;
invalidation before stopping the worker allowed it to write a stub frame back after the cleanup.
The cause is on the plate since why-it-does-not-open: before it a clip in the timeline, and a picture
in an export, said which file was missing and never why, and the watch asked a file without a decoder
again at every focus and every Play — a full probe each time — for an answer that could not change.

#### Scenario: The stub frame is deterministic and captioned
- **WHEN** the stub is read twice, at different times, with a non-ASCII name
- **THEN** the bytes are identical, do not depend on time, the caption is visible, different names give different frames, non-ASCII → "?", the audio is silence, the duration > 1000 h
- **TEST** t208 (`src/libs/kt-media/src/placeholder.rs`)

#### Scenario: The plate says why
- **WHEN** a placeholder is built for one name with each of the four causes, and read twice
- **THEN** the plate carries the name and under it the cause's tag (`NO DECODER: HEVC` names the codec in upper case); the same placeholder read twice gives the same bytes; two causes with one name give two different frames; a tag longer than the plate is cut with "…" as the name is
- **TEST** t3696 (`src/libs/kt-media/src/placeholder.rs`)

#### Scenario: A project with missing sources opens
- **WHEN** two files of the project are absent
- **THEN** the project is open, each is named in the notifications, the preview is filled with stubs
- **TEST** t209 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: A project with sources of three causes opens
- **WHEN** a project opens with a file away, a file that is not media under a media name, and a file whose codec the loaded FFmpeg lacks (by the stand-in `KT_FFMPEG_NO_DECODER`)
- **THEN** each is named in the notifications with its cause — "there is no file at this path", "the file is not read as media: …", "this FFmpeg has no h264 decoder" — each is a placeholder whose plate says the same, and the counter of unavailable sources stands as before
- **PATH** open a project of three clips — `gone.mp4` away, `notes.mp4` a text file, `clip.mp4` ordinary — with `KT_FFMPEG_NO_DECODER=h264` → the bell holds three warnings, each naming its file and its cause → click each clip: its plate says `NO FILE`, `NOT MEDIA`, `NO DECODER: H264`
- **TEST** t3699 (`src/apps/kt-app/src/layout_tests.rs`), `scripts/live/why_not_open.py`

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

#### Scenario: A file without a decoder is added with its own length
- **WHEN** an ordinary file is dropped on a track while the stand-in `KT_FFMPEG_NO_DECODER=hevc` stands, and the same file without the stand-in
- **THEN** with the stand-in the media and the clip land at the drop in one history step, the clip's length is the file's own — the same as without the stand-in — the placeholder's facts are the file's, its plate says `NO DECODER: HEVC`, the placeholder's set holds the media and a warning names `hevc`; without it the clip is an ordinary one of the same length
- **PATH** drop `clip.mp4` on a track with `KT_FFMPEG_NO_DECODER=hevc` → the clip lands where it was dropped, as long as the file, its plate says `NO DECODER: HEVC`, the bell says: added as a placeholder — this FFmpeg has no hevc decoder
- **TEST** t3698 (`src/apps/kt-app/src/layout_tests.rs`), `scripts/live/why_not_open.py`

#### Scenario: A file without a decoder is not asked again; a file away is
- **WHEN** a project holds two placeholders — one of a file away, one of a codec the loaded FFmpeg lacks — and the window gets and loses the focus five times
- **THEN** the media lane opens the file away five times and the file without a decoder not once; the first is substituted when its file comes back, the second stays and its warning says that the program is started again after the system's FFmpeg changes
- **TEST** t3699 (`src/apps/kt-app/src/layout_tests.rs`)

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

When FFmpeg is loaded, the report SHALL also say which decoders of the program's table the loaded
FFmpeg lacks — "Decoders absent: hevc, av1", or that the table is covered — in the FFmpeg window and in
`kt-cli ffmpeg`'s output. The decoders SHALL be asked once per process, on the background lane of the
index after the first frame, never in the first frame (invariant 12): `avcodec_find_decoder` for each
codec of the table, no decoder opened, no file read. A package's name MUST NOT be said anywhere in it.
Why: on Windows there are several causes of failure, and they are not obvious (a static build, FFmpeg 9,
a mixed set). Without a named cause the user sees only placeholders and does not know
what to do. The same holds for hardware encoding: "no hardware encoder" has a device cause (no
render node in the sandbox, no driver, a driver that cannot encode H.264) that only the machine
itself can name, and the Flatpak guide sends people to this report.
The decoders are in the report since why-it-does-not-open: a system FFmpeg may be built without a
codec (a distribution's free build has no H.264 encoder, a minimal one no decoder for this or that),
and the person learned it only file by file. A package's name is not said: it differs by distribution,
and a wrong name is worse than the codec (the owner's card F-RES-009).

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

#### Scenario: The report names the decoders the loaded FFmpeg lacks
- **WHEN** `kt-cli ffmpeg` runs with FFmpeg loaded; then with the stand-in `KT_FFMPEG_NO_DECODER=hevc,av1`
- **THEN** the output has one line "Decoders absent: …" naming `hevc` and `av1` under the stand-in and naming none where the build has every codec of the table; no package is named; the exit code is as without the line
- **TEST** t4902 (`src/apps/kt-cli/tests/cli.rs`)

#### Scenario: The decoders are asked after the first frame, on the index lane, once
- **WHEN** the program starts with FFmpeg loaded and a project without media
- **THEN** by the end of the first frame FFmpeg's loader has not been asked for anything; the index lane's first job asks the table once and the FFmpeg window shows the line; the window's opening, a project's opening and an hour of rest ask nothing more
- **TEST** t4903 (`src/apps/kt-app/src/ffmpeg_setup.rs`)

## ADDED Requirements

### Requirement: Why a file did not open is a type, and the phrase names the codec
Why a file did not open SHALL be a variant, never a string folded on the way: in kt-ffmpeg
`FfError::{NoFile, NoDecoder, Unreadable}` beside `NotFound` and `Load`; in kt-media
`MediaError::{NoFfmpeg, NoFile, NoDecoder, Unreadable, Unknown}` beside `OutOfRange` and `Decode`.
`NoFile` — `avformat_open_input` answered that there is no file at the path or that it cannot be
read. `NoDecoder { stream, codec, detail }` — the container was read and `avcodec_find_decoder` found
no decoder for a stream's codec, or the decoder it found refused to open (`detail`, empty when none
was found); `codec` is FFmpeg's own name of the codec (`avcodec_get_name`: `hevc`, `h264`, `aac`).
The probe's facts are known before any decoder is opened and SHALL travel with the error: the
placeholder built from a `NoDecoder` keeps the file's length and size.
`Unreadable` — the file is there and the probe did not read it as media, with FFmpeg's words.
`NoFfmpeg` — the loader's report, carried whole: its words, its window and its package names are
F-RES-008's, not this change's. `kt_media`'s bridge from `FfError` SHALL map each variant to its own,
and `factory::open_source` SHALL answer `MediaError`, not a `String`.

The phrase a person reads SHALL be made from the variant in the catalogues, in this form: the
source's name, what became of it, and the cause — "«clip.mp4»: added as a placeholder — this FFmpeg
has no hevc decoder"; "«notes.mp4»: not added — the file is not read as media: Invalid
data found when processing input"; "«gone.mp4»: not added — there is no file at this path". The codec
SHALL be named exactly, as FFmpeg names it; a package's name MUST NOT be named — it differs by
distribution, and a wrong name is worse than the codec. In kt-cli the same phrase is a refusal's
line per source.
Why: one `Decode(String)` carried four causes a person answers differently — install or change
FFmpeg, bring the file back, copy the file again, fix a typo — and the program said
"decode failed: no video decoder" of all four, untranslated, with the codec lost at the line that
knew it (`avcodec_find_decoder`'s null at `source_impl.rs`, where `codec_id` was in hand).

#### Scenario: Every variant crosses the bridge whole
- **WHEN** each `FfError` variant is handed to kt-media's bridge, and a path that names no file, a directory, and a text file under a media name are opened through `factory::open_source`
- **THEN** each variant comes out as its own `MediaError` variant; the three paths give `NoFile`, `NoFile` and `Unreadable` — never `Decode`
- **TEST** t3690 (`src/libs/kt-ffmpeg/src/source_impl.rs`), t3693 (`src/libs/kt-media/src/factory.rs`)

#### Scenario: The phrase names the codec and no package
- **WHEN** the phrases of the five causes are made in each of the five catalogues, with `NoDecoder { stream: Video, codec: "hevc", detail: "" }` and with a detail
- **THEN** each names the source and its cause; the decoder's phrase contains `hevc` and the word "decoder"; none contains a package name — `apt`, `dnf`, `pacman`, `brew`, `winget`, `choco`, `ffmpeg-.+win` are looked for in all five — and every catalogue has all the keys with the same placeholders
- **TEST** t3691 (`src/libs/kt-ffmpeg/src/lib.rs`), t3698 (`src/apps/kt-app/src/layout_tests.rs`)

#### Scenario: The poll of decoders asks the registry and opens nothing
- **WHEN** `available_decoders` runs on a loaded FFmpeg
- **THEN** every codec of the table answers present or absent by name; on a build with H.264 and AAC both are present; the counters of opened decoders and read packets do not move; the second ask returns the first's answer
- **TEST** t3692 (`src/libs/kt-ffmpeg/src/muxer_impl.rs`)

#### Scenario: A gap in a sound's timestamps is silence, not a shift
- **WHEN** a sound file whose frames' timestamps jump by half a second in the middle is read burst by burst from its start to its end
- **THEN** the samples handed out cover the container's whole length — their count equals the length times 48 000 — the half second of the gap is silence, and the sound after the gap begins at the time the container names, not half a second early
- **TEST** t3694 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`; the fixture `sine48k_gap.mkv` of `src/fixtures/gen.sh`)

#### Scenario: A video whose frames do not come evenly is read by its timestamps
- **WHEN** a video whose frames stand at uneven timestamps is asked for the frame of every tick of a 30 fps grid
- **THEN** the frame for each tick is the one with the greatest timestamp not after the tick; two ticks inside one frame's span give the same bytes, and the first tick past a frame's timestamp gives that frame
- **TEST** t3695 (`src/libs/kt-media/tests/ffmpeg_conformance.rs`; the fixture `testsrc_vfr.mkv` of `src/fixtures/gen.sh`)
