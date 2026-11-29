# Design: edit-versions

> DESIGN ONLY, revision 1 (2026-11-20), base `6c90381d`. Q1 in `proposal.md`; the defaults follow the
> recommended option (a).

## Context

Read on `6c90381d`:

- **One edit per project.** `Project` (`src/libs/kt-model/src/project.rs:1357`) mixes the bin
  (`media`, `sequences`, the bin fields of `UiState`) with ONE edit (`clips`, `transitions`,
  `morphers`, `cameras`, `tracks`, `foreign`, `markers`, `areas`, `timeline_end`, `published` — empty at
  the real root) and its working state outside history (`region`, `loop_enabled`, `UiState.view_start /
  ticks_per_px / cursor / lane_heights`). The raster is `ProjectSettings.width/height`.
- **Reels** (`Sequence`, `project.rs:1079`): `clips`, `transitions`, `morphers`, `cameras`, `tracks`,
  `overlap_layers`, `published`, `raster`, `fps`. No markers, areas or length. A bin card (create empty,
  enter, rename, remove by address); `ops::remove_unused_sequences` removes every reel with
  `sequence_uses == 0`.
- **The swap technique.** `Project::swap_reel` (`project.rs:6968`) exchanges the root's content with a
  reel's; `TimelineModel::set_editing` (`model.rs:1376`) uses it, so commands edit "the reel you stand
  in" without knowing about nesting. `document()` swaps back for the file and the export;
  `reel_document()` gives the current reel as root for the player and offline counts; `doc()` lends it
  (ui-frame-cost). Undo `Snapshot { project, scope, bands }` (`model.rs:1115`): every step remembers
  its context.
- **Three kinds of project** (`src/apps/kt-app/CLAUDE.md`): working view `project()`, document
  `document()`, current reel as root `reel_document()`; `KtApp::player_project()` is the ONE decision of
  what plays (guards t456b, t554).
- **Whole-document walks** are explicit chains of the root and `sequences`: `max_clip_id`,
  `max_group_id`, `max_morph_id`, `max_camera_id`, `sequence_uses` (`project.rs:7969…`); 67
  `sequences.iter()` walks in non-test code (kt-model, kt-engine video/prewarm/player, kt-otio convert,
  kt-app app/bin_panel/pubparam/telemetry/reel_preview, kt-cli framecost).
- **Project file** (`src/libs/kt-model/src/project_file.rs`): own `.kt`, line-by-line JSON, version by
  content (`version_for`, highest today `PROJECT_FILE_VERSION_TEXT_SOURCE = 7`; parallel designs take
  "the next free" at merge), newer refused (`TooNew`), no partial read. Old forms go through the import
  door (`kt-otio legacy_import.rs`), never the reader (R.67).
- **OTIO door** (`kt_otio::save_project`): one `Timeline` per file; the reader refuses a
  `SerializableCollection` root (t146).
- **Render** (`src/apps/kt-app/src/render_dialog.rs`): takes `model.document()`; name
  `render_file_name` (t201); "Render" pressed inside a composition says the whole project is exported.
