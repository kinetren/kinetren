# Design: second-source-input

> DESIGN ONLY (2026-11-30), base `de970e81`.

## Context

- `mosh::FROM = ["own", "track_above", "track_below"]` (`src/plugins/fx-video-codec/src/mosh.rs:41`) and the stream's second
  input (`src/libs/kt-engine/src/video_stream.rs` `second_start`, `second_index`).
- The key: `FxInstance::sidechain_key` reads a `RowRole::SidechainKey` row (`src/libs/kt-model/src/project.rs` ~6103).
- Reactive generators: a `track` row, 1-based (`src/plugins/generators-reactive/src/lib.rs`).
- fx-graph-dag: `SlotInputs { main, second, matte }`, reads of another time as derived clips (D2), MAX_READS.

## D1. The address

```text
SourceRef { of: SourceOf, as: SourceAs }
SourceOf  = Event(ClipId) | Track(TrackId) | Instance(ClipId) | Place(Place)
Place     = Above(u8) | Below(u8) | Number(u32)     // rows above/below the slot's own event, or a track by its number
SourceAs  = Made | Raw                              // with its own effects (the default) or its decoded material
```
An event source follows the event by id (moves, ripples, splits: the piece under the moment); a place source reads whatever
stands at that place at the moment. `Raw` of a track is its events without the track's stage; of an instance, the composition
without its instance's chain.

## D2. Where sources stand

`SlotInputs.source: Vec<(u8, SourceRef)>` (by the slot's declared source index); a generator event's `gen_source`; a track's
device row becomes a source of its sound half. Merge's Foreground/Matte accept `FxIn::Source(n)` meaning the slot's source n.
The model refuses: a source of the wrong kind (a sound into a picture input), a source in another reel (`OutsideReel`), a cycle
(`SourceCycle { path }` — an event whose source reads the event, directly or through a track that holds it).

## D3. Planning

A source is a read: `layers_at`/`wanted_frames` list its frames (an event source at its material for the same timeline tick; a
track or instance source as a sub-composite at that tick, the reel machinery's); audio sources join the key mix of R.65 (the
rendered sound of the source, before the fader). The bars show the read's coverage as fx-graph-dag's reads do. A source past its
event's end or with nothing at its place gives "none" for that moment: the effect acts as with no source (Datamosh: own vectors;
a key: no ducking; a reactive generator: silence).

## D4. The interface

The source dot sits under the node's input dot, named on hover ("Vectors", "Key", "Hears"). Dragging from it arms the pick: the
pointer over the timeline outlines the event or track under it and the status line names it; a release on an event, a track
header, an expanded composition's band or a composition's bin card sets the source in one undo step; elsewhere nothing. The
source box in the graph: the source's name and number, "As made / Raw", "This event / This place" (turning a thing into the
place where it now stands and back), a cross. A double click on the box selects the source on the timeline.

## D5. Breaking and the import door

The rows go (`vectors_from`, the key's ref row, the generators' `track`). `legacy_import` gains one fix per kind for the
versions before this change: `own` → no source; `track_above` → `Place::Above(1)`; `track_below` → `Place::Below(1)`; a key track
→ `Track(id)`; a generator's track n → `Place::Number(n)`. The plain reader refuses such a file naming the import item (R.67).

## D6. The walk (F-CMP-006)

| Place | Today | After |
|---|---|---|
| Datamosh vectors | own / above / below | source "Vectors" (any event, track, instance, place) |
| compressor key | one audio track | source "Key" (any sound source); several keys stay `auto-ducking-by-role`'s set |
| reactive generators | `track` row | source "Hears" (any sound source, with or without its effects) |
| a track's device sound | "Device sound" track | the sound half's source |
| Merge Foreground, Matte | a branch of the same event | a branch or a source |
| links (R.61) | an address inside one reel | unchanged here: a NUMBER link, not a picture or sound; its picker uses the same pick gesture |
| camera, morpher targets | the stack below, lists, marks | unchanged: they choose WHAT they act on, not what they read |

## Rejected

- **Keeping the relative modes as rows beside the pin** — he asked them removed; a `Place` source keeps what they did.
- **A menu of every event** (Q82 b) — he chose a.

## D7. What stage 1.1 decided (2026-11-30)

