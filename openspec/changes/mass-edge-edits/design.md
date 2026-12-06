# Design: mass-edge-edits

> DESIGN ONLY (spec-features, 2026-12-07, base orch `03e2d016`). Feature note F-TL-017. Implementation-ready, after
> `ripple-and-trim-modes` (it reads the press's modifiers the way that change sets up; it does not wait for its ripple).

## The owner's example, and the mechanism behind it

kkt-26.12.07 line 4 (J2), verbatim: "есть звук с повторяющейся фразой ну например "Hello world! Hello borland!" и ты
режешь фразы на 4 слова например выделяешь ctrl четные события - копируешь, а дальше хочешь их продлить до исходной
длинны с левого края а с правого - укоротить (т.е. по сути получить нечетные события) - вот приходится руками
возиться... это только мелкий пример интуитивно понятной вещи. так-то там побольше можно насобирать."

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
- **(c) selecting "every other" is clicking each.** There is no Select All, Invert or range select (`Cmd` has no
  selection command; Shift+click on an event does what a click does).

So the class is **one edit, many events, each event relative to its own material and neighbours**. The design gives it
three pieces, each a gesture first (checklist 41), and a menu line beside each.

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
- Live: every selected event's edge is drawn at its live place, and the status line says "trimming 6 events · −0.42 s".

## D2. Each edge snaps to its own material cuts

**This is the piece the example needs, and no editor has it** (F-TL-017: nothing found that snaps to a source's
earlier cuts; a 2026 Premiere request asks for "relative trim and extension based on available source media"). During any edge drag (single or D1's), each moving edge also snaps, on its own,
to the **cuts of its material**: the places in its source where any event of the same media starts or ends, mapped into
this event's timeline through its own map.

- `material_cuts(media)`: the set of material ticks `source_in` and `source_in + consumed` of every event of that media
  in the document (the root, every reel, the clipboard's events when a paste came from them). It is built once per
  revision in the per-state index (`EventIndex`, ui-frame-cost) and holds no per-frame allocation.
- For event `e` the targets are `clip_timeline_at(e, m)` for each cut `m` inside the material `e` could reach on that
  side. The same one map (`ClipWarp`) is used, so a stretched or reversed event snaps right.
- **Per-event snapping inside a shared drag.** The pointer gives a shared delta `d`. Each edge first takes `start + d`,
  then snaps alone to its nearest material cut within the magnet's threshold (`snap_threshold`). The snapped edges no
  longer share one delta, and that is the point: words of different lengths each land on their own boundary.
- The magnet line is drawn per snapped edge, in the material-cut colour (the snap line's colour with the level chip's
  hue). The status line names the count: "6 of 6 edges on a cut".
- Ctrl while dragging still turns ALL snapping off (D1 reads Ctrl at the press only for the stretch). The magnet button
  turns it off as today.
- With one event, D2 is the same rule: a trim of one copy catches the place where its word was cut in the original.

The example becomes two drags:
1. Select the two copies (D3's Shift+click or Ctrl+click), and drag one copy's left edge leftwards. Both left edges
   move together, and each catches the start of the word before it.
2. Drag one right edge leftwards. Each catches the start of its own original word, which is where the previous word
   ended.

## D3. Selecting many without clicking each

- **Shift+click an event**: select the run from the last clicked event to this one, on the clicked event's track (both
  ends included, link partners with them). With no anchor it is a plain click.
  - This is Vegas's Shift-click range, and the same reading as Shift+click of curve segments ("select the run up to
    it", `shortcuts.md:201`).
  - Today Shift+click does what a click does, so nothing is lost.
- **Edit › Select** (a submenu, and the same items in the empty-track and event context menus):
  - **All** — every event of the context (the root, or the entered reel);
  - **None**;
  - **Invert** — inside the tracks that hold a selection, or all tracks if nothing is selected;
  - **Every other** — keeps the first selected event of each track and every second event after it, along the run of
    the selection (two selected = "this one and every second after it", the example's "even events");
  - **Same source** — every event of the selected events' media;
  - **Forward / Backward from the playhead** — on the tracks of the selection, or all tracks (Premiere's Track Select
    Forward, Resolve's Y, Vegas's Select Events to End).
  - Each is one body (`select_*` in `app.rs`) for the menu and a key. The commands get `Cmd` rows, unbound in OWN until
    the owner gives keys: Ctrl+A in OWN is J3's frame step.
  - The status line says the count: "selected: 12".
- **The rubber band with Alt** — not used: Alt+drag is the window manager's (the ripple design's D0.2).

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

- **A "pattern" tool that learns "every other" from two clicks.** It guesses (rule 20) and is invisible. "Every other"
  is a named command that says what it keeps.
- **Material cuts as markers in the media.** They are derived from the events, so storing them would let them go
  stale.
- **A modal "multi-trim mode"** (Resolve's Trim mode, Premiere's Trim tool): a mode to forget and a tool to pick. The
  selection already says which events. Checklist 41.