- **Parallel designs** (re-read 2026-11-29): `frame-format-variants` (formats of ONE cut, render all formats; the owner's A17:
  "Каждое по своей геометрии" — each event by its own geometry, platform safe areas; implementation-ready after
  `shared-events`): a version is a different CUT, a format a different FRAMING of a cut, so a version has its own formats;
  `shared-events` (in-memory sharing of events) is what makes a duplicated version cheap; `presets-everywhere` D6 (shared
  chains) is the same "shared piece" idea for chains, and a chain shared by both versions follows in both;
  `speech-voiceover` (scripts at the root, D11: both cuts name one script's sentences),
  `chapters-from-markers` (chapters of the cut rendered; "Shorts carry no chapters").

## Goals / Non-Goals

**Goals:** two (or more) cuts in one project; shared material and shared pieces; one rule for what
follows; one undo history; both rendered in one press; nothing at rest.

**Non-Goals:** a version that follows another automatically (Q1 b, rejected below); per-version fps
(one project time grid; a composition may keep its own fps as today); merging versions; a version
placed as an instance inside another (a composition does that); several versions open side by side.

## D1. The container: `EditVersion`, swapped in like a reel

```text
Project.versions: Vec<EditVersion>          // empty = not written; the main version is the root
Project.version_name: Option<String>        // the root's own name; None = "Main" (i18n)
EditVersion { id: VersionId(u32), name: String,
              clips, transitions, morphers, cameras, tracks, foreign, overlap_layers,
              markers, areas, timeline_end,               // the edit
              raster: Option<(u32, u32)>,                 // None = the project's
              formats: Vec<FrameFormat>,                  // frame-format-variants, when built
              limit: Option<Tick>,                        // D9
              region, loop_enabled, view: Option<ViewState> }  // outside history, like the root's
```

`Project::swap_version(id)` exchanges the root's edit fields, `version_name`, the raster
(`settings.width/height` ↔ `raster`, `None` meaning "same as the project's main raster") and the
working state with the version's — the same technique as `swap_reel`, one level up. Standing in a
version is `TimelineModel.version: Option<VersionId>` beside `editing`; `set_version` swaps the canon,
clears bands and the gesture, rebuilds the bench, empties `doc`. Entering a reel inside a version swaps
the reel INSIDE the swapped root; `document()` unswaps the reel first, then the version, so the FILE
always holds the main version at the root and the others in `versions`.

Why a new container and not a reel marked "version" (rejected below): a version needs markers, areas,
length and working state that a reel deliberately lacks (a morpher in reference mode is refused inside
a reel), and "Remove unused reels" would delete it.

The last version stood in is kept in `UiState.version` (convenience, rule "content ≠ convenience":
`dirty_ui`), so the file reopens where the person left.

## D2. What belongs to whom

| Field | Owner | Note |
|---|---|---|
| `media`, `sequences`, generators, scripts (`speech-voiceover`), bin layout/groups | document | shared material and shared pieces |
| `settings` except width/height (fps, sample rate, pitch engine, conform rule, default shape) | document | one time grid; one conform RULE, applied to each version's raster |
| `overlap_layers`, `trim_stretches_auto` | `overlap_layers` per edit (it is per reel already); `trim_stretches_auto` document | the owner's "project option" stays a project option |
| `clips` … `timeline_end`, `markers`, `areas` | version | markers and areas keep their one namespace PER version (`validate`) |
| raster, formats | version | the Short is 1080×1920 by its own raster; formats are framings of THAT cut |
| `region`, `loop_enabled`, viewport, lane heights | version, outside history | swapped, as the root's are carried across reel entry |
| `published` | none for a version (always empty, validated) | a version is nobody's instance |

The guard of the reel ("a reel does not lag behind the root in content fields", t426: exhaustive
destructuring) gains `EditVersion` as a third structure (t4372): a new root field does not compile until
it is decided for the reel AND the version.

## D3. One walker over every edit container

`Project::containers() -> impl Iterator<Item = EditRef<'_>>` yields the root, every version and every
reel (`EditRef { clips, transitions, morphers, cameras, … }`). `max_clip_id`, `max_group_id`,
`max_morph_id`, `max_camera_id`, `max_transition_id`, `sequence_uses`, the media-in-use guard of
`RemoveMedia`, the id-uniqueness pass of `validate` and `sync_speech_events` (`speech-voiceover`) go
through it. A scanning guard (t4371) forbids `sequences.iter().flat_map(|s| s.clips` style walks outside
it in kt-model. The swap keeps the UNION unchanged (as `swap_reel` does), so any kind of project answers
these questions the same.

## D4. What plays, what renders, what is written

| Kind | At the root of a version V | Inside a reel R in V |
|---|---|---|
| working view `project()` | V (bench) | R (bench) |
| document `document()` | main at root, V in `versions` | the same |
| version as root `version_document(V)` | V at root, `versions` emptied | the same |
| current reel as root `reel_document()` | = version as root | R at root of V's document |

`version_as_root(id)` swaps the version in and EMPTIES `versions`: the engine, the player, the export,
kt-cli and every offline count never see other versions (nothing to skip, nothing to pay). The player
plays `player_project()` = `reel_document()` (which now starts from the current version); export of
version V takes `version_document(V)`. Shared reels stay in `sequences`, so a shared piece renders with
the same keys in both versions — its previews, kept composites and kept mix are reused (invariant 4).

## D5. The link rule — per piece (Q1 a)

- An event, transition, morpher layer or camera on a version's timeline belongs to that version. A
  copy is a copy (fresh ids over the whole document, D3).
- A composition placed in two versions is one reel: an edit inside shows in both (R.55 decision "an
  edit edits ALL places"; the ×N badge counts instances across all versions, so the person sees "×2"
  on the instance and the existing verb "to the next place" can cycle into the other version, switching
  to it).
- A voice sentence (`speech-voiceover`): scripts are document data, so two voice events naming one
  sentence say it in both versions; a re-spoken sentence updates every event naming it in every version
  in the same step; each version's ripple of the voice track (speech D7) runs on its own voice track;
  "Make this sentence its own" separates it (speech D11).
- "Unlink this copy" (reels) and "Make this sentence its own" (speech) are the two ways to break a link;
  no third mechanism.

## D6. Send to version

Right click on a selection (or the region) → "Send to version ▸ Short / New version…" and "Send to
version as shared piece ▸ …". The selection travels by the ONE rule (`copy_clips` → `block_extras`:
transitions, morpher layers, areas, markers, cameras). Placement in the target: at the target's
playhead, on the same rows by rank (`shifted_to_row`), the needed tracks created explicitly
(`lanes_needed`). "As shared piece" = the existing Collapse (law E: the source version renders byte for
byte the same) + an instance in the target. Both are ONE history step through a model door
`TimelineModel::apply_across(&[(Option<VersionId>, Vec<Command>)])`: each batch simulated on its
version, the document validated once, one snapshot whose context is the TARGET version (undo shows
where the result landed). After the send the program stays where it is; the hint (rule 10) says
"Sent to Short — click the crumb to open it".