- **One source a slot**: `SlotInputs.source: Option<SourceRef>`, the kind's FIRST declared source. `SlotInputs` stays
  `Copy` (the graph code copies it everywhere) and every kind declares one source today; a second index is a later
  change of this field, not of its users. The source travels with its slot through every graph rewrite (`remove_slot`,
  `insert_slot`, the strip's `Links`).
- **The address's file form**: format 13 by content (`has_sources`); `as` is written only when `raw`.
- **The checks per reel** (`sources::check_reel`, from `validate`): not declared, wrong kind, outside the reel, not an
  instance, no such place, and a cycle through events — a track or a place source reads every event on its row.
- **Declared now**: Datamosh "Vectors" (picture), the compressor "Key" (sound). Their catalog keys (`fxsrc.*`) and the
  reactive generators' "Hears" come with the interface (3.1/3.2): an unused key turns t125 red, a new glyph t100.

## D8. The Datamosh slice of 1.2 and 2.1 (2026-11-30)

- **Gone rows are declared** (`Decl.gone_rows`): a removed row read from a file lands in the slot's `extra` (kept and
  written back, as a newer build's row is), so without this the plain reader would open an old file silently wrong.
  `project_file::from_text` refuses a slot whose `extra` holds one (`ProjectFileError::OldForm { what }`), and kt-app
  names File → Import older Kinetren project….
- **The import door takes project files of an older form**: `import_interchange` sends a `.kt` the reader refused as
  `OldForm` to `import_older_project` — the JSON fixes of `KT_FIXES` (Datamosh `vectors_from`: own → none,
  track_above → `Place::Above(1)`, track_below → `Place::Below(1)` on the slot's wiring), then the plain reader. Any
  other project file still answers "Open".
- **The kernel no longer chooses its second input**: `SecondFrom` and `StreamKernel::second` are gone. The host links
  the stream's second input from the slot's source (`video_stream::link_stages`: a place or a track → its row's
  events, an event → that event and its pieces; `Raw` reads the events without the slots in front); the kernel asks
  only `StreamLayout::second_start`, which answers `None` with no source. Its break hash no longer mixes the row:
  the kept and walked keys moved once (t2270 re-pinned with the reason).
- **The "Transplant" variant went with the row**: a variant cannot name a source. The combo in the effect form went
  too; picking the source is the node's source dot (3.1). An instance source has no picture yet (a later stage).

## D9. The compressor's key slice (2026-11-30)

- **The key is the slot's SOUND source**: the compressor's `key` row (`Store::Ref(RowRole::SidechainKey)`) is gone and
  declared a gone row; `FxInstance::has_key_socket` is "the kind's first source takes a sound". The model's questions
  take the wiring with the chain: `key_sources(fx, fx_in)`, `sidechain_keys` (the tracks named directly),
  `set_key_source` (one door for the window, the tests and the OTIO door), `sidechain_cycle(…, fx_in)`. The device
  row passport lost one value (5 numbers, not 6).
- **The R.65 rules are the same rules over the source**: a key only on a track's chain (`SetFx`/`SetFxIn` on an event
  that would hold a key → `SidechainOnClip`), only an audio track of this reel, not itself, no cycle
  (`check_track_keys` for `SetTrackFx` with the track's wiring and for `SetTrackFxIn` with the new one).
- **The engine reads the source**: a track by id → its rank among the audio tracks; a place → the row counted from the
  stage's own row (`Above`/`Below`/`Number`); an event or an instance keys nothing yet (the sound sources' stage).
  `as raw` is not read yet either: the key branch is the key track's chain as before.
- **Old files**: a `.kt` with the row is refused by the plain reader (`compressor key`) and the import door
  (`KT_FIXES`) moves a track's `key` to its slot's source and drops an event's (it never sounded). An `.otio` of the
  former schema carries the row in the effect's envelope; its tolerant read does the same, and a source naming a
  track the file lacks reads as no key (t773).

## D10. The sound sources (2026-11-30)

- **A reactive generator HEARS its event's `gen_source`** (`ClipEvent.gen_source`, beside `gen`/`gen_auto`; the
  `track` row of waveform, spectrum and level rings is gone and declared a gone row; their kinds declare one
  sound source, `fxsrc.hears`). The feed (`listen::feed_for`) reads an audio event and the pieces a layer cut
  it into, an audio track by id, or the audio track by number; above/below from a picture event names no
  audio row (refused), an instance's sound gives no feed yet. A new reactive event hears the first audio
  track (`fit_gen_to_media`), as the row's default did. The `Debug` of `ClipEvent` grew a field: content hashes
  moved once, as with `fx_in` (fx-graph-dag D1).
