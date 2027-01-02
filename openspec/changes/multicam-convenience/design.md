# Design: multicam-convenience

> DESIGN ONLY, revision 2 (2026-12-26), base orch `5922b8dcc` (rebased from `7f179cd8` at the review —
> the line citations are exact at this base, the reading tip). Supersedes `multicam` (revision 2,
> 2026-11-25, unapplied); its owner decisions (A18 of `kkt-26.11.20`) stand; the request is M1
> (`kkt-26.11.01.txt:55`). Documents only: nothing
> built. The code read at this base is named where each decision leans on it.

## D0. The flow, and what moved since revision 2 of `multicam`

The flow the change serves, in the person's steps: bring N camera files of one shot together; see every
camera at once; cut among them while the shot plays; the cuts land as edits on the timeline target; keep
them as ordinary edits afterwards.

What the old documents planned that the tree has since settled — named as ground, not proposed as work:

1. **The events are `Events<ClipEvent>`** (shared-events landed 2026-11-25): the old D0.6 note is moot.
2. **The live pass's one undo step is `TimelineModel::amend_batch`** (`src/libs/kt-model/src/model.rs:1868`,
   wired for the ripple at `src/apps/kt-app/src/app.rs:5690`): the batches of one Play…Stop amend one
   step. The old design waited for "whichever lands first"; it landed.
3. **Render-ahead**: the compose thread presents while playing and a paused frame keeps its composite;
   the cells' budget (D4) leans on that shape.
4. **The preview's corner row took its shape**: the zoom menu's button (`src/apps/kt-app/src/app.rs:860`)
   and the geometry toggle (`src/apps/kt-app/src/geomctl.rs:161`) stand there. "Angles" joins the same
   row, the same pattern — no head is invented, no strip is added. The pattern's rule is the geometry
   toggle's: the corner buttons are drawn ONLY while paused — during playback there are no controls over
   the frame (`geomctl.rs:158-165`) — and D4 names the viewer's exception (the split layout's own
   corner, not over the picture).
5. **The digits**: the bare 1–9 are bound nowhere (`src/apps/kt-app/src/controls.rs`); the only digit
   bindings are Shift+Num8 = `Cmd::Marker` in the After Effects style (`controls.rs:772` — the numpad's
   star) and Num0 with a modifier (`ScaleReset`/`PreviewFit`) in every style; the timecode field eats the
   digits while it has the focus. The multicam reads bare digits and takes Shift+digit by the gate's
   precedence — the decision in D3.
6. **No source timecode is read anywhere** (verified: no `AVDictionary` read in kt-ffmpeg beyond the
   muxer's) — `Source::timecode` is this change's work, as the old D0.3 said.
7. **`collapse_into_sequence` keeps the `ClipId`s** (`src/libs/kt-model/src/ops.rs:1330`); "Create
   multicam" is it plus the angle rows and the alignment.
8. **The scheduler's classes** are the six of `kt_time::sched` (`src/libs/kt-time/src/sched.rs:46-52`):
   the cells' lane is `Near` — it is not `Class::pausable` (`sched.rs:73`, which covers
   `Visible`/`Background` only), so it does not pause while a player plays, and it yields to the program
   by its own budget; the sync job is the
   person's to watch — a job with a progress like the analysis bar's (`app.rs:10250`).

**The ground reused, named honestly** (his "by code we have everything" — it is ground, never wrapped):

- **The morpher's swap**: `MorphPatch::apply_to` (`project.rs:2003`), `replaces_source` (`:1810`), the one
  rule of a piece's entry point (`clip_slice`, the integral of the speed — an ordinary split goes through
  it too), and the single output point `effective_clips` (`project.rs:7814`). The multicam's resolution
  joins that point — kt-model's, and the engine is handed ordinary reel renders: the multicam lives in
  kt-model (the struct, the reserved handles, the resolution) and kt-app (the angles' enumeration for the
  viewer), never as an engine path (D4). The switch is NOT a morpher patch and never opens the morpher window —
  he forbade that UI; the value it sets is `Override`/`ParamOwner` (`published.rs:99`, `:177`), the same
  ground every composition parameter of an instance uses.
