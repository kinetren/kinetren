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

## D4. A result list belongs to its scope; a finding is never a dead end (H16, H17, items 39 and 28)

The render window's Compliance card listed the edit's lint (picture-check D6: the edit as it stands) over the whole
project, with no word that no render had run: "gap: 299 frames of black" outside the region read as a render's result.
It now lists the findings within the render's range (`render_span`: the region unless "whole") under a line that says
what the list is. A finding can be ignored (`Workspace::compliance_ignored` per project: its check and start; its
marker goes); Clear markers stands beside Mark all and in a compliance marker's menu, with Resolve (the marker goes and
the finding is ignored). Class walk: Diagnostics' list and the render's own findings take the same list widget, so
Ignore and Clear markers stand in all three.

## D5. Enter applies a one-purpose field; a note reads whole (H33, H18, item 37)

`widgets::one_purpose` sets the multi-line return key to Ctrl+Enter and `enter_applies` reads a plain Enter by the key
event's own modifiers (the frame's modifier state lags the event, t1672). The marker's note applies on Enter; the
title's text gives up its focus (its edits apply as typed). Class walk: single-line fields already apply on Enter
(names, timecode, values); the formula field applies on Enter; the two multi-line fields of the program are these two.
A hovered marker's note stands whole and wrapped under its flag (the status line keeps its one line, rule 10).

## D6. Esc undoes the newest state (H32, item 36)

`escape_action` weighs the frame the region or the selection last changed (`marks_since`) against the frame the
window on top first appeared (`window_shell::first_frame`): the newer goes first. Before, any window went before any
region.