- **The compressor's key from one event**: the key branch sums that event (as made: its own effects, not its
  track's chain) through `sum_lane_of`; a stage keyed by an event waits for no stage. An event key on a
  track slot must name an audio event of the reel when set (`BadSource`).
- **An address that names nothing NOW is no refusal** (revises D7's checks): a deleted event or track, a place
  with no row reads nothing — the source is "gone", the edit that removed it or moved the event is not refused
  for it. Refused stay: undeclared, the wrong kind, an event or track of ANOTHER reel (`OutsideReel`, asked of
  the other timelines), not an instance, above/below from an event of the other kind, a cycle.
- **Not yet**: "raw" for a sound source reads as "made" (the key branch and the feed have no raw read; the
  feed is the file's series either way); an instance's sound (key and feed).
- **Old files**: the door's `kt_generator_track` (track n → `Place::Number(n − 1)`), and the OTIO tolerant read
  the same. t1048's three reactive rows re-pinned: their text lost `track`, the shaders read the same values.

## D11. The interface of 3.1 (2026-11-30)

- **One body, `source_ui.rs`**: the dot (`dot`), the box (`source_box`: "Source: name", Raw, This place, a cross),
  the names and the thing↔place turn (`ReelSources`), the pick (`SourcePick`, `KtApp::source_pick_frame`,
  `set_source`). The graph draws a dot under every node whose kind declares a source and the selected node's box
  under the canvas (the canvas is fitted to the nodes: a box inside it was clipped away); the generator's form
  draws its "Hears" row with the same dot and box. A window turns a dragged dot into its owner's pick (an event's
  slot — the spliced lead is no slot — a track's or its sound track's slot, a generator).
- **The pick**: after the windows, every frame while armed: the event under the pointer (the selection frame's hit)
  or the track header's row is outlined and named in the status line; the release sets the source as one undo
  step (`SetFxIn`, `SetTrackFxIn`, `SetClipGenSource`); a release on nothing or Esc drops it. A refusal is the
  command's, named (rule 16).
- **This place**: an event or a track becomes the place where it stands — above/below the owner event's row
  when of its kind, else by number; a place becomes the track standing there. Raw is stored now; the engine reads
  it for the stream's picture (D8) and as "made" for a sound (D10).
- **Kept**: the ducking section's key choice (R.65, the owner's form) writes the same slot source; the
  generator form's interim combo of 2.1 is gone. `genp.track` left the catalogs.
- **2026-12-01, the rest of 3.1–3.2** (the orchestrator's decisions):
  - a double click on the box's name selects the source on the timeline (an event; a track's or a place's events);
  - **a track device's sound half, option (a)**: `Track.sound` (the owner's kkt-26.11.18b line 29) stays the model's
    and the file's; the sound halves in a video track's pair graph carry a "Sounds on" dot whose release on an audio
    track's header (or an audio event: its track) sets it — one undo step, a video track refused by changing nothing;
  - **a composition's bin card**: its ONE instance on this timeline; none or several is a refusal that says why
    ("no instance of X on this timeline", "X stands here N times: drop on the one you mean") — red outline and an
    error line before the release, never a guessed "nearest". The instance event and the open reel stay targets.
- **Rejected**: (b) for the sound half — the half in the video track's own chain reading the audio track as its source,
  `Track.sound` removed: a second rework of track-device-sound's engine with nothing the person sees.
- **2026-12-01, an instance as a key**: a composition instance is an event of its row whose sound is its sub-mix,
  so the key branch sums it as an event key (`sum_lane_of` by id); t4397's instance case. An instance's PICTURE for
  the stream (it decodes file frames, a sub-composite is not one) and its sound for the generators' feed (a file's
  series) stay out.

## D12. The old forms the review found past the door (spec-features, 9158f575)