- **The streams**: `NestStream` (`fxstore.rs:139`) and its hand-on at a split (`hand_on`,
  `fxstore.rs:376`; the stream rule of `split_predecessors`, `audio.rs:178`) — the sound crosses a cut
  because the stream is handed on (D3), byte-equal to no cut whatever rings inside the angles. The track
  stream stage is not this: it decodes a track's composite for a stream effect's history; the multicam
  needs no stream kernel.
- **The sync**: `offset_from_pyramids` (`sync.rs:142`), today wired for pairs
  (`sync_selected_by_audio`, `app.rs:4458`). The N-ary create calls the same body per camera against the
  reference — one function, the pair item and the create window cannot drift (rule 17). Below the
  confidence the answer is an honest refusal in a row, never a zero dressed as a match — the rule the
  pair sync already keeps aloud (`app.rs:4469-4484`).
- **The composition**: `collapse_into_sequence` / `expand_instance` (`ops.rs:1330`, `:1588`),
  `resolve_reel` (`project.rs:8040`), the instance's content hash (`instance_content`, `video.rs:515`).

## D1. Create multicam — the sync

`Sequence.multicam: Option<Multicam { angles: Vec<Angle { video: TrackId, audio: Option<TrackId>, name }> }>`
(not written when `None`). `validate`: distinct tracks of the reel; at most one multicam level in a chain
of nests (an angle may hold a composition, not another multicam); at least one angle. The composition
publishes two handles by construction, not written in `published`: `ANGLE` and `SOUND` — reserved `PubId`s
at the top of the range, refused everywhere else; a link into a reel's published handles skips them.

**"Create multicam…"** — one body from the selection's right-click menu and the Edit menu (rule 17; the
pair sync's two entries are the precedent, `toolbar.rs:609`, `timeline.rs:7520`), opening the create
window — a `WINDOWS` registry row with its reason: a creation form with per-camera rows and a job in
flight, the render dialog's class. In the window:

- the method combo, **By sound preselected** (the useful default, rule 4), By timecode, By start; a
  method that cannot apply is refused in words naming the file (a file without a timecode names itself),
  not greyed silently (rule 16);
- OK → **one undo step**:
  1. the grouping by media: a file without picture is a **recorder** — a plain audio track of the
     composition, and the instance's default sound; a camera's linked audio joins its video;
  2. the alignment by the method, the first file the reference:
     - **by sound**: each camera against the reference through `offset_from_pyramids` (`sync.rs:142`), the
       pyramids built first if absent; the job shows each camera a row with its percentage, and when the
       play holds it, its why ("Paused while playing", rule 35); below the confidence the camera becomes a
       **not-found row** with three buttons — leave at its place, place by hand later (the instance is
       created and that angle is aligned by hand inside the composition afterwards), cancel the whole
       creation. Never a zero shift presented as a match (`app.rs:4469`);
     - **by timecode**: `MediaInfo.start_tc: Option<Tick>` from `Source::timecode()` — the format's
       timecode, then the video stream's, then a `tmcd` data stream; drop-frame understood;
     - **by start**;
  3. `collapse_into_sequence` (`ops.rs:1330`), then one angle row per camera, its chain of effects left
     on its event; a one-frame difference left by the audio granule (`SYNC_GRANULARITY_TICKS` = 480 ticks
     ≈ 5.3 ms, `sync.rs:29`) is rounded to the frame for the picture and kept for the sound;
  4. one linked pair of instances (picture, sound) over the union replaces the selection (the
     composition's pair rule); the angle = the earliest clip's; the sound = the recorder if there is one,
     else the first angle's (his Q2 answer, (a)).

The angle's `name` is the camera clip's name at creation; afterwards it is the angle track's name —
renaming happens where tracks are renamed, no second surface (rule 9).

## D2. The angle and the sound are overrides

`ParamOwner::Angle { what: Picture | Sound }`, values `Choice`; the override applies in
`apply_overrides` BEFORE morphers — the multicam resolves in the same single output point
(`effective_clips`, `project.rs:7814`), so preview, export and `kt-cli probe` agree by construction.
`Picture(n)` drops every other angle's video events, transitions and the tracks' stages left with no
events; `Sound(Fixed(n) | Track(id) | Follow)` drops the other angles' audio; `Follow` reads the Picture
choice of the event's linked picture instance at resolve time (the sound event carries its own copy of
the number, kept equal by `SetAngle` in one batch, so a resolve needs no partner). No override = angle 0
and the composition's first sound.

