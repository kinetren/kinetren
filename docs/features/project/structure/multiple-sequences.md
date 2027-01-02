---
id: F-PRJ-001
title: Several sequences (timelines) in one project
status: candidate
priority: A
cost: XL
category: project/structure
editors: [premiere-26, resolve-21, fcp-12, vegas-pro-2026, after-effects-26, capcut-2026]
we_have: partial
crates: [kt-model, kt-otio, kt-app, kt-cli, kt-engine]
invariants: [3, 4, 7, 11]
ui_rules: [13, 17, 20, 22]
round: null
point: null
tests: []
depends_on: [F-TL-004, F-PRJ-006]
checked: 2026-11-20
---

# F-PRJ-001 — Several sequences (timelines) in one project

## Essence

One project file holds SEVERAL independent edits and one shared bin
of material. The full version and the trailer, episode 1 and episode 2, the "rough cut" and the "fine cut", the long video and its Short — these are different sequences over the same
sources. Switching between them is a gesture inside the program, not "opening
another file": the material, the bin layout and the path links are shared, while the clips,
tracks, markers and the cursor are each their own. The assembly of the final cut from
parts also comes from here: ready pieces lie as sequences, and the master is assembled from them.

Refreshed 2026-11-20 for the owner's channel (`docs/ktprompts/kkt-26.11.20-channel.txt`): every
video exists twice, "youtube's short reels and the extended version of the video", both narrated, both from ONE
project. The Short is not a reframing of the long cut (that is F-PRJ-006): it is a DIFFERENT, shorter
cut — chosen moments, its own order, its own voice sentences, maybe its own hook in the first seconds.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| Adobe Premiere | 26.x | Sequence | there is as many sequences in a project as you like; each is an OBJECT of the project panel next to the material, so it can be put in a bin, renamed and dragged into another sequence ("each Sequence comes in as a large single clip"). Open sequences are timeline tabs. Each has its own settings (raster, timebase). The project is open EXACTLY ONE at a time: "you can only have one Project file open at a time", and for large works Adobe split sequences into DIFFERENT files — Productions. **Auto Reframe Sequence** makes a NEW sequence in another aspect from an edited one: a copy, after which the two edits diverge |
| DaVinci Resolve | 21 (the device was checked against the 18 manual) | Timeline | a timeline is an element of the media pool: "Timelines can be organized like any other clip in the Media Pool"; it lies in a bin, is duplicated with the Duplicate Timeline command, there is a Smart Bin for timelines and a timeline ON/OFF switch. A timeline can have its own format settings. A **compound clip** is a piece of an edit kept as one clip; placed in two timelines, an edit inside it shows in both. One level higher is not a file but a DB ("Project Library") |
| Final Cut Pro | 12.3 | Project (inside an Event inside a Library) | for them the "project" IS a sequence: Library → Event → Project, as many projects as you like in an event. Versions are made by duplicating, and there are TWO duplications: the ordinary one and "as Snapshot", which embeds copies of compound/multicam parent clips. A vertical version is a duplicate whose format is changed, Smart Conform reframing the clips |
| VEGAS Pro | 2026.0 (help checked against the branch 22) | none | a project = ONE timeline (`.veg`). Something similar is done by nesting, but a nest is a separate file: "Nested timelines are technically just nested projects, but with a big improvement: To edit it, you don't have to open it in a separate instance of VEGAS Pro" |
| After Effects | 26.x | Composition | as many compositions in a project as you like, each with its own settings and tab; not an NLE [NOT VERIFIED against the primary source] |
| CapCut | 2026 line | "Long video to shorts" | uploads a long video and cuts several short videos out of it; the result is new clips, not a link to the long edit (the vendor's page, 2026-11-20) |
| Descript | not in `_editors.md` (read 2026-11-20) | Composition | a project holds several compositions over one script and media; "Duplicate to → New composition" on a selection and the "Create clips" tool make Shorts as NEW compositions — copies |

## The trick behind it

**1. A sequence is not a document but an ELEMENT OF THE BIN, and everything else follows from this.** The Resolve manual says it directly: "Timelines can be organized like
any other clip in the Media Pool". Since a timeline lies in the bin on a par with
files, it gets for free a name, a folder, search, duplication — and the ability to be dragged into another
sequence, that is, NESTING (F-TL-004) turns out not to be a separate feature, but
a side effect. The reverse side of the same design: a copy of a sequence
copies REFERENCES, not content, so "I made a copy before the edit" is
not a guarantee. FCP had to introduce a second command for this: "When you
duplicate a project as a snapshot, Final Cut Pro embeds copies of compound or
multicam “parent” clips in the duplicate, so any changes to other instances
of those clips do not affect the duplicate".

**2. Every "make a short from the long" is a COPY — and the only LINK any editor has is per piece.**
Premiere's Auto Reframe Sequence, FCP's duplicate with Smart Conform, Descript's "Duplicate to new
composition" and its "Create clips", CapCut's "Long video to shorts": all of them produce a second
edit whose events are copies. A fix made in the long edit afterwards (a typo in a title, a re-graded
shot, a re-synthesized sentence) is made twice. No editor offers "the Short follows the long" as a
whole, and for a good reason: the Short is a different order of different moments, so "follow" has no
meaning for its structure. What does follow is a PIECE kept as a nested object — a Resolve compound
clip, an FCP compound "parent" clip, a Premiere nested sequence: placed in both edits, it changes in
both. FCP's snapshot exists exactly because this per-piece link is real. So the link rule the market
converged on is "per piece, chosen by the person by what he nests", not a property of the version.

**3. A sequence's own settings are how different masters are released, and the silent surprise
of moving clips.** Resolve: "you have the option of creating separate timelines with individual
Format, Monitoring, Output Sizing, and Color Management settings for situations where you need to set
up multiple timelines to create multiple deliverables". The price: a clip's transform is stored as a
NUMBER in the coordinate system of ITS OWN sequence, so when copying between sequences with different
settings the number moves, but the meaning does not (Oliver Peters, below). Ours are canvas fractions
since R.62/R.64 (`EventGeometry`), so a copy keeps its relative placement.

**4. Both flagships ran into the PRICE of "many edits in one file".** Resolve added a timeline switch:
"Since having a large number of timelines within a single project file can affect performance, having
the ability to disable timelines lets you maintain these backup/alternate timelines without any
penalty". Adobe spread sequences across DIFFERENT files (Productions). For a channel that pairs every
video with ONE Short the multiplication is two, not fifty — but every full-document operation (undo
snapshot, autosave, validate) pays for both.

## Pros

- One bin: relinking a missing file or replacing a source fixes ALL edits at once.
- A version is a command inside the program, not `video_final_short2.kt` in a file manager.
- A shared piece (a reel placed in both) is fixed once and is right in both versions.
- Both versions rendered in one press: the channel's pair is one action, not two sessions.
- The cache, the index, the reel previews and (with `speech-voiceover`) a synthesized sentence are
  keyed by content, not by the edit, so warmth is shared between versions for free (invariant 4).

## Cons

- Every operation on the document pays for all versions: undo snapshot, autosave, validation.
- A copied piece does not follow: the person must know which pieces he made shared.
- The question "what belongs to a version" (markers, areas, region, raster, formats, viewport) has
  to be drawn once and explicitly, or each editor learns it in practice.
- Export and the command line stop being unambiguous: "render the project" must say WHICH version.
- Undo: one history across versions jumps to the version where the edit was made; separate histories
  cannot undo an operation that touched two versions in one step.

## What users say

> When I copy-and-paste clips between sequences, this type of sizing
> information is lost. Generally position information is retained, but the
> scale value is wrong.
> — Oliver Peters, Creative COW, 11.11.2017, https://creativecow.net/forums/thread/scaling-copy-bug/

> One of the limitations of Adobe Premiere is that you can only have one
> Project file open at a time.
> — Larry Jordan, 2015, https://larryjordan.com/articles/premiere-pro-cc-share-sequences-between-projects/

About a reframed copy that does not follow its source (author and date not visible from this
environment — the page did not open, the sentence is taken from the search index on 2026-11-20):

> When applying Auto Reframe to a Source Clip, the other Sequences which include instances of said
> clip do not automatically adjust to their respective size/dimensions.
> — Adobe Community, Premiere Pro bugs, https://community.adobe.com/t5/premiere-pro-bugs/auto-reframe-as-a-source-clip-effect-doesn-t-ripple-to-sequences-of-different-sizes/idi-p/13786968

What could not be found: a live complaint about Descript's or CapCut's short-from-long copies
diverging (their forums need an account; `feedback.descript.com` returned 404 on the bulk-export
request found by search, which asked to "Batch Export/Publish all compositions of a project"
instead of each one by hand — the same need as rendering both versions in one press).

## How it fits Kinotrain

CAPABILITY: openspec/specs/compositions/ — the reel model a version reuses (design: change
`edit-versions`, 2026-11-20).

### What exists today (read 2026-11-20)

- **The project is one edit.** `struct Project` (`src/libs/kt-model/src/project.rs`) holds the bin
  (`media`, `sequences`, `UiState` bin fields) and ONE edit (`clips`, `transitions`, `morphers`,
  `cameras`, `tracks`, `markers`, `areas`, `timeline_end`, `region`, `loop_enabled`).
- **Reels are most of a second timeline already.** `Sequence` (same file) is an edit inside the
  document with its own tracks, its own raster and fps (R.62); a reel is a bin card that can be
  created empty, entered (full entry plays the reel from its own zero) and edited; a reel placed in
  N places changes all of them (R.55 decision). What a reel lacks as a version: markers and areas
  (a morpher in reference mode is refused inside a reel, `MorphRefInsideSequence`), a render of its
  own (export takes `TimelineModel::document()`, the root), and the "Remove unused reels" item
  (`ops::remove_unused_sequences`) deletes any reel with zero placements — a version would be one.
- **The swap technique is the way in.** `Project::swap_reel` and `TimelineModel::set_editing`
  (`src/libs/kt-model/src/model.rs`) make an editing context by EXCHANGING contents, so sixty command
  handlers never learn about nesting; undo snapshots remember the context. A version switch is the
  same technique one level up.
- **Whole-document walks are explicit chains.** `max_clip_id`, `max_group_id`, `max_morph_id`,
  `max_camera_id`, `sequence_uses` chain the root and `sequences`; 67 `sequences.iter()` walks in
  non-test code across kt-model, kt-engine, kt-otio, kt-app, kt-cli. A third container must join one
  walker, or the R.50 defect (a fresh id colliding with an id inside a reel, the gesture silently not
  happening) returns.
- **The format question is settled by R.70.** The project file is our own `.kt`
  (`src/libs/kt-model/src/project_file.rs`, version by content, `version_for`); OTIO is a door. The
  2026-09 fork "SerializableCollection root vs t146" is gone: the `.kt` file can hold versions, and
  the `.otio` door writes one version per file — t146 (a collection root refused on read) stays.

### Invariants and UI rules

No. 3 — FX state keyed by `ClipId`: ids stay unique across the whole document, versions included.
No. 4 — warmth is shared, keyed by media; no per-version bookkeeping. No. 7 — the player and the
export get the version as the root of a document; one plan. No. 11 — the export must say WHAT is
exported. UI rules 13 (the switch on the occupied title row, beside the reel crumbs), 17 (the switch
and the render list reach the same version), 20 (a version is never created by itself), 22 (no new
window).

## Estimate

| What | Answer |
|---|---|
| Scope | XL — a format change by content, a new container across the whole-document walks, the render list, the switch |
| Where the main work is | kt-model (the version container, the swap, one walker, undo context), kt-app (switch, send to version, render list), kt-engine (none beyond taking a project), kt-otio (one version per file), kt-cli (`--version`) |
| Project format | yes: `versions` raises the `.kt` file by content; a project without versions is byte for byte as before |
| Depends on | F-TL-004 (reels are the shared pieces), F-PRJ-006 (formats render beside versions) |

## Verdict

Revised 2026-11-20: the verdict of 2026-09-07 ("not now — over R.4–R.37 not one request for a
second sequence") is overtaken by the owner's channel request: each video as a short reel and an
extended version from one project. Priority A for this product now. Take it as **edit versions in one
project**, shared material and shared pieces through reels, with the link rule "per piece"; the
design and the owner's questions are in `openspec/changes/edit-versions/`.

## Sources

- https://creativecow.net/forums/thread/scaling-copy-bug/ (accessed 2026-09-07)
- https://larryjordan.com/articles/premiere-pro-cc-share-sequences-between-projects/ (accessed 2026-09-07)
- https://support.apple.com/guide/final-cut-pro/duplicate-projects-and-clips-verfd45ffa45/mac (accessed 2026-09-07)
- https://help.magix-hub.com/video/vegas/22/en/content/topics/7-edit/nested%20timelines.htm (accessed 2026-09-07)
- DaVinci Resolve 18 Reference Manual, ch. 5 "Edit" (mirror https://ltbits.github.io/davinci-resolve-manuals/, accessed 2026-09-07)
- https://community.adobe.com/t5/premiere-pro-bugs/auto-reframe-as-a-source-clip-effect-doesn-t-ripple-to-sequences-of-different-sizes/idi-p/13786968 (search index, 2026-11-20; the page itself did not open)
- https://help.descript.com/working-in-projects/duplicate.md (accessed 2026-11-20)
- https://capcut.com/desktop/long-video-to-shorts (search index, 2026-11-20)
- Code: `src/libs/kt-model/src/{project.rs,model.rs,ops.rs,project_file.rs}`,
  `src/apps/kt-app/src/{toolbar.rs,render_dialog.rs,app.rs}`, `src/apps/kt-cli/src/main.rs`.

What could not be verified: Adobe help and community pages do not open from this environment
(proxy refusal); Resolve 21's timeline and compound-clip behaviour is taken from the 18 manual.