## D7. One history

`Snapshot` gains `version`. Undo/redo restore the context (version, then reel scope, then bands) and so
switch to the version where the edit was made — the reel rule applied one level up. Switching versions
is not a step (as entering a reel is not). `MAX_UNDO = 80` snapshots hold the whole document; a Short
adds its own size to each — the same order as one more reel.

## D8. The interface (UI rules 13, 17, 20, 22)

- **The crumb.** With two or more versions the title row reads "Project › Short › Reel": the version
  crumb sits between the project name and the reel crumbs (`toolbar.rs`, the row that already carries
  them — rule 13, no strip). One version: nothing is drawn. A click on the version crumb opens its menu:
  the versions (a check on the current), "New empty version", "Duplicate this version", "Rename…",
  "Delete this version" (refused for the last one; undoable, no question), "Length limit ▸". The timeline
  background keeps its reel tint only for reels; a version is not a nesting level.
- **First entry.** Edit → "New version from this edit" (duplicate) and "New empty version"; the
  selection's "Send to version ▸ New version…" (D6). The created version opens; the crumb appears.
- **Paired paths** (rule 17): the crumb menu, the Edit menu and Send-to name the same commands; the
  render list (D10) names the same versions in the same order.
- **Project settings while in a version**: the frame size field edits the VERSION's raster (labelled
  "Frame size of Short"); fps and sound stay the project's and say so.
- No new window (rule 22): crumb menu, Edit menu, timeline context menu, render window section.

