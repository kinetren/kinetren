# Proposal: multicam-convenience

> DESIGN ONLY (propose draft, 2026-12-26; rebased onto master `5922b8dcc` the same day — the line
> citations are exact at this base). The owner's request M1 (`docs/ktprompts/kkt-26.11.01.txt:55`;
> registry row M1 of `kkt-26.11.01-index.md`, verbatim, `docs/user-feedback.md`): "A convenient multicam, i.e. such that one does not have to suffer when mixing
> cameras; by code we have everything - the same morpher - calmly swaps sources back and forth. But that does not mean that I
> ask to do it through the morpher's ui "dumbly", it must be made convenient and features must not be thrown just anywhere as this
> is what the agents usually do - I forbid it." Nothing built here.
>
> It supersedes the change `multicam` (revision 2, 2026-11-25, base `fc60a5d9`; none of its tasks applied).
> The owner's answers that change carried stand whole and are kept (A18 of `kkt-26.11.20`): Q28 —
> "A composition of angles" (a composition of angles; the angle a value of the instance, not a morpher patch,
> not Vegas takes), Q29/Q30 — "item 1 and make the option of the sound following the angle" (one sound through every cut, the
> per-instance option), Q3 (a) — the grid beside the program picture, each cell through its angle's own
> effects. The documents are proposed anew on this tree: the ground the old ones cite has moved
> (shared-events landed; the live pass's one-undo-step is in the model as `amend_batch`; render-ahead
> reshaped the compose thread; the preview's corner row took its shape), and the states' places were never
> designed against C33. Tests: the planned block t5110–t5120 and the live `multicam` t5126 (renumbered at
> the apply on a collision, as the registry says).

## Why

The flow is: N camera files of one shot land on the timeline, each started at its own zero; the person
brings them together, looks at all of them at once, cuts among them while the shot plays, and the cuts
land as edits on the timeline target he keeps. Today every step of this costs more than it should:

- **Bringing them together is pairs.** "Sync by sound" (the Edit menu and the event menu,
  `src/apps/kt-app/src/toolbar.rs:609`, `timeline.rs:7520`) takes exactly TWO clips
  (`src/apps/kt-app/src/app.rs:4460` refuses anything else with "need two"); three cameras are two rounds
  of select-two-sync, five are four, and the aligned clips stay loose on the tracks — the shot is still
  his to assemble by hand. "By timecode" does not exist: no source timecode is read anywhere (no
  `AVDictionary` read in kt-ffmpeg beyond the muxer's, verified at this tip), so a shoot recorded with
  timecode cannot be brought together by it at all.
- **Cutting among the cameras has ground but no place.** The model swaps a clip's source under a block —
  the morpher's replacement (`MorphPatch::apply_to`, `src/libs/kt-model/src/project.rs:2003`,
  `replaces_source` `:1810`) — but its surface is the morpher window, one patch, aimed per block. There is
  no place where the person sees ALL cameras at once and picks one while the scene plays. So the real flow
  is: play, watch one camera, stop, split by hand, swap the media by hand, play again to check. That is
  the suffering M1 names — and he already said what the cure must not become: not the morpher's UI "in
  dumbly", not features "just anywhere".
- **What "convenient" means here is already written.** The creation is one item where selections are
  grouped, one body for both entries (rule 17); the switching stands on the picture he judges — the
  preview's corner row, where the zoom menu and the geometry toggle already live (`app.rs:860`,
  `geomctl.rs:161`), not a new strip, not a new panel (rule 22, M1); the keys are the bare digits, bound
  nowhere in any style of `controls.rs` (the one collision and its decision — the design's D3); the states stand where he looks and for as long as they stand, nothing
  cause-named flashes (C33); the hidden angles cost nothing and the program picture never waits for a cell
  (invariants 4, ui-never-waits); the live pass is one undo step, as any gesture (`kkt-26.11.29` F6).

## What Changes

- **Select the camera clips → "Create multicam…"** (the selection's right-click menu and the Edit menu,
  one body) → a small window with the method — **by sound preselected** (the useful default, rule 4), by
  timecode, by start → one composition of angles with one linked instance over the union replaces the
  selection, in one undo step. The window shows each camera's match as it goes: a row with its percentage
  (and, when the play holds the job, why — rule 35); a camera whose sound is not found is a row with three
  buttons: leave at its place, place by hand later, cancel. A file without picture is a recorder: a plain
  sound track, and the default sound of the instance.
- **The instance plays one angle and one chosen sound.** The angle and the sound are two handles of the
  composition, set per piece like any composition parameter; the hidden angles cause no decode, no
  coverage, no copies.
- **An "Angles" button joins the preview's corner** while the playhead stands on a multicam instance (and
  stays while the grid is open, so it can always be closed). Pressed, the preview splits: the program
  picture and the angles' grid beside it — each cell composed through its angle's own effects, its number
  and name under it, the active one stroked; the split drags and is remembered.
