# Review: why-it-does-not-open at be49091f03faacd9833060538ba51cdf91f6ef48 — the propose of F-RES-009 «it does not open my file» (mosh-sharp's, branch `f-res-009-propose`: one commit on orch `685861ac`) — 2026-12-22, 18:38

Reviewer: spec. Scope: the order of 16:58, item (3), read as a PROPOSE — against the owner's «v.2. open them» (`docs/user-feedback.md:3339`, `:3344`: the card is opened
first, "each proposed, reviewed and applied like any other change"), the card `docs/features/resilience/environment/codec-and-format-availability.md`, the audit. Ten
files over the base: the change's eight (985 lines; `design.md` 452, `proposal.md` 104, `tasks.md` 128, four deltas), the card (+17), the README row (2),
`docs/found-defects.md` (+6). A review by reading: no build, no test run; what ran were read-only scripts — the deltas against main, the cells of the rows counted, the
guards on exports. Line numbers are the tip's; the code's are orch `685861ac`'s. Numbers were not taken.

**Verdict: merge-ok be49091f03faacd9833060538ba51cdf91f6ef48 as a PROPOSE.** No finding. The design's facts hold where they were checked in the tree, and its decisions
hold against the owner's rule 16 and his C33 (section 1). The deltas by script: three MODIFIED keep every scenario of main and add eight, one ADDED of five (section 2).
Rows 1300–1305 and the tests' numbers are free; the card and its row are in order (section 3). The merge into orch's tip `32588b41` is clean; validate 77 of 77 and six
guards rc 0 on the merged tree, with `point-tracker`'s propose over it too (section 4). Owed before the apply's first line: **A1** — the walk's table lacks thirteen
callers; **A2** — a question shown to the owner; A3, A4 — words. The merge itself touches no product line: the change's folder, six rows, a card and its row.
Orch's tip at the verdict: `367ab85f`.

## (1) The design against the tree and the owner's words

- **The four causes, by reading** (`685861ac`): `kt_media::MediaError { OutOfRange, Decode(String) }` (`kt-media/src/lib.rs:8-13`);
  `kt_ffmpeg::FfError { NotFound, Load, Av, OutOfRange }` (`kt-ffmpeg/src/lib.rs:242-252`); the bridge folds three of them into `Decode`
  (`kt-media/src/ffmpeg.rs:211-217`) and the factory into a String (`factory.rs:115-130`); `avcodec_find_decoder` answers null at `source_impl.rs:1285` and
  `:1549` with the words "no video decoder" — the codec's name is known at that line and lost. The gesture of adding: `note(format!("{path}: {e}"))`
  (`app.rs:8117-8123`) — severity Info, outside the catalogues: row 1301's claim. The render window: `missing_sources` asks `Path::exists()`
  (`render_dialog.rs:757-768`) where the render opens every file (`:712-746`): row 1302's. The audio FIFO's anchor is set once (`source_impl.rs:1340-1354`,
  `fifo_start` never moved): row 1303's. The watch asks every placeholder at each focus and Play (`app.rs:6160-6194`): row 1304's. An audio burst's error other
  than `OutOfRange` is swallowed (`kt-engine/src/worker.rs:703`): row 1305's.
- **The card against the tree** — the design says it in its Context, and the card's new paragraph repeats it: of the card's ADDRESS four claims, three are behind the
  tree (since one-scheduler the gesture opens the file on the media lane first and adds nothing when it fails); what stands is the Info notice and the window's
  check. The change takes the card's first four bullets; the fifth is named not ordered.
- **D1, the type** — one variant per cause on both sides (`FfError::NoDecoder { stream, codec, detail, facts }`, `NoFile`, `Unreadable`;
  `MediaError::{NoFfmpeg, NoFile, NoDecoder, Unreadable, Unknown, …}`), `Decode` kept for what is neither. No `#[non_exhaustive]`, so a match that misses a
  variant does not compile — the compiler finishes the walk at the apply (A1).
- **D2, the phrase** — names the codec (`avcodec_get_name`), never a package; t3698 looks for `apt`, `dnf`, `pacman`, `zypper`, `brew`, `winget`, `choco`,
  `ffmpeg-…-win` and wants none. The owner's bar: the set of decoders "is a function of the user's machine, and therefore it cannot be printed" — the card's
  own trick; the phrase names what this machine's FFmpeg lacks, and the poll (D3) says it in the FFmpeg window as a state, not as a list.
