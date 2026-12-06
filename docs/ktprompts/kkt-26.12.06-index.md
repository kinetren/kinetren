# Registry of the owner's list `kkt-26.12.06`

Source — [`kkt-26.12.06.txt`](kkt-26.12.06.txt) (verbatim, his answer of 06.12.2026). Columns and states — as in
[`v26.10-index.md`](v26.10-index.md).

## Registry

| # | Line | Claim (brief) | State | Address | Stage |
|---|---|---|---|---|---|
| I1 | 3 | ⚠ repeat of kkt-26.11.18b line 32: a menu item is not the answer for a simple action; holding one key while dragging from the bin puts the clip's START at the timeline cursor (the playhead), another key its END. The 18.11 build read "под курсор" as under the mouse; "курсор" in his words is the timeline cursor. A note for agents: simple actions are modifier gestures, not menu items | done `bin-alt-playhead`, t3118, live `bin_drag_moment` steps alt and alt-shift: Alt over a track puts the start of a bin card or a system file at the playhead, Alt+Shift its end, on the track under the mouse; the ghost stands there before the release; UI checklist item 41 | executor (small-change lane) | done |
| I2 | 7 | the disk prerender encodes ALWAYS (a software encoder where no hardware one works) and caches DURING playback, not only at rest: a region loop must build its disk cache while it plays, or it never does until the person stops | no: defect → `media-index` (the disk tier of the persistent cache writes during play, with a software fallback), change `cache-graphs` revision | executor (engine lane); spec session revises the design | 27 |
