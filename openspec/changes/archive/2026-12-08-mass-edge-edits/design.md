# Design: mass-edge-edits

> DESIGN ONLY (spec-features, 2026-12-07, base orch `03e2d016`; revision 2 after the owner's J8, base `0eeb74e3`).
> Revision 3 (2026-12-08, at implementation, agreed by spec-features): D2's shared drag steps CUTS, not a delta — one delta
> with a 0.1 s threshold cannot land edges 0.2 s apart.
> Feature note F-TL-017. Implementation-ready, after `ripple-and-trim-modes` (it reads the press's modifiers the way that
> change sets up; it does not wait for its ripple).

## The owner's example, and the mechanism behind it

kkt-26.12.07 line 4 (J2), verbatim: "there is sound with a repeating phrase, say "Hello world! Hello borland!" and you
cut the phrases into 4 words, say, select the even events with ctrl - copy, and then you want to extend them to the original
length from the left edge and shorten from the right (i.e. in essence get the odd events) - and you have to fiddle by hand
... this is only a small example of an intuitively clear thing. one can gather more of them there."

Walked through on today's build:
1. He cuts the phrase into words (S at each boundary): four events of one file, butt-joined.
2. He Ctrl+clicks the 2nd and 4th, copies them, and pastes them elsewhere.
3. He wants each copy to become the word BEFORE it. Each copy's left edge goes back to where the previous word began in
   the file, and its right edge comes in to where its own word began.

The build makes him do it one event and one edge at a time, because:
- **(a) a trim moves only the event under the hand.** `DragState.extra` carries the selection for a MOVE only
  (`timeline.rs:4045`), and `TrimStart`/`TrimEnd` take the one dragged id (`timeline.rs:4513`).
- **(b) the words have different lengths**, so even a shared trim by one delta does not land every edge on its word.
  Each edge needs ITS OWN place, and that place is the cut in the material. The magnet's targets are timeline ticks
  only: event edges, markers, the region, the playhead (`snap_targets`, `timeline.rs:1982`). After the copy, the place
  where the word was cut is no longer on the timeline next to the copy; it lives only in the material.
So the class is **one edit, ANY selection of events, each event relative to its own material and neighbours**. How the
events came to be selected, which of them, how many and what they hold are the example's incidentals, not the request
(kkt-26.11.22, repeated as J8; D8). The design gives it the shared edge edit (D1), the per-event landing (D2), one
selection gesture that matches the program's other lists (D3) and two selection-wide edge verbs (D4), each a gesture
first (checklist 41). Every item names its own use in D9.

## D1. The edges of a selection move together

- A press on the edge zone of an event that is part of a selection of two or more trims EVERY selected event's same
  edge (start edges or end edges) by the same delta. None of the five does this from the clip selection.
  - Premiere and Resolve trim several selected EDIT POINTS (Shift-click or Ctrl-click of the edges), and Premiere
    "only applies the trim to the one clip you drag" when clips are selected.
  - Vegas trims one event at a time; its users group, drag and ungroup.
  - Our selection already names the events, so a second selection of edges is not needed (F-TL-017).
- A press on an unselected event's edge selects it alone and trims it, as today (the move's rule, `select_only`).
- One batch, one undo step: `TrimStart`/`TrimEnd` per event, plus partners through the link group as a single trim
  does today.
- **Clamps.** Each event's material end, `MIN_CLIP_DURATION` and the time floor bound the shared delta. The first event
  to hit its bound stops all of them, and it is the one drawn red with the error hint naming it (checklist 16; the
  `plan_move_block` precedent of the move). Overlaps are allowed as for a single trim (R.28: an overlap makes a
  crossfade on release, per event).
- **Ctrl at the press** makes it a stretch of all of them (`edge-rate-stretch` D1). **Shift or Alt** is
  `ripple-and-trim-modes`' roll, which takes a joint, not a selection: a roll on a selected joint stays one joint.