- **A click on a cell, or a bare digit 1–9, cuts at the shown moment and switches** the piece to that
  camera; **Shift+digit switches without a cut** (bare digits only — over a multicam instance the gate's
  precedence gives Shift+digit the switch, and the After Effects style's Shift+8 Marker keeps its binding
  everywhere else); cameras past nine are click-only; a click or digit on the angle the piece already
  shows does nothing.
  It works while playing; one pass from Play to Stop is ONE undo step; the sound does not hear the cuts.
- **"Audio follows the angle"** — the per-instance option in its right-click menu (his "make the option of the sound
  following the angle"); **"Expand multicam"** turns pieces into ordinary events.
- **Not here:** the morpher's UI, takes on events, raw cells (he forbade the first; his Q3 answer refused
  the last two); a new window beyond the create one, a new panel or strip (rule 22, M1); anything that
  opens or closes by itself (rule 20); a question about a state's words or looks (C33 — designed in the
  change's design, shown by the live scenario's screenshots at the apply).

## Capabilities

### New Capabilities

(none)

### Modified Capabilities

- `compositions`: the multicam composition (angles = tracks, the reserved handles), the instance's angle
  and sound, switching by split + angle, the sound that crosses a cut byte-equal, expand.
- `media-index`: the angle cells as a decode consumer at their own size and the lowest priority, below
  the program frame and the near prefetch.
- `project-format`: multicam raises the file by content; the OTIO door writes the active angle per piece.
- `ui-reach`: create, the corner button and the grid, the digits with their gates, the audio mode, expand;
  the states' places per C33.

## Impact

- **kt-model**: `Sequence.multicam`, the reserved `ANGLE`/`SOUND` handles, `ParamOwner::Angle` applied
  before morphers in `apply_overrides` (`src/libs/kt-model/src/published.rs:99`), `ops::{create_multicam,
  cut_switch}`, `Command::SetAngle`, validation; the resolution stays in the single output point
  (`Project::resolve_reel`, `src/libs/kt-model/src/project.rs:8040`; `effective_clips` `:7814`); the next
  file version by content. The live pass's one
  undo step is `TimelineModel::amend_batch` (`src/libs/kt-model/src/model.rs:1868`) — already in the tree.
- **kt-ffmpeg, kt-media**: the source timecode read (`Source::timecode`, `MediaInfo.start_tc`), drop-frame
  understood; the sound matching is `kt_media::sync::offset_from_pyramids`
  (`src/libs/kt-media/src/sync.rs:142`) at the granularity `SYNC_GRANULARITY_TICKS` (`sync.rs:29`).
- **kt-engine**: the instance's content hash carries the choice (`instance_content`,
  `src/libs/kt-engine/src/video.rs:515`); a cut hands the nest stream on (`NestStream`,
  `src/libs/kt-engine/src/fxstore.rs:139`; `hand_on` `:376`; `split_predecessors`,
  `src/libs/kt-engine/src/audio.rs:178`). No multicam path in the engine: the viewer's cells are ordinary
  reel renders with per-angle override-sets, composed app-side (the next bullet).
- **kt-app**: the create window (a `WINDOWS` registry row with its reason); the corner button beside the
  geometry toggle (`src/apps/kt-app/src/geomctl.rs:161`'s pattern); the grid's textures through the
  display's registration path (`src/apps/kt-app/src/preview_display.rs`); the angles' orchestrator — the
  app enumerates the composition's angles, hands an override-set each, and composes them at ⅛ of the
  raster on `sibling_exec`/`side_engine` (`src/libs/kt-gpu/src/engine.rs:2255`) on a `Near`-class lane
  (`src/libs/kt-time/src/sched.rs:46-52`) with `Priority::Thumbnail` decodes
  (`src/libs/kt-engine/src/lib.rs:97`) and `Tenant::AngleCells` — the ledger's next number, 11
  (`src/libs/kt-time/src/mem.rs:26`), the reel-strip and effect-cell precedent
  (`src/apps/kt-app/src/reel_preview.rs:780`, `fx_thumbs.rs:681`); the digits through
  `Controls::pressed` (`src/apps/kt-app/src/controls.rs`); the instance menu; the five catalogs (en, ru,
  es, ar, zh-Hans); the shortcuts' row (`docs/guide/shortcuts.md`) in the same commit.
- **OTIO**: the planned row in "What OTIO export loses" (`docs/ktprompts/v26.10-index.md`).
- What's new (kt26.12): one line — the multicam.

## Questions to the owner

None. His decisions stand (A18: the composition of angles; one sound by default with the per-instance
option; the grid beside the picture with each angle's own effects); everything else is rules he already
wrote — C33's states, rule 22's places, rule 4's default, rule 20's nothing-switches-itself. The words
are designed here and shown by the live scenario's screenshots — never asked.
