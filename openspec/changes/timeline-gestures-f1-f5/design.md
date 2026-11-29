# Design

## Mechanisms and the class walk (rule: a problem is a class)

### D1. F4 — the edge of an event with a fade (found-defects 1006)
`transition_at` is asked before the events. A fade's joint is its event's edge, and a corner fade's outer window edge
stands on it too, so a press there was a roll of a seam a fade does not have: a dead gesture over most of the row.
Now neither claims the edge; the trim takes it. Walked: a crossfade's joint stays its roll (a real pair); a fade with
an external part keeps its outer edge (it is not on the event's edge); video and audio tracks, generators and
composition instances are events like any; the morpher's and camera's blocks have no fades.

### D2. F5 — a fade to zero (found-defects 1007)
Two gestures set one length: the corner handle in the top strip (3 px dead zone, removal under the minimum on
release) and, below the strip, the transition window's edge, which never sends a length under 90 ticks. At any zoom
coarser than 90 ticks a pixel the pixel before the corner already is 90 or more: the fade stopped there. A corner
fade's inner edge now starts the corner handle's gesture (rule 17: paired ways behave the same). Left as it is: a
crossfade's edges keep the minimum (a crossfade of nothing is no crossfade; removal is the menu's); a fade with an
external part keeps the window's minimum until its outer part is pulled to zero, then it is a corner fade.

### D3. F1 — a batch across tracks (found-defects 1008)
The batch pinned its row ("the group moves only in time": kinds and tracks differ). Rejected: a row delta for every
kind — a video row and an audio row are not one axis. Taken: the anchor's kind moves by the anchor's rows, the
other kind and the link partners keep their tracks, as a single drag's partner does. The shift stops at the first or
last track of the kind; through an occupied spot (no overlap, or a foreign placeholder) it is not pushed: the block
stays on its rows, as a single drag does. Walked: morpher and camera blocks move one at a time between their own
rows already.

### D4. F2 — what Copy takes (found-defects 1009)
Two requests of his stand: v26.10.18 item 4 ("one selected event wins over the region") and B10/F2 ("the region with
its events"). An event clicked earlier stays selected, so a region set later was overruled. Taken: what was done
LAST — `KtApp::sel_made` keeps the region under which the selection was made; a different region is newer and is
copied with its events, cropped. A click after the region is item 4 (or B10's part). A range marker's double click
and a triple click set both in one frame. t3105's second half is rewritten by this decision; t924–t928 stand.
Left: a region set again to exactly the value it had at the selection counts as not newer.

### D5. F3 — Cut (found-defects 1010)
No style bound Ctrl+X; egui's `Event::Cut` became an unbound chord. `Cmd::Cut = 38` (append only) is Copy, then the
taken part goes as one `apply_batch_restoring`: the region's interior on every track (`punch_out_region`, a lift),
an event's part (`ops::punch_out_of`), or the selected events (`delete_selected`). "Ctrl+S" in his line is Save.