Consequences, all existing ground: the hidden angles ask no decode and no coverage (invariant 4); the
keys differ per angle; the choice is inside `instance_content` (`video.rs:515`), so the kept renders, the
copies and the reel previews key correctly; `gen_salt` is 0 for these owners, so the sources are shared
between the angles; the instance form — "Composition parameters", the head of the effect window
(`src/apps/kt-app/src/fx_editor.rs:186`) — draws both as galleries: the second way to the same handles
(rule 17).

## D3. Switching

- `ops::cut_switch(project, instance, at, n)`: `Split` of the picture instance AND its linked sound at
  the frame-aligned moment (both, as every split of a pair; the right halves get a new group, so a piece
  can be trimmed or deleted alone), then the override of the right picture piece — and of the sound piece
  when `Follow`. On a boundary of a piece: only the override. Inside a transition's window: the nearest
  legal frame, said in the error style with what is in the way (rule 16).
- `Command::SetAngle { id, what, value }` = `SetOverride` of the reserved handle.
- **The sound does not notice a cut**: a right piece that continues a left one (same lane, abutting, same
  `NestKey`, `source_in` continuing, no reverse, warp, overlap or transition at the join, the event
  chains equal) is handed the left one's `NestStream` (`hand_on`, `fxstore.rs:376`), the streams moved by
  the rule of `split_predecessors` (`audio.rs:178`) without its `ctx` clause, the instance's own chain
  through `hand_on`. The cut is byte-equal to no cut, whatever rings inside the angles. A seek warms it
  as any stream.
- **Live**: a switch while playing lands at the SHOWN frame — `Player::video_playhead`
  (`src/libs/kt-engine/src/player.rs:1480`), never the transport's raw tick (the display clock's rule).
  The batches of one Play…Stop are one undo step through `amend_batch` (`model.rs:1868`); the player is
  told per switch as of any edit.
- **Shift switches without a cut**: the override of the piece under the playhead. With `Follow` on, the
  sound follows (his option); with the default fixed sound, the sound never moves.
