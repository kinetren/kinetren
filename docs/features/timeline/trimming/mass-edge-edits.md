---
id: F-TL-017
title: Editing many events at once — shared edges, per-event landing, selecting by pattern
status: candidate
priority: B
cost: M
category: timeline/trimming
editors: [vegas-pro-2026, premiere-26, resolve-21, fcp-12, after-effects-26]
we_have: partial
crates: [kt-app]
invariants: [3, 12]
ui_rules: [1, 13, 16, 17, 20]
round: null
point: null
tests: []
depends_on: [F-TL-001, F-TL-002, F-TL-008]
trackers: []
services: []
checked: 2026-12-07
---

# F-TL-017 — Editing many events at once — shared edges, per-event landing, selecting by pattern

## Essence

One edit must land on many events at once, whatever the selection: their left edges back, their right edges in. Each
event must land at ITS OWN place (its own source's cut), because the events differ in length. Without that, the job is
"one event, one edge at a time", by hand.

## Who has it and how

| Editor | Version | What it is called | How it works |
|---|---|---|---|
| VEGAS Pro | 2026 | Trim start/end to cursor (Alt+[ / Alt+]), Select Events to End, Shift-click range | Trims to the cursor act on the selected events only: "Events that are not selected will not be trimmed". With several events selected, Ctrl+[ / Ctrl+] steps from one selected event's edge to the next; it does not trim them together. Dragging one selected event's edge trims only that one; the forum workaround is Group (G), drag, Ungroup (U). Select by source is the media's "Select Timeline Events" |
| Adobe Premiere | 26.x | Extend Selected Edit to Playhead (E), multiple edit points, Track Select Forward (A) | Several EDIT POINTS are selected with Shift-click (or Ctrl-drag over them with the ripple rollers) and trimmed together; selecting the clips is not enough: "Premiere only applies the trim to the one clip you drag". E moves all selected edit points to the playhead. Q/W follow track targeting, not the clip selection. Select by colour: Select Label Group |
| DaVinci Resolve | 21 | Extend Edit (E), multi-edit-point trim, Select Clips Forward (Y) | "resize or ripple one or more selected edit points or clips": one selection per track, any mix of in and out points, then E. Ctrl-click edit points across tracks trims them together; asymmetric trims in Selection or Trim mode. Trim Start/End to playhead Shift+[ / Shift+]. Change Clip Duration on many clips is reported to work only on the Cut page `[NOT VERIFIED]` |
| Final Cut Pro | 12.3 | Extend Edit (Shift-X), Trim Start/End (Option-[ / ]), Change Duration (Control-D) | Extend Edit moves "the selected edit point" to the skimmer or playhead; Change Duration takes "one or more clips" and gives each the value. Selecting several edit points is not documented on Apple's pages `[NOT VERIFIED]` |
| After Effects | 26.x | Trim layer In/Out to current time (Alt+[ / Alt+]) | Works on every selected layer at once; layers lie in parallel, so there are no neighbours to fill to |

## The trick behind it

**1. The selection of EDGES is a second selection, and the clip selection does not imply it.** Premiere and Resolve trim
many events only when the person selects the edit points themselves (Shift- or Ctrl-click on each edge). The events
already selected say nothing to the trim: "Premiere only applies the trim to the one clip you drag", and an expert in the
same thread adds it "only works on trimming the back end not the front". So the person selects twice: the clips for a
move, the edges for a trim. Vegas has no edge selection at all, and its users group the events, drag, and ungroup.

**2. Nobody lands each edge on its OWN place.** Every tool here moves all edges by ONE delta (a drag) or to ONE time (the
playhead). The owner's example needs each edge at its own word boundary, and those boundaries are where the SAME SOURCE
was cut before, a fact that lives in the material, not on the timeline next to the copy. None of the five snaps a trim
to a source's earlier cuts. A Premiere feature request of 2026 asks for exactly that: "Multi-Clip Relative Trim and
Extension Based on Available Source Media".

**3. "Extend to the next clip" is the missing verb that everyone asks for.** Extend Edit goes to the playhead. Growing
an edge until it touches its neighbour (filling a gap without moving anything) exists in none of the five; the question
"Extend Edit until next clip shortcut?" went unanswered.

## Pros

- A trim of many events by the clip selection needs no second selection: the person states WHICH events once.
- A per-event snap to the source's cuts turns "every word back by one" into one drag, whatever the words' lengths.
- Fill to the neighbour closes gaps without moving anything: the sync of everything after stays as it was.

## Cons

- A shared trim of the selection changes the meaning of a drag on a selected event's edge: a person who wanted to trim
  only one must click it alone first (as a move already works).
- Per-event snapping means the edges no longer move by one delta, so "trim all by exactly 5 frames" needs the magnet off.

## What users say

> I tried doing it with Ripple Edit, but it requires me to manually do all clips.
> — Typhonart, Adobe Community, 2026-10-23, https://community.adobe.com/questions-729/trim-start-of-multiple-clips-by-the-same-amount-1652739

> It edits only one clip, does not apply it to all the clips, even if I select all of them.
> — Typhonart, the same thread, 2026-10-24

> Either way, you can only trim one event at a time.
> — Mike Kujbida, Creative COW VEGAS forum, 2011-09-25, https://creativecow.net/?p=1091776

## How it fits Kinotrain

CAPABILITY: openspec/specs/ui-timeline/

### What already exists

- The selection is a set (`KtApp.selected`); a MOVE carries it (`DragState.extra`, `src/apps/kt-app/src/timeline.rs`),
  a trim does not: `Command::TrimStart`/`TrimEnd` for the one dragged id.
- The magnet's targets are timeline ticks only (`snap_targets` in `src/apps/kt-app/src/timeline.rs`): edges, markers,
  the region, the playhead.
- Trim to the playhead exists for ONE event (`trim_selected_start_to_cursor`, `require_one_selected` in
  `src/apps/kt-app/src/app.rs`).
- No Select All, Invert or range select command (`Cmd` in `src/apps/kt-app/src/controls.rs`); Shift+click on an event
  is a plain click.
- Close gaps by moving is designed in `ripple-and-trim-modes` D6 (F-TL-008).

### What is missing

A shared trim of the selection; a per-event snap to the material's cuts; fill to the neighbour; trim and extend to the
playhead for a selection; Shift+click as a run, as in the bin and the curves. Not in `mass-edge-edits`, each for a
request of its own: Select All (the timeline has none), forward from the playhead.

### What hinders

The double click on an edge zone opens the effects window today, as on the body; giving the edge its own double click
follows the level line's precedent (R.49). Invariant 3 (FX state by clip id) is untouched: only lengths change.
Invariant 12: the material cuts belong to the per-revision index, not to a frame.

## Estimate

| What | Answer |
|---|---|
| Scope | M — two stages: the shared trim with the material snap; selection and fill |
| Where the main work is | kt-app (`timeline.rs` drag, `app.rs` selection bodies, the per-state index) |
| Project format | does not touch |
| Tests that will have to be written | harness tests of the shared trim, the per-event snap, Shift+click range, fill on double click; a live scenario of the owner's example |
| Depends on | F-TL-001 (ripple, for the press-modifier reading), F-TL-002 (slip) |
| Breaks compatibility | no |

## Verdict

Take it. The trim follows the clip selection: no second selection of edges, unlike Premiere and Resolve. Each edge also
snaps to its own source's cuts, which none of the five does. Fill to the neighbour is the double click of an edge.
Shift+click reads as a run, as in the program's other lists. Nothing is taken from HOW the owner's example selected:
its revision 1 had an "Every other" command, removed on his answer (kkt-26.12.07 J8). Change `mass-edge-edits`.

## Sources

- https://cdn.borisfx.com/borisfx/Documentation/vegas/2026/en/content/topics/7-edit/trimcrop.htm — trim to cursor on selected events (access date 2026-12-07)
- https://cdn.borisfx.com/borisfx/Documentation/vegas/2026/en/content/topics/7-edit/adjusting_eventslength.htm — keyboard edge trim, Ctrl+[ / Ctrl+] between selected events (2026-12-07)
- https://cdn.borisfx.com/borisfx/Documentation/vegas/2026/en/content/topics/7-edit/selectingevents.htm — Shift-click range, Select Events to End, Select Timeline Events (2026-12-07)
- https://www.dvinfo.net/forum/what-happens-vegas/480260-multi-event-change-out-point.html — the group, drag, ungroup workaround (2026-12-07)
- https://community.adobe.com/questions-729/trim-start-of-multiple-clips-by-the-same-amount-1652739 — the trim applies to the one clip dragged (2026-12-07)
- https://creativecow.net/?p=2464068 — Extend Selected Edit to Playhead with several edit points (2026-12-07)
- https://community.adobe.com/t5/premiere-pro-ideas/trim-previous-next-edit-to-playhead-on-selected-clips/m-p/13516513 — Q/W follow track targeting (2026-12-07)
- https://community.adobe.com/feature-requests-730/multi-clip-relative-trim-and-extension-based-on-available-source-media-1635484 — the request for a relative trim by the source (2026-12-07)
- https://community.adobe.com/t5/premiere-pro-discussions/extend-edit-until-next-clip-shortcut/td-p/13513288 — "Extend Edit until next clip shortcut?" unanswered (2026-12-07)
- https://www.steakunderwater.com/VFXPedia/__man/Resolve18-6/DaVinciResolve18_Manual_files/part1078.htm — Resolve Extend Edit (a Resolve 18.6 manual mirror, seen in search snippets, now 404) `[NOT VERIFIED against the 21 manual]` (2026-12-07)
- https://support.apple.com/guide/final-cut-pro/ver9847ec25/mac and https://support.apple.com/guide/final-cut-pro/ver90ba5929/mac — Extend Edit, Trim Start/End, Change Duration (2026-12-07)
- https://www.provideocoalition.com/cmg_hidden_gems_chapter_7_trimming_layers/amp/ — After Effects trims every selected layer (2026-12-07)

helpx.adobe.com and forum.blackmagicdesign.com refused access from this environment; the Premiere and Resolve rows rely on
secondary sources and are marked where they could not be checked against the vendor.
