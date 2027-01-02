# Proposal: second-source-input

> DESIGN ONLY (spec session, 2026-11-30). The owner's answer to Q82 (`docs/ktprompts/kkt-26.11.30.txt` line 4, row G1). Note
> F-CMP-006. Tests reserved: t4395–t4399. Needs `fx-graph-dag` archived; beside `shared-events` only by text.

## Why

The owner, `kkt-26.11.29.txt` line 19, whole: "in datamosh (and other places) the select of the motion source, for example, is extremely
inconveniently made - like own/track above/belowe - just extremely cheap and crude.. but how to do it properly I don't know, propose";
his answer to Q82 (`kkt-26.11.30.txt` line 4), whole: "p.1. you can delete the old ones, I'm for breaking changes" — option (a): an input
pin on the node with a pick gesture onto the timeline and a source box in the graph; the old relative modes removed.

Today eight places choose "where from" eight ways (F-CMP-006's walk): Datamosh `vectors_from` (own / track above / below), the
compressor's key (one audio track, a `RowRole::SidechainKey` row), the sound-reactive generators' `track` row, a track's
"Device sound", Merge's Foreground and Matte (a branch of the same event), links (an address inside one reel), the camera and the
morpher's targets.

## What Changes

- **One source address**: `SourceRef { of: Event(ClipId) | Track(TrackId) | Instance(ClipId) | Place(Place), as: Made | Raw }`,
  `Place = TrackAbove(n) | TrackBelow(n) | Track(number)` — "whatever stands there at this moment". Any event of any kind,
  any track (its composite or its sound), a composition instance (its composite).
- **A plugin declares its source inputs** (`Decl.sources: &[SourceDecl { name_key, kind: Picture | Matte | Sound }]`): Datamosh
  "Vectors" (picture), the compressor "Key" (sound), the reactive generators "Hears" (sound), a device's sound half on a track
  (sound), Merge's Foreground and Matte (picture, matte) may take a source as well as a branch. Later kinds (a luma transition's
  image, a displacement map, the time-displacement map of F-FX-020) declare theirs and need nothing else.
- **The gesture**: a source dot on the node's left; drag from it onto an event or a track header on the timeline (the pick whip),
  or onto a bin card of a composition; the graph shows a box "Source: interview.mp4 #12" wired into the dot, with two switches
  ("as made / raw", "this thing / this place") and a cross. Esc cancels; the status line names what is under the pointer.
- **Breaking, as he allowed**: the rows `vectors_from`, the key's track ref, the generators' `track` go; an old file opens through
  the import door (`legacy_import`), which turns them into sources (own → none; above/below → `Place`; a track → `Track`).
- **One planning rule**: a source is a read (fx-graph-dag's reads): its frames and bursts are in the order and the bars; an event
  source plays the source's material at the same timeline moment; a place source reads whatever stands there; a source deleted
  leaves the input empty and the box says "source gone" (the effect acts as with no source); cycles are refused by name; a source in
  another composition is reached only through its instance on this timeline.

## Capabilities

### Modified Capabilities

- `plugins`: source inputs in the manifest, the source address, the refusals.
- `ui-reach`: the source dot, the pick gesture, the source box.

## Impact

- kt-plugin-api (`SourceDecl`), kt-model (`SourceRef` on `SlotInputs`, on a generator's event, on a track's device row; cycles;
  the import fixes), kt-engine (reads of other events, tracks and instances; the order), kt-app (dot, pick, box, hints), i18n ×5.
- Format: the next free version (old forms only through the import door, as he allowed). OTIO: sources in `metadata["kt"]`, a
  planned row.
- Idle: nothing; a source costs a read only while a frame needs it.