- **The digits' gates, and the one collision.** The cut-and-switch reads BARE digits 1–9 (bound nowhere
  in any style); the switch-only reads Shift+digit. The one collision is the After Effects style's
  Shift+Num8 = `Cmd::Marker` (`controls.rs:772`, the numpad's star): while the gate stands — the playhead
  on a multicam instance and no text field focused — the switch takes the press; outside the gate every
  style binding stands untouched. The marker keeps its second ways (the menu item and the M gesture,
  rule 41); Num0, bound with a modifier in every style, is not used. Cameras past nine are click-only.
  The digits are read through `Controls::pressed` — the physical digit, the numpad included
  (kkt-26.12.05 line 26's rule).
- **A click or digit on the angle the piece already shows does nothing** — no cut, no step (a split to
  the same angle is a wasted edit, and "nothing superfluous appeared", rule 9).

## D4. The viewer

- **The button.** "Angles" joins the preview's corner row, the geometry toggle's pattern
  (`geomctl.rs:161`) beside the zoom menu's button (`app.rs:860`). While CLOSED it follows that pattern's
  rule — drawn only while paused, never over a playing picture (`geomctl.rs:158-165`) — and only while
  the playhead stands on a multicam instance. The exception, and the viewer's own place: while the grid
  is OPEN the button stands in the SPLIT LAYOUT's corner — beside the grid, not over the picture — and
  stays through playback: the switching is a while-playing feature (checklist 2), its door must not
  vanish mid-shot. What can be opened never loses its off switch; the hint (the one hint place,
  `KtApp::hint`) says what it opens. Opening on a pause and then playing is the flow; the bare digits
  switch while playing with the grid closed.
- **The grid.** Pressed, the preview area splits: the program picture and the angles' grid beside it,
  2×2 … 4×4 by the count; the split drags and is remembered (`user_store`, rule 23). The program picture
  keeps every property it has (Fit within its reduced rect). The grid is not a canvas — no zoom, no pan,
  nothing that fights the preview's gestures (rule 31's one-canvas rule stays whole).
- **The cells (kt-app's orchestrator; no engine path).** The app enumerates the composition's angles and
  hands each a resolved reel — that angle's override-set — to an ordinary reel render composed at ⅛ of
  the raster on the display's sibling executor (`sibling_exec`, `src/libs/kt-gpu/src/engine.rs:2255`) or
  `side_engine`, the precedent of the reel strips and the effect cells
  (`src/apps/kt-app/src/reel_preview.rs:780`, `fx_thumbs.rs:681`); one renderer per angle, built once per
  revision through the build memo; read back to a texture each, registered through the
  display's path (`preview_display.rs`, `touch_texture` on change). The number and the name stand under
  the cell ALWAYS while the grid is open (rule 33: it says what it is before it is pressed); the active
  angle carries the selection stroke at full strength (rule 38).
- **The budget.** A lane `angles` of class `Near` (`sched.rs:46-51`): a cell is composed only when the
  program's moment is kept or composed and the near prefetch has nothing pending; decode asks
  `Priority::Thumbnail` (`lib.rs:97`, the lowest) at the cell's size for the shown moment and half a
  second ahead, withdrawn when the moment leaves. A cell that missed its frame keeps its former frame
  dimmed — no flash, no word (C33); the first moments before any cell has a picture show the same
  placeholder the poster shows. The program frame never waits (ui-never-waits).
- **Paused**: each cell once per (moment, revision). Sixteen cells of 1080p are about 8 MB in the ledger —
  `Tenant::AngleCells`, the next number (11, `src/libs/kt-time/src/mem.rs:26`).
- **The scopes measure the program picture**, never a cell.
- **Leaving the span**: the grid, once open, stays until pressed off (rule 20); over a span with no
  multicam instance the cells hold their last picture dimmed and compose nothing — the state stands where
  he looks, for as long as it stands, and costs nothing (C33, invariant 12).

## D5. Expand

"Expand multicam" in the instance's right-click menu, on selected pieces: `expand_instance`
(`ops.rs:1588`) over the resolved reel — the override baked, the angle's track chain moved by that
function's rule for a reel's track stage, a refusal names it. Nothing else.

## D6. Format and OTIO

`.kt`: the next free version by content — a `Sequence.multicam` or a reserved override raises it; a
project without them is written byte for byte as before. OTIO: each instance piece's nested stack with
only the active angle's tracks enabled, the selection in `metadata["kt"]`; the row goes into "What OTIO
export loses" (`docs/ktprompts/v26.10-index.md`) — the multi-angle truth is ours, the door keeps the
active angle per piece (the owner's CORE rule of `ktprompts_v26.10`).

## D7. The states — where the person looks, for as long as they stand (C33)

Every state of the flow: its place, its span, its words. Nothing cause-named flashes; the words are
designed here and shown by the live scenario's screenshots at the apply — never asked as a choice.

| State | Where it stands | For how long | What it says |
|---|---|---|---|
| a camera's sync | its row in the create window — the window he opened and watches | while the job runs | the camera's name and the percentage; held — "Paused while playing" (rule 35) |
| a camera's sound not found | the same row becomes the not-found row | until he answers it | the two names, the three buttons |
| the created instance | the timeline: one event with the multicam badge; the composition is his to open | until changed | nothing to read — the badge is the state |
| the viewer's door | the corner button | while the playhead stands on a multicam instance; always while the grid is open | "Angles" |
| a cell | the grid | while the grid is open | its number and name under it, always; the active one stroked; a starved cell keeps its former frame dimmed |
| a switch | the timeline gains the cut; the stroke moves; the status hint names it once | the message's span | "Camera {0} — cut at {1}" |
| the sound mode | the check item "Audio follows the angle" in the instance's menu | until changed | the check is the state (rule 9: no "(follows)" text beside it) |

The bell is silent here: nothing in the flow is a state he must learn about in his absence.

## D8. At rest and in the idle

Nothing runs without the viewer and without an instance under the playhead: the hidden button costs
nothing; the grid open over a non-multicam span composes nothing; with the grid open on a pause, each
cell composes once per (moment, revision). The live `idle` scenario walks: the viewer open on nine paused
angles with the mouse over the grid; and the program's rest with the button hidden. The measured places
(invariant 12): the preview on a pause, the mouse over the grid, the create window open at rest.

## D9. The words

The five catalogs (en, ru, es, ar, zh-Hans; t125, t100), each value at most 160 characters. The industry
name is his own word — "multicam" (rule 21). en values, designed here, shown by the screenshots at the
apply:

- `tl.menu.create_multicam` — "Create multicam…"
- `mc.title` — "Create multicam" (the window; the `WINDOWS` registry row)
- `mc.method` — "Match by", with the choices "By sound", "By timecode", "By start"
- `mc.syncing` — "Syncing {0}…"; `mc.held_by_play` — "Paused while playing"
- `mc.not_found` — "{0}: its sound was not found against {1}"
- `mc.leave` / `mc.by_hand` / `mc.cancel` — "Leave at its place" / "Place by hand later" / "Cancel"
- `preview.angles` — "Angles"; `preview.angles_hint` — "The cameras of the multicam under the playhead"
- `mc.cell_hint` — "Click: cut here and switch to {0}; Shift+click: switch without a cut"
- `mc.switched` — "Camera {0} — cut at {1}"
- `mc.audio_follows` — "Audio follows the angle"
- `mc.expand` — "Expand multicam"

`docs/guide/shortcuts.md` gains the digits' row in the same commit (the site rule): bare 1–9
cut-and-switch over an instance, Shift+digit switch-only (the gate's precedence over the After Effects
style's Shift+8 Marker, named in the row), cameras 10–16 click-only.

## The class walk — a choice among alternatives that must cost nothing when not shown (R.8 item 17)

| Place | Here |
|---|---|
| decode, prefetch, coverage, prerender, copies (persistent-cache) of hidden angles | none: not in the resolved reel. A copy is made for a file the preview SHOWS, so hidden 4K angles get none |
| generators and titles inside an angle | sources are raised for every reel's content; hidden ones are opened, never read — unchanged |
| the cells | D4's budget and ledger |
| reel poster and strip | the first angle |
| morphers over the instance, transitions at a cut, track duck keys | as any event (the single output point, D2) |
| frame-format-variants | a correction belongs to the piece; a split carries it |
| export | one angle per piece; the stream preroll as any reel |
| kept renders (cached-final-render) | the angle is in `instance_content` (`video.rs:515`) — the key already separates the choices |
| links into a reel's published handles (point-tracker, motion-driven-params) | skip the reserved handles |
| the digits elsewhere | nothing: gated by the playhead's place (D3) |
| the Camera lane | not this: it is the 3D camera's (`project.rs:6494`, CamMotion). A multicam angle is a track of a composition — no new lane kind, no service row, the timeline's rows untouched |

## Rejected

- **The morpher's UI, takes on events, raw cells** — he forbade the first ("through the morpher's ui dumbly"),
  his Q3 answer refused the raw cells, his answers named the composition of angles (A18).
- **A field of its own for the angle on the event** — a second copy of what `Override` carries, with
  every place that reads instance content to be taught twice; forgetting one shows another angle's
  picture (the old D0.1, still true on this tree).
- **Auto-opening the grid when the playhead enters an instance** — a thing that happens by itself
  (rule 20); the button appearing is the invitation, the press is his.
- **Closing the grid when the playhead leaves the span** — the same rule; the cells dim instead, and the
  button stays while the grid is open.
- **Sound follows the angle by default** — his Q2 answer is (a): one sound through every cut; the option
  is per instance.
- **A new panel or window for the switching** — rule 22 and M1: the switching lives on the picture (the
  corner row) and on the keyboard; the only window is the creation's.
- **A rename surface for the angles** beyond the angle track's name — the name is the track's; rule 9.
- **Angles as morpher patches with source swaps** — a patch cuts its target at the window's edges and
  carries strength and gates the multicam does not mean; the override is the settled answer (A18), and
  the morpher stays what it is.