The class: a row `second-source-input` removed, standing somewhere the door or the readers did not walk. Walked and
fixed: (1) the sound half `datamosh_sound` holds `vectors_from` too (the pair writes one set of values into both
halves): the door drops it, its device's source being the picture half's; (2) morpher patches, in the root and every
reel: `gone_row_in` and `KT_FIXES` walk them (one walker for every chain: events, tracks, patches), a patch's Datamosh
row becomes its slot's place source — and `MorphPatch`'s reader, which dropped a patch's wiring altogether, reads it
(found-defects 1109); (3) the OTIO tolerant read converts all three rows on every chain it builds, reels and patches
included; (4) the person's preset library: a preset saved before keeps the row in its slot, so the rows are dropped as
the library is read and said once in the status line. Not affected: the FX clipboard (filled in memory from this build's
chains), the envelope clipboard (curves only), the workspace record (no chains). (5) Raw is shown for a picture's source
only: a sound source has no raw read yet (D10), a switch there would be dead (rule 9); the OTIO lost-list carries the
slot's source and `gen_source`.

- **An instance as a picture source is refused** (spec-features on 2356b501): its picture is not read yet, so the
  mosh would silently run on its own vectors. `SourceWhy::InstancePicture` is the refusal of the command that SETS
  the wiring (`SetFxIn`, `sources::instance_picture`), not of `validate`: an edit elsewhere (a selection made a
  composition keeping the event's id) is not refused for it, and a stored one reads nothing, as a gone source does
  (D10; spec-features' advisory). The pick outlines it red before the release with a named line
  (`fxsrc.no_instance_picture`), on the timeline and on the bin card. A sound source keeps taking an instance.

## D13. The cycle rule is what plays as one (2026-12-07, found-defects 1163, spec-engine's reviews of J7 and source-cycle-exact)

**The rule.** `check_reel` works on (event, slot) nodes; slot `-1` is the event's own material or its generator's
"Hears".
- Each slot depends on the slot before it.
- A slot's source adds an edge to (B, `upto` − 1). For a stream kind `upto` is B's first stream slot: a stream reads B
  "as made" only in front of B's own stream (the engine's `input_slots`). For any other kind `upto` is B's chain
  length: it takes B whole.
- A `Raw` read adds no edge: it takes the decoded material, never the event's picture or sound.
- A row read (Place, Track) reaches the row's events that the reader meets while it PLAYS: the reader's extent widened
  by a crossfade's handles (the outgoing event plays on past its end by the window's out side, the incoming one from
  before its start by its in side; a solo fade widens nothing). For a sound row read the row's events count by their
  played extents too (the row's mix holds their handles); a picture row read picks them by extent, as `second_index`
  does.
- An Event or Instance source is an edge whatever its time.
- A cycle is a path from a node back to itself; each slot depending on the one before, a path back to a later slot of
  the same event is one.

**Why the reader's played extent is enough.** Follow the dependencies back from A at time `t`. Each read happens no
later than the one before it (`t ≥ t₁ ≥ t₂ ≥ …`): a stream's warm-up only reads earlier. If any step is strictly
earlier, A at `t` depends on A at an earlier time: that is causality, not a loop, and the engine computes it in time
order. A loop that never ends needs every step at the same `t`, so every event on the path plays at `t`, and every read
in it meets its reader while it plays, which is exactly what the check looks at.

**Track stages (C2).** A track stage's key (`TrackStage.keys`) is not in this graph, and needs not be. No event reads a
track stage's output: audio keys are built for track stages only (`audio.rs`, the stage list), the key branch sums the
key row's events as made (`sum_lane_of`), and a picture source on a track or a place picks the row's events by extent,
never the track's output (`video_stream.rs` `link_stages`). A track stage therefore depends on events, and no event
depends on a track stage: a cycle through one is made of track stages only, which `sidechain_cycle` refuses when a
track's chain is set (t772).

**The engine's guards, the second line.** A cycle the model missed would still not loop: the stage sort leaves
unresolved stages in row order, a key branch runs no keys (the recursion stops at the first level), and a stream reads
its source only up to the source's stream slot. The result of such a miss is a wrong picture or sound, not a hang;
the model's rule exists so that the person is told, not so that the engine survives.

**Rejected: a fixed reach.** J7's first version reached 15 s around the reader, on the reason that a stream's warm-up
reads up to 300 frames before its event. The warm-up never closes a cycle (above), the 300 frames are 25–30 s at
10–12 fps, and the reach still refused two events 1–15 s apart that never meet.