- **D4, the gesture by cause — rule 16 and C33.** `NoFile`, `Unreadable`, `NoFfmpeg`: `refuse()` — red in the status line, `REFUSE` in the journal, nothing
  added, ONE refusal for N files. `NoDecoder`: the media and the clip land, the plate says `NO DECODER: <codec>`, a `warn` stands in the bell. An impossibility is
  an error; a state stands where the person looks — nothing here flashes; the live scenario waits a minute and reads the bell again (tasks 7.1).
- **D5** — one definition of "unavailable": the window's list is the render's own `open_all(…, Purpose::Facts)` on the disk lane; t3697 holds the two to one list.
- **D6, the watch by cause — and what stays.** `NoDecoder` and `NoFfmpeg` are not asked again; `NoFile`, `Unreadable`, `Unknown` are, as today. What stays, in
  the design's words: a decoder that comes with a new FFmpeg is not seen by a running process — "the tables of function pointers are `'static` in every open
  source … Unloading it with sources alive is a crash; unloading it with none alive means a process-wide quiesce … a change of its own, not ordered." The
  notice's last step says "Start the program again after the system's FFmpeg changes." This is A2's subject.
- **D9–D11** — the gap (the anchor moves; `asetpts` fixture, FLAC in Matroska), the uneven fixture (`select`, `-fps_mode vfr`), the stand-in
  `KT_FFMPEG_NO_DECODER` read once at the first open. The two fixture names are new to the tree (`src/fixtures/gen.sh` names neither today).

## (2) The deltas by script

| Delta | Main's scenarios | Added |
|---|---|---|
| `export` MODIFIED "A render with unavailable sources proceeds rather than being cancelled" | 2 kept (t210, t389) | 2: "The window's list and the render's are one" (PATH; t3697 + live), t4902 |
| `media-index` MODIFIED "A missing source is a placeholder; returning means swapping on the fly" | 6 kept (t208, t209, t210, t211, t2541, t316) | 4: t3696; "A project with sources of three causes opens" (PATH; t3699 + live); "A file without a decoder is added with its own length" (PATH; t3698 + live); "… is not asked again; a file away is" (t3699) |
| `media-index` MODIFIED "The FFmpeg search report is visible to the person and to kt-cli" | 2 kept (t849, t964) | 2: t4902, t4903 |
| `media-index` ADDED "Why a file did not open is a type, and the phrase names the codec" | — | 5: t3690 + t3693; t3691 + t3698; t3692; t3694 (the fixture `sine48k_gap.mkv`); t3695 (the guard; `testsrc_vfr.mkv`) |
| `ui-reach` MODIFIED "One hint; an impossible action is an error; there are no layers over the interface" | 3 kept (t172, t83, t4613/t4609) | 1: "A file that does not open says which of the three it was" (PATH; t3698 + live) |

- No scenario of main is changed or dropped; the new PATH lines are four, in three capabilities (A3).
- The live scenario is named `scripts/live/why_not_open.py` in four TEST lines (`ui-reach/spec.md:44`, `export/spec.md:31`, `media-index/spec.md:52`, `:78`).
  `live-coverage.py` reads paths under `src/scripts/live/` — so it is green before the file exists (rc 0 on the export), and task 7.2 carries the change to
  `src/scripts/live/why_not_open.py` at the commit that brings the file.
- **The shared title (A4).** `ui-reach`'s "One hint; an impossible action…" is MODIFIED by `dot-memo-popups` (active, in orch) as well. Two deltas of one
  requirement can both stand in active changes; at the archive the second one re-syncs its delta with main first — a synced delta equals the main spec's text,
  and main will then carry the first one's scenario.

## (3) The rows, the tests, the card

- **Rows 1300–1305** — free at the base (its last row is 1261) and at orch's tip (1264: `pass-head-1260`'s three); five cells each under the Internal header's
  five columns (`docs/found-defects.md:144`); open now, closed by task 8.3 with each test's red and green. Their cites hold (section 1).
- **Tests t3690–t3699, t4902, t4903** — no test of these numbers in the base, in orch's tip, in the merged trees; no other change or document reserves them
  (mosh-sharp's blocks are t3600–t3699 and t4900–t4999, `docs/orchestrator.md:386`). Every file a TEST line names exists at the base. t3694 is red on the old
  code (the gap), t3695 is a guard — tasks 6.1–6.5 say which.
- **The card** — `candidate` → `in-progress`, `round: mosh-sharp`, `point: change why-it-does-not-open`, `checked: 2026-12-22`, one paragraph that says what
  stands; the README row `candidate` → `in-progress`. `features-index.py` rc 0.

## (4) The merges

- Orch's tip moved twice while this was read. `32588b41`: (2) merged as `b0a95913`, my review of it as `32588b41` — the merge of this branch into it
  clean, tree `13827b08`. `367ab85f` (18:15: five documents, the owner's words of 16:52) — clean again, tree `5ae01d7d`. With `point-tracker`'s propose
  `43a47417` over that tip: clean, tree `14935913` (made by `git commit-tree` on no branch, for the export alone).
- On full exports of `13827b08` and of `14935913`: `openspec validate --all --strict` 77 of 77 (55 active and 22 specs); six guards rc 0 — `features-index`
  (264 notes, 0 errors), `live-coverage`, `specs-user-path`, `ktprompts-index`, `capture-guard`, `dist-check` (the export's own script, from the export's
  root).

## Owed before the apply's first line

- **A1 — the walk's table is short.** "Every caller of the three doors" (`design.md:54-87`) — its table has 26 rows; by grep over `src/` at the base these
  callers are not in it, and each needs its "Today" and "After":
  - `kt-app/src/app.rs:6121-6128` `create_generator_at`: `open_source(&path)` → `Err(e) => { self.note(e); return; }` — an Info note with the door's error,
    the class of row 1301 at another gesture; `:6227` `if let Ok(src) = open_source_for(…)` — dropped (the class of `:11119`).
  - `kt-app/src/thumbs.rs:585-587`, `:662-664`, `:866-868` (`FfmpegSource::open_indexed(…).ok()`); `listen.rs:62` (`open_source(&file).ok()`).
  - `kt-media/src/factory.rs:134-139` `open_indexed` — a public door over `open_source`, `Result<_, String>`: its type follows `open_source`'s or folds; its
    callers are `thumbs.rs:587`, `:664`, `:868`, `:1346`, `util.rs:316`, `kt-cli/src/main.rs:949`, `:1715`.
  - `kt-media/src/copy.rs:429-431` — a trait's `copy(path) -> Result<_, String>` over `open_source`; `:435` `Mismatch::Unreadable(e.to_string())`.
  - `kt-cli/src/main.rs:1119-1121` and `:1244-1246` (`eprintln!("  skipped: {}: {e}", m.path)` — the raw string, the class of `:1503-1504`); `:1680`
    (`.ok()`); `:2342-2346` — an `open_all` of kt-cli's own: `.map_err(|e| format!("{}: {e}", m.path))?`, the fold the change removes; `:173`
    (`println!("{}: {e}", m.path)` — a kt-ffmpeg door, `FfmpegSource::open`: its line changes by `FfError`'s `Display`).
  Most fall in classes the table already has ("dropped — unchanged", "folded — the phrase"); the table is the place that says so. The compiler lists every
  match at the apply — the table should be ahead of it.
- **A2 — a question for the owner, shown below.** What D6 leaves standing is said in the product's notice; by his two rules of 2026-12-20 it is said in three
  more places: `docs/guide/whats-new.md` (task 8.1), `docs/owner-checks.md` (task 8.2), and a row of `docs/found-defects.md`, open — "the FFmpeg libraries
  are not reloaded under a running program: a change of its own, not ordered". "A loss the change cannot cure is said to need the program's restart, not
  hidden" (`docs/user-feedback.md:3341`); "until it is built away, a check says so" (`:3323`).
- **A3 — words.** `design.md:441`: "three scenarios in two capabilities" → four scenarios in three (`ui-reach/spec.md:43`, `export/spec.md:30`,
  `media-index/spec.md:51`, `:77`). `tasks.md:102`: "The three TEST lines" → four.
- **A4 — the shared title.** A line in tasks (section 9): before the archive, if `dot-memo-popups` archived first, the `ui-reach` delta is re-synced with
  main; the guards run on the re-synced tree.

## A question for the owner — shown

**«After a change of the system's FFmpeg a new decoder is visible only after a new launch of the program. Accept — or order a reload of the libraries without a launch?»**
What stands: the notice's last step says "Start the program again after the system's FFmpeg changes"; the reopening of the project swaps the placeholders by
itself; no work is lost. A reload under a running process means a quiesce of every open source and every context that holds a pointer into the libraries
(the design's D6).
- **v.1. Accept** — the limit is said in What's new and in his check, a row stays open for the reload as a change of its own. *(Recommended: the case is
  rare — a system FFmpeg changed while the program runs — and it costs a start, not work.)*
- **v.2. Order the reload now** — a change of its own is proposed and reviewed before this one's apply.

## Not verified — what a run would tell

- Everything of the product: the classifier, the name, the poll, the anchor, the stand-in, the gesture by cause, the window's list, the watch — the apply's.
- t3694's red on the old code, t3698's red; the two fixtures read back in the FFmpeg 9 container (tasks 1.2); the live scenario.
- The Windows side: the stand-in and the classifier under `windows-test.sh --check` (task 9.4).

---

# Re-check: the design's revision by the review — `wdo-design-a1a3a4` at `4117197f` (mosh-sharp's: one commit on orch `c678da1c`) — 2026-12-22, 22:33

Scope: the order of 22:21, item 3 — are A1, A3, A4 taken. Three files, +73/−10: `design.md` (+38/−5), `tasks.md` (+33/−4), `docs/found-defects.md` (+2/−1: row 1305's cite, the
new row 1307). A review by reading; the cites checked at `c678da1c`; validate and the six guards on an export of the trial merge.

**Verdict: merge-ok 4117197f — A1, A3 and A4 are taken.** A2 was not this commit's: the owner answered «accept» at about 22:15 (`kkt-26.12.22`, line 25 — M6),
twenty minutes after it; the revision says it waits for his answer (0.6), and what his answer makes is the apply's first commit's (A5 below).

- **A1 — taken.** The walk's table was read again at orch `c678da1c`: 43 rows (the design says forty-four — B1). The thirteen callers of my A1 are rows, each with its
  Today and After: `create_generator_at` (`app.rs:6121-6128` → `refuse()` with the phrase, the class of row 1301); `decode_choice_changed` (`:6203-6234`,
  unchanged — and a new row for what it leaves, 1307); the thumbnail service's three openers (`thumbs.rs`, unchanged); `listen.rs:62` (unchanged); the public
  `factory::open_indexed` (`factory.rs:134-139` → `MediaError`); `copy.rs` — `copy`, with `open` and `original` beside it, and `check_camera`
  (`Mismatch::Unreadable` carries the variant); kt-cli `:1119-1121` and `:1244-1246` (the phrase), `:1680` (unchanged), the render's `open_all` closure
  `:2342-2346` (the phrase, one `eprintln!`), `:173` (unchanged in form — its line changes with `FfError`'s `Display`). The re-walk found eight more: the
  source's three constructors (`kt-media/src/ffmpeg.rs:221`, `:246`, `:291`), `util.rs:316` (a fold of an `FfError` at the source), the render dialog's `:1010`
  and `:1049`, kt-cli's `frame` command (`:2246-2256`), `decode_all`, `showcase.rs:55`, `gpushare.rs:44`, kt-engine's `swap` and the copies window's three sites.
  Every cite of the new rows checked here holds; two are a few lines wide (B2). The tasks carry them: 3.2 (`open_indexed`), 3.4 (the copies' trait,
  `create_generator_at`, the openers that drop by design), 4.7 (`util.rs:316`), 5.2 (the rest of kt-cli).
- **The cite corrected, and mine with it.** The swallowed burst is `kt-engine/src/worker.rs:707` (`Err(_) => {}`) at the base too; `:703` is the
  `OutOfRange` arm. Row 1305 says 707 now; my review's cite followed the row's.
- **Row 1307** — "a media whose file goes away after the project's opening is watched by nobody": five cells, OPEN — not ordered; from mosh-sharp's block; its
  cites hold (`app.rs:6176`, the watch's filter; `:6227`).
- **A3 — taken.** `design.md`: "four scenarios in three capabilities (`ui-reach`, `export`, `media-index`)"; tasks 7.2: "The four TEST lines".
- **A4 — taken.** Task 9.5: the shared title with `dot-memo-popups` — whichever change archives second re-syncs its delta with main and runs the guards on the
  re-synced tree before the archive's own.
- **The merge.** Into orch's tip `f87e59f5`: clean, tree `1aa9dfdb`. On a full export: validate 77 of 77 (55 active and 22 specs); six guards rc 0.

## Owed at the apply's first commit — by the owner's word

- **A5.** «Accept» (M6) makes three things the apply's first commit's, as the orchestrator wrote it into the registry: tasks 8.1 and 8.2 carry the sentence —
  a decoder that came with a new FFmpeg is seen after the program starts again, and the reopening of the project swaps the placeholders by itself; a row of
  found-defects opens for the reload of the libraries under a running process ("a change of its own, not ordered"); and the design's head and task 0.6 say
  the answer where they now say "waits for his answer".

## Words

- **B1.** "Forty-four rows" → forty-three (the design's intro to the walk; task 0.6).
- **B2.** `copy.rs:422-424` `original` — the function stands at `:425`; `kt-engine/src/copies.rs:345-378` `swap` — it begins at `:334`.

## Not verified — what a run would tell

- Everything of the product: the apply's, after its first commit takes A5.
