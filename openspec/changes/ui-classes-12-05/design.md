# Design: ui-classes-12-05

## D1. Every window moves (H15, item 30)

egui's `Window::anchor` fixes a window: four windows (render settings, search and two others) could not be moved, the
render settings over the compliance markers it lists. The shell turns an anchor into a pivot and a default position:
the window first appears there and is the person's after. Class walk: every `.anchor(` site goes through the shell
(t921), so all four are fixed at once; t3754 drags every registry window by its title toward the screen's middle.

## D2. A control's width and its choices (H14, item 32)

"As in the preview" grew the switch beside the preview quality to 122 points (egui's combo is 100); its list stopped at
1/4 while the preview offers 1/16. The switch shows "Auto"; the list and the hint keep the full name; `CopyMode` gains
`Eighth` and `Sixteenth` (Auto's search goes down to 1/16 too). Class walk: the toolbar's combos (quality, rate, size,
pitch) stand at the combo width with their longest choices; the render window's are cards that fit their column
(t3593). t3755 holds the switch at every choice in five languages, and its list.

## D3. A long job says its progress and what holds it (H27, з10, item 35)

The analysis lane is `Background`: it pauses while the project plays or a render runs, and the window said nothing; its
bar had no number. `analysis_bar` writes the percentage and, when held, why (`analysis_held`) on the bar itself — a line
under it went into the fitted window's scroll. The program loudness window measures through the same lane and shows the
same bar while it measures. Class walk: the render window's progress names its phase and frames; the FFmpeg download
its bytes and speed; the copies' making its frame on the card; the follow of a wand (wand-follow, not built) will take
`analysis_bar`.
