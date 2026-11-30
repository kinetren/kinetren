# Proposal: one-scrollbar

> The owner's remark kkt-26.11.29 F12 (line 22), the orchestrator's order. found-defects 931. Test t3280, live `scrollbar_look`.

## Why

The owner asked whether the timeline's vertical scrollbar was something custom, since it did not look like the
media bin's. It was: the timeline's rows scroll by the program's own code, and its bar was painted by hand, 6
points wide, gray 80 on black 90, rounding 3, while every other scroll area of the program is egui's
(`ScrollArea`), painted from the style: thin at rest, full under the pointer, the style's colours.

## What Changes

- `widgets::paint_scrollbar` paints a bar the program scrolls itself exactly as egui paints a `ScrollArea`'s, from
  `spacing.scroll` and the widget visuals; the timeline's vertical bar is its one user. Its grab (13 points, to the
  window's edge) and its paging click stay.

## Capabilities

- `ui-timeline`.
