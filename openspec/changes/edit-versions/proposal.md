# Proposal: edit-versions

> DESIGN ONLY (spec session, 2026-11-20). Code starts on the owner's word after his answers to the
> questions at the end. Tests reserved: t4370–t4389.

## Why

The owner's channel (`docs/ktprompts/kkt-26.11.20-channel.txt`, `docs/user-feedback.md` 2026-11-20):

- 2026-10-31: "Суть в том что эти самые ролики сделаны в этом же редакторе..." — every video of the
  channel is made entirely inside Kinetren; a missing production tool is a feature of the program.
- 2026-11-20: "по поводу ролики без озвучки - ну я если что хотел бы их же но еще и с озвучкой. типо
  короткие рилсы ютуба и расширенная версия ролика" — every video exists twice, both narrated: a short
  reel (9:16, under a minute) and an extended version (16:9, minutes).

Taken as: both come out of ONE project, so the pair is not double work. Today a project holds one edit
(`Project` in `src/libs/kt-model/src/project.rs`; note F-PRJ-001, `we_have: partial`). Compositions
(reels) exist and are most of a second timeline — a bin card with its own tracks, raster and fps that
can be created empty and entered — but a reel cannot be rendered on its own, has no markers, and
"Remove unused reels" deletes it when nothing places it. Frame formats (`frame-format-variants`,
designed) give a 9:16 FRAMING of the same cut; a Short is a DIFFERENT cut: chosen moments, its own
order, its own voice sentences, its own hook.

## What Changes

- **Edit versions of a project.** A project holds a main version and further versions ("Short", …),
  each a full edit: its own tracks, events, transitions, morpher layers, cameras, markers, areas,
  length, region, viewport, frame size and frame formats. The bin is shared: media, generators,
  compositions, scripts of the voice (`speech-voiceover`).
- **The link rule — per piece** (Q1): what is placed directly on a version's timeline belongs to that
  version; a composition placed in two versions is one piece, and an edit inside it shows in both
  (the existing reel rule, R.55: "an edit edits ALL places"). A voice sentence named by both versions is
  one sentence: re-worded, it is re-spoken once and heard in both (`speech-voiceover` D11).
- **Send to version**: a selection (or the region) is copied into another version — as its own copy,
  or "as a shared piece" (collapsed into a composition placed in both, one step; the version it came
  from renders the same before and after).
- **The switch**: the current version's name stands as a crumb right of the project name on the title
  row, where the composition path already lives; clicking it lists the versions and their verbs
  (new, duplicate, rename, delete, length limit). Standing in a version, the whole program — preview,
  timeline, windows, analysis — is that version, as it is a composition today.
- **One history**: an undo step remembers its version; Ctrl+Z returns to the version where the edit
  was made, as it returns into a composition today.
- **Render both in one press**: the render window lists the versions (× their frame formats when
  `frame-format-variants` is built), checked rows render one after another with shared settings, each
  at its own frame size and length; file names carry the version. Chapters come from the markers of the
  version rendered (`chapters-from-markers`), so a Short writes none.
- **A length limit** per version (e.g. a Shorts limit): a mark on the ruler and a warning in the render
  list, never a cut.
- **kt-cli**: `--version NAME|all` on `export`, `frame`, `probe`, `preview`, `pause-scan`, `export-otio`.

## Capabilities

### New Capabilities

- `edit-versions`: the version container, the swap, the link rule, send to version, undo context, the
  length limit.

### Modified Capabilities

- `compositions`: one walker over every edit container; a composition placed only in a version is used.
- `project-format`: versions raise the `.kt` file by content; the OTIO door writes one version per file.
- `export`: the render list of versions, names, `--version`.
- `ui-reach`: the version crumb and its menu, send to version, the render list.

## Impact

- kt-model: `Project.versions: Vec<EditVersion>`, `VersionId`, `Project::swap_version`,
  `Project::version_as_root`, `Project::containers()` (the one walker), `TimelineModel::set_version`,
  `Snapshot.version`, commands `AddVersion`, `DuplicateVersion`, `RenameVersion`, `RemoveVersion`,
  `SetVersionLimit`, `SendToVersion`; `validate`; `version_for` by content.
- kt-engine: nothing new — it receives a project whose root is the version (`version_as_root`).
- kt-app: the crumb and menu (`toolbar.rs`), `player_project()` decides the version, render list
  (`render_dialog.rs`), file names, send-to-version menus, i18n ×5.
- kt-otio: the export writes the chosen version; "all versions" writes one file per version.
- kt-cli: `--version`.
- Format: the next free `.kt` version by content (`has_versions()`); a project without versions is byte
  for byte as before. A row in "What OTIO export loses".
- Idle: a version not shown costs nothing; a switch is one build; at rest nothing runs.
- Feature note: F-PRJ-001 refreshed (2026-11-20).

## Questions to the owner

(Q88 of `docs/owner-checks.md`; re-read 2026-11-29.)

**Q1. When you fix something in the extended version, what happens in the Short?** Your words: "хотел бы
их же но еще и с озвучкой. типо короткие рилсы ютуба и расширенная версия ролика", and the channel is
made entirely in Kinetren. Today a project has one timeline; a second cut means a second file, and
pasting one project into another makes a COPY (nothing you fix later reaches the copy). Every editor we
looked at (Premiere's Auto Reframe, Final Cut's duplicate, Descript's and CapCut's "make clips") also
makes the short as a copy.
- (a) **Two versions in one project; a piece you share follows, a piece you copy does not**
  (*recommended*). Above the timeline you see "Project › Extended"; a click switches to "Short". You
  select moments in the extended version and "Send to Short": as a copy (the Short's own, change it
  freely there) or as a shared piece (it becomes a composition that stands in both — fix a title or a
  colour inside it once, both videos change). The voice: a sentence both versions say is one sentence —
  re-word it once, both re-speak it; "Make this sentence its own" separates it. Rendering checks both
  rows and makes both files in one press. Cost: the project file gets a new version number (only files
  that have a second version; older builds refuse such a file and say why). Lost: a fix to a COPIED
  piece of the extended version does not reach the Short — you either repeat it or made that piece
  shared; a shared piece is edited as a composition (in place on the timeline, or by entering it).
- (b) **The Short follows the extended version automatically.** The Short is a list of moments of the
  extended version; whatever you change inside those moments shows in the Short. What you see: if you
  insert or trim something BEFORE a moment, the moment's window slides — the Short shows a neighbouring
  shot, or its own voice falls out of sync with the picture; keeping the moments glued to events breaks
  when an event is cut or deleted. Cost: a new kind of object that points into the time of another cut,
  plus the same file version change. Lost: the Short cannot reorder or retime a moment without leaving
  the link.
- (c) **Two project files**; the Short's project pastes the extended one as a composition. Nothing new
  to build except rendering a pair. What you see: every fix in the extended version is made again in
  the Short's file (the paste is a copy today), and the voice sentences are two separate scripts.