- **With auto-ripple armed** (`ripple-and-trim-modes` D3; spec-features' review B1): a selection's inward trims close up
  after each edge, as one event's trim does (every freed span in one batch, `apply_freeing`); an outward one, which
  would have to open time at several points, is refused in the error style with its reason, never left silently
  un-rippled. The same holds for D4's trims and Extend to the playhead; the double-click fill grows into gaps and
  opens nothing.
- Live: every selected event's edge is drawn at its live place, and the status line says "trimming 6 events · −0.42 s".

## D2. Each edge snaps to its own material cuts

**This is the piece the example needs, and no editor has it** (F-TL-017: nothing found that snaps to a source's
earlier cuts; a 2026 Premiere request asks for "relative trim and extension based on available source media"). During any edge drag (single or D1's), each moving edge also snaps, on its own,
to the **cuts of its material**: the places in its source where any event of the same media starts or ends, mapped into
this event's timeline through its own map.

- `material_cuts(media)`: the set of material ticks `source_in` and `source_in + consumed` of every event of that media
  in the document (the root and every reel; a cut that no event holds any more is gone — nothing is kept for the clipboard, which was the
  example's detail). It is built once per
  revision in the per-state index (`EventIndex`, ui-frame-cost) and holds no per-frame allocation.
- For event `e` the targets are `clip_timeline_at(e, m)` for each cut `m` inside the material `e` could reach on that
  side. The same one map (`ClipWarp`) is used, so a stretched or reversed event snaps right.
- **Per-event landing inside a shared drag (revision 3).** One delta with a 0.1 s threshold cannot land edges 0.2 s
  apart: in the example's second drag the copies' right edges need −0.9 s and −1.1 s. So the drag steps CUTS:
  - **What n counts.** When the dragged edge sits on a cut of its own material, `n` is the number of its cut places
    strictly after its edge's starting place, up to and including the landing one. Each event's own current edges (its
    `source_in` and its out) are not its targets — they are where it stands — or `n` is off by one.
  - **Direction.** Each other edge steps over `n` of ITS OWN cuts the same TIMELINE way. A cut's place is mapped through
    the event's own `ClipWarp`, so a reversed event's left edge going left walks its material forward.
  - **Running short.** A member with fewer than `n` cuts within its bounds (its material end, `MIN_CLIP_DURATION`, the
    time floor) stops the whole gesture at the most every member reaches, the dragged edge stepping back with them; that
    member is drawn red with the error hint (D1's clamp rule). No member stays behind alone.
  - **Between cuts.** When the dragged edge is not on a cut: one delta for all (D1's clamps), then each edge snaps alone
    to its nearest cut within the magnet's threshold (`snap_threshold`). Ctrl turns all snapping off: a pure delta.
  - The status line names which: "Edges that stepped: 2 of 2 · cuts of their own material stepped: 1" against "on a
    material cut: 1 of 2".
- The magnet line is drawn per snapped edge, in the material-cut colour (the snap line's colour with the level chip's
  hue). The status line names the count: "6 of 6 edges on a cut".
- Ctrl while dragging still turns ALL snapping off (D1 reads Ctrl at the press only for the stretch). The magnet button
  turns it off as today.
- With one event, D2 is the same rule: a trim of one copy catches the place where its word was cut in the original.

The example becomes two drags:
1. Select the copies (any way: Ctrl+click, the rubber band), and drag one copy's left edge leftwards. Both left edges
   move together, and each catches the start of the word before it.
2. Drag one right edge leftwards. Each catches the start of its own original word, which is where the previous word
   ended.

## D3. Shift+click selects a run, as everywhere else in the program

- **Shift+click an event**: select the run from the last clicked event to this one, on the clicked event's track (both
  ends included, link partners with them). With no anchor it is a plain click.
- Its own use: a block of adjacent events selected in two clicks, for a move, a delete or a D1 trim. It is not taken
  from the example. The program already reads Shift+click this way in its other lists: bin cards
  (`shortcuts.md:178`) and curve segments ("select the run up to it", `shortcuts.md:201`). Only the timeline answered a
  Shift+click as a plain click, so this closes a difference between paired places (checklist 17). It is also Vegas's,
  Premiere's and Resolve's reading.
- Today Shift+click on an event does what a click does, so nothing is lost.
- Nothing else is added to selection in this change (D8).

## D4. Fill and trim to a neighbour or the playhead, for the whole selection

- **Double-click an edge zone**: extend that edge to the neighbour on its track (the next event's start for an end
  edge, the previous event's end for a start edge), or to the material's end if that comes first. On a selected event,
  every selected event's same edge does the same, each to its own neighbour.
  - Today a double click on an edge zone opens the effects window, as on the body. The body keeps that. The precedent
    is the level line, whose double click resets the level (R.49).
  - A transition window at that joint stops the fill (nothing to fill). An event already touching does nothing and says
    so.
- **Trim start / end to the playhead** (`trim_selected_start_to_cursor`, `trim_selected_end_to_cursor`, today one event
  only through `require_one_selected`) works on every selected event the playhead crosses. Events it does not cross are
  named in the status line ("2 of 6 do not reach the playhead"), not refused silently.
- **Extend to the playhead** (Premiere/Resolve E, FCP Shift+X): the nearest edge of each selected event moves to the
  playhead, by trim or by extend. It shares one body with the two above (`edges_to_playhead(which)`) and gets a `Cmd`
  row, unbound.
- Close gaps (moving events) is `ripple-and-trim-modes` D6. Filling (growing edges) is the double click here. They are
  two meanings, and each says which in its hint.

## D5. What a person sees before the release

- Every moving edge of a multi-edge drag is drawn live, the snapped ones with their snap line (D2).
- The status line during the drag: the count, the delta, how many sit on a cut.
- A clamp is red on the event that holds the others, in the error style, with its side and distance when it is off
  screen (the `Blocked` mechanism).

## D6. Class walk: "an edit that a person must repeat per event"

Walked over the editing verbs on `03e2d016`. For each: does it act on the selection, and does it need a per-event
landing?

| Verb | Today | Here |
|---|---|---|
| move | the selection moves by one delta (`extra`) | unchanged; D2's material snap is NOT added to moves (a move keeps the material, so it has no cut to catch) |
| trim | one event | D1 + D2 |
| stretch | none | `edge-rate-stretch`, using D1 |
| fade edges (top corners) | one event | **gap, recorded:** a fade drag on a selected event should set the same fade length on every selected event. A follow-up row in the change's tasks (4.1), same batch mechanism |
| level line | one event; a live drag | **gap, recorded:** the same, with a relative offset in dB (4.2) |
| slip | `ripple-and-trim-modes` D5, one event | slip of a selected event slips the selection, each snapping to its material cuts by D2 (3.4) |
| split S at the playhead | every selected event the playhead crosses | already a selection verb |
| hold frame H | every selected event the playhead crosses | already |
| delete / cut / copy | selection | already |
| effects / sync window | the link group | out of scope: a chain edit on many events is presets-everywhere's "apply to selection" |
| marker drag | one marker | out of scope: markers have no selection set |

## D7. Model, file, idle

- No new command: D1 and D4 are batches of `TrimStart`/`TrimEnd` (`apply_batch_restoring` where a crossfade dies). D3
  is selection, a convenience (no undo step, no asterisk).
- No format change.
- Idle: `material_cuts` is part of the index built per revision. Drawing reads it only during a drag. Hover frames
  replay `EventPaint` as before.

## Rejected

- **Material cuts as markers in the media.** They are derived from the events, so storing them would let them go
  stale.
- **A modal "multi-trim mode"** (Resolve's Trim mode, Premiere's Trim tool): a mode to forget and a tool to pick. The
  selection already says which events. Checklist 41.

## D8. Removed in revision 2 (the owner's J8), and why

The owner, kkt-26.12.07 line 13 (J8), on the first revision's "Every other": "why the fuck? I gave an example of how I
selected... it was just an example … you would have added every third and fifteenth if I had written that". This is the rule of
kkt-26.11.22 (the example is not the request), broken again. Revision 1 turned how he selected in his example into a
command. The walk below takes every item of revision 1 and asks where it came from.

| Item of revision 1 | Where it came from | Now |
|---|---|---|
| Edit › Select › **Every other** | HOW he selected in the example ("you select the even events with ctrl") | **removed**: a copy of an incidental detail; the request is the edge edit of any selection |
| Edit › Select › **Invert**, **None** | the same paragraph: "selecting every other word is clicking each" — a reason built on the example's selection | **removed**: no use was named outside the example; None is already Esc and a click on empty space |
| Edit › Select › **Same source** | the example's "one file cut into words" | **removed**: built on the example's material; no request names it |
| Edit › Select › **Forward / Backward from the playhead**, **All** | other editors' selection lists, pulled in with the submenu above | **removed from this change**: selection tools are their own topic, not this request. That the timeline has no Select All is recorded in F-TL-017's "What is missing" for a request of its own |
| the proposal's "(c) selecting every other word is clicking each" | the example | **removed** with the items |
| t4473 "Shift+click, Every other, Invert", t4474 "Same source, Forward, All" | the items above | **rewritten**: t4473 is Shift+click's run, t4474 is free |
| the example's numbers (four words, two copies) in t4470 | the example | **kept as a FIXTURE only**: the scenario checks the edge edit of a selection; neither the number of words nor which were selected is a rule |

## D9. Each item's own use (the reviewer's check: no item stands on the example alone)

| Item | Its use, without the example |
|---|---|
| D1: a selection's edges trim together | any batch of events that share a cut point: tightening every shot of a montage by a few frames, opening the heads of all takes on a track. Premiere's and Resolve's multi-edit-point trims exist for this, and Vegas users group to get it |
| D2: each edge snaps to its own material cuts | trimming a batch by whole source cuts; trimming any event, alone or in a batch, back to where its source was cut before: a copy, a re-used take, a piece moved away from its neighbours. The magnet did not know the material, so the old cut was lost once the piece moved |
| D3: Shift+click selects a run | the same gesture as in the bin and the curves (checklist 17) |
| D4: double-click an edge fills to the neighbour | closing gaps by growing, not moving: the sync of what follows stays (F-TL-008's "close" moves it). Asked in Premiere's forum ("Extend Edit until next clip") |
| D4: trims and Extend to the playhead act on the selection | the existing single-event commands answered "choose one event" for a selection (`require_one_selected`); every verb of a selection acts on the whole selection, as Split and Hold already do |