## D9. The length limit

`EditVersion.limit` (and the root's `Project.limit` for the main) — set from the crumb menu with
presets named for platforms (the preset list in the i18n catalogue, filled from the platforms' published
limits at implementation) or typed. The ruler draws a red tick at the limit on the time-caption row
(rule 13); the render list shows a version longer than its limit in the error style (rule 16) with the
excess; nothing is cut or refused (rule 20).

## D10. Render

The render window gains a section "What to render" (a section of the existing window, rule 22): one row
per version × frame format (`frame-format-variants`; without it, per version), the current one checked.
One press queues the checked rows through the existing render job, one after another, settings shared,
raster and length per row; the region applies only to the current version's row (other rows render
whole) and the section says so. File name: `render_file_name` gains the version segment for a
non-main version — `kt-<project>-<version>-<region>-<len>s.<ext>`; the main version's name is unchanged
(t201 holds). The overwrite question (t958) is asked per existing file before the queue starts. Chapters
(`chapters-from-markers`) come from the markers of the rendered version. "Render" pressed inside a
composition names the VERSION being rendered.

kt-cli: `--version NAME|all` on `export`, `frame` (change `save-frame`), `probe`, `preview`,
`pause-scan`, `export-otio`; default main; an unknown name exits 2 listing the versions; `all` writes
`<stem>-<version>.<ext>` per version.

## D11. Format and the import door

`.kt`: `versions`, `version_name`, `limit` and `UiState.version` are written only when present (one
event per line, the R.70 rule); `version_for` gains `has_versions()` → the next free version by content.
A project without versions writes byte for byte as before. An older build refuses a file with versions
naming the version (`TooNew`) — no partial read, so no build ever saves a project with its Short dropped.
No old file holds versions, so the import door (`legacy_import.rs`) gains no fix.

## D12. OTIO

The `.otio` door writes ONE version as its `Timeline`: File → Export → OTIO exports the version the
person stands in; "All versions" writes `<name>-<version>.otio` per version. Shared reels are written
inline in each file as today. Versions are NOT carried in `metadata["kt"]` (the project lives in `.kt`;
OTIO is a door). The reader keeps refusing a collection root (t146 unchanged). Planned row for "What
OTIO export loses" (`docs/ktprompts/v26.10-index.md`):

| planned: edit-versions (design 2026-11-20) | Several edit versions of one project (main, Short…) sharing media, compositions and voice scripts; per-version markers, raster, formats and length limit | One `.otio` per version: the export writes the chosen version as the Timeline ("all versions" writes one file each); the other versions are not written and not in `metadata["kt"]`; a composition shared by versions is expanded in each file |

## D13. Class walk — "a question asked of ONE edit while the document holds several"

The mechanism: code that reads the root's events as if they were all the events of the document, or
that hands the document outward as if its root were the only cut. Every place checked:

| Place | Today | With versions |
|---|---|---|
| fresh ids `max_*_id`, `next_clip_id` (`app.rs:6655`) | root + reels | `containers()` (D3), t4371 |
| `sequence_uses`, ×N badge, "to the next place" | root + reels | + versions; a reel used only by the Short is used |
| "Remove unused reels" (`ops::remove_unused_sequences`, Edit menu) | uses = 0 → removed | counts versions (t4371) |
| `RemoveMedia` guard, bin "unused" marks, missing-source list before render | root + reels | all containers; the render's list names the rendered version's |
| `validate` id uniqueness, link groups, transition ends, morpher targets | per container | links never cross a version boundary (like a reel's) |
| `reconcile_published`, `reconcile_transitions` | the batch's root | the version stood in; `apply_across` reconciles each touched version |
| `sync_speech_events` (`speech-voiceover`) | root + reels | every container (D5) |
| player (`player_project`, t554) | document or reel | version as root (D4), t4381 |
| export, render dialog (`render_dialog.rs` `document()` ×2) | document | `version_document(V)` per row |
| autosave / recovery (`write_project_guarded`) | document | document (all versions), unchanged path |
| project lock, dirty marks | document | unchanged; a switch is `dirty_ui` |
| welcome window poster (`render_poster` job) | document root | the main version (stable cover of the file) |
| reel previews / strips | reels visible on the timeline | same keys in both versions; only the shown version orders |
| loudness, ducking, sync analysis (`reel_document()`) | current reel as root | current version as root |
| Find (Ctrl+F), marker list, region/loop | root | the current version's |
| scopes, picture check (designed changes) | presented composite | the shown version |
| telemetry project stats (`telemetry.rs`) | root + reels | + versions count |
| kt-cli `probe`/`preview`/`pause-scan`/`framecost` | document root | `--version`, default main |
| OTIO export (`kt_otio::save_project`) | document | the chosen version (D12) |
| paste of a foreign project as composition (t574) | one root | its main version only; its other versions are named in the report as left behind |
| clipboard `ClipBlock` across versions | n/a | a paste in another version is a copy (D5); ids fresh |

## D14. Callers walk

- `Project` field readers that assume the root is the only edit: the 67 `sequences.iter()` walks (D13
  rows) — kt-model `project.rs`, `model.rs`, `ops.rs`; kt-engine `video.rs`, `prewarm.rs`, `player.rs`
  (they receive `version_as_root`, so they keep seeing one root and need no edit); kt-otio
  `convert.rs` (receives one version); kt-app `app.rs`, `bin_panel.rs`, `pubparam.rs`, `telemetry.rs`,
  `reel_preview.rs`; kt-cli `framecost.rs`, `main.rs` (reel listing in `probe`).
- `model.document()` (16 call sites in kt-app: `app.rs` ×11, `render_dialog.rs` ×2,
  `settings_window.rs` ×2, `timeline.rs` ×1), `doc()` ×18, `doc_arc()` ×10, `reel_document()` ×2: each is
  classified as "the file" (stays `document()`), "what is shown" (becomes the current version) or "the
  render of a row" (`version_document`); the scanning guard t456b is extended with the new kind.
- `SetSettings` (13 sites): the width/height while in a version write the version's raster (D8).
- `render_file_name` / `default_render_name` (t201): version segment for non-main only.

## D15. Idle

A version not shown has no player, no prefetch, no reel-preview orders, no build. A switch is one
build want (audio and video both rebuilt — a different edit) and one composite of the shown moment. The
crumb is text on an existing row; its menu builds only when open. Autosave writes the whole document as
today (a Short is a fraction of the long). The idle live scene adds a project with two versions and a
shared reel: pause, mouse over the crumb, a switch and back — no work counter beyond the switch's build.

## What's new (planned line)

"A project can hold several versions of the video — say the full one and a Short. Switch between them
above the timeline, send moments from one to the other, keep pieces shared so a fix lands in both, and
render all versions in one press."

## Rejected

- **The Short follows the long automatically** (Q1 b): a window into another cut's time slides with any
  insert before it; gluing it to events breaks on a cut; the Short loses its own order and timing.
- **Two project files** (Q1 c): a paste is a copy (t574) — every fix twice, two scripts of the voice.
- **A version as a reel with a flag**: a reel has no markers/areas/length by design (a morpher in
  reference mode is refused inside), "Remove unused reels" would delete it, and the asymmetry "the main
  can do what the Short cannot" would be visible to the person.
- **Separate undo histories per version**: a send-to-version or a re-spoken shared sentence touches two
  versions and must undo in one step.
- **Timeline tabs** (Premiere): a permanent strip for what most projects have once (rule 13); the crumb
  row already exists.
- **Versions inside the `.otio`** (`metadata["kt"]` or a `SerializableCollection` root): the project lives
  in `.kt`; the door stays one timeline per file, t146 stays.
