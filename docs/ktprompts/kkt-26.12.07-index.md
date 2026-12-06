# Registry of the owner's list `kkt-26.12.07`

Source — [`kkt-26.12.07.txt`](kkt-26.12.07.txt) (verbatim, his list of 07.12.2026). Columns and states — as in
[`v26.10-index.md`](v26.10-index.md).

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| J1 | 3 | a Ctrl+drag selection selects the morpher's pieces, but moving the selection moves only the main events; a selection rectangle begun at one zoom stays fixed to the SCREEN when the wheel zooms, it must follow the timeline's time | no: defect → `ui-timeline` (a selection moves everything it selected; a gesture in progress is anchored in timeline time, not screen pixels — the class: every drag/rubber band/region/trim under a zoom or scroll) | executor (UI lane) | 27 |
| J2 | 4 | an intuitive way to edit many events at once; his example: a phrase cut into words, the even events selected and copied, then their left edges extended and right edges shortened to the original lengths (the odd events) by hand — "there is more to collect" | no: feature, no note yet: mass edge edits (trim selection edges together, extend to neighbour, fill/close gaps, complement of a selection) and a design by the spec session | spec session (design), then executor | 28 |
| J3 | 5 | Ctrl+A / Ctrl+D frame stepping does not work from the keyboard, only Ctrl+click on the button; stepping by frames should also be able to select a region that way | no: defect (the keys) → `ui-controls`; the region by stepping is a feature, no note yet: Shift+step extends the region from where it started | executor (UI lane) | 27 |
| J4 | 6 | as in Sony Vegas: Ctrl+drag of an event's edge slows down or speeds up the event; a separate Slowed effect rather than Slowed+Reverb with the reverb off | no: feature, no note yet: edge time-stretch gesture (the event's rate follows its new length; sound pitch-following or kept) and a Slowed audio effect; design by the spec session | spec session (design), then executor | 28 |
| J5 | 7 | Space / Ctrl+Space need a way to switch the speed-up off, maybe with Shift | question: which speed-up does Space / Ctrl+Space apply in the current build that he wants off (the repeated-press shuttle ramp, or the play rate)? The spec session reads it from the code first; the answer is a modifier, not a menu item | spec session | 27 |
| J6 | 8 | a region refuses to collapse into a composition: "invalid transition, two transitions on joint None->Some(clip…)" — one event squeezed between two, with audio fades on the second and third; with both fades removed it collapses | no: defect → `compositions` (the collapse must carry the edge fades of events inside and at the region's edge) | executor | 27 |
| J7 | 9 | importing his `26.12.06/haski.kt` fails: "project invalid: a source reads its own event back: [2112, 2134, 2112]"; is it unfixable now or can something be done without breaking the code | done second-source-input: found-defects 1163, t3654 (the check counted every event a row ever holds as read; a row is read at the reader's own time, 15 s of reach; nothing is dropped from his project, it imports whole) | executor | 27 |
